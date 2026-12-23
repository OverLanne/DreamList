use super::*;
use crate::{
    domain::model::{name_key, normalized_name},
    storage::cinema::{Chronology, Cinema, ProjectStyle, STATUSES, Title, WATCHED, Work},
};
use std::collections::HashSet;
use uuid::Uuid;
const RATINGS: [&str; 5] = [
    "Основная оценка",
    "Сюжет",
    "Анимация",
    "Главный герой",
    "Повествование",
];
pub(super) fn records(data: &Cinema) -> Result<Vec<Record>> {
    let mut links = HashMap::new();
    for (c, chron) in data.links().chronologies.iter().enumerate() {
        let order: HashMap<_, _> = chron
            .order
            .iter()
            .enumerate()
            .map(|(i, id)| (*id, i + 1))
            .collect();
        for (w, work) in chron.works.iter().enumerate() {
            for id in &work.titles {
                links.insert(*id, (c + 1, &chron.name, w + 1, &work.short, order[id]));
            }
        }
    }
    Ok(data
        .active_titles()
        .enumerate()
        .map(|(i, t)| {
            let mut r = Record {
                source: t.id.to_string(),
                groups: vec![t.category.clone()],
                ..Record::default()
            };
            r.put("ID", i + 1);
            r.put("Название", &t.name);
            r.put("Формат", if t.film { "Фильм" } else { "Сериал" });
            r.put("Стиль", t.project_style());
            r.put("Статус", STATUSES[t.status]);
            r.put("Категория", &t.category);
            if !t.film {
                r.put("Просмотрено серий", t.seen);
                if let Some(total) = t.episodes {
                    r.put("Всего серий", total)
                }
                r.put("Состояние выпуска", &t.release)
            }
            for (k, v) in [
                ("Описание", &t.description),
                ("Премьера", &t.premiere),
                ("Последняя серия", &t.end),
                ("Название в связях", &t.link_name),
            ] {
                r.put(k, v)
            }
            for (k, b) in [
                ("Анонс тайтла", t.upcoming),
                ("Избранное", t.favorite),
                ("Скачано", t.downloaded),
            ] {
                if b {
                    r.put(k, "да")
                }
            }
            for (k, v) in RATINGS.iter().zip(t.ratings) {
                if v > 0 {
                    r.put(k, v)
                }
            }
            if let Some((c, name, w, short, pos)) = links.get(&t.id) {
                r.put("Хронология", c);
                r.put("Название хронологии", name);
                r.put("Произведение", w);
                r.put("Короткое название", short);
                r.put("Порядок", pos)
            }
            r
        })
        .collect())
}
fn flag(r: &Record, k: &str) -> Result<bool> {
    match r.get(k) {
        "" | "нет" => Ok(false),
        "да" => Ok(true),
        _ => Err(format!("{k}: ожидается да или нет").into()),
    }
}
fn title(r: &Record) -> Result<Title> {
    let mut t = Title::new(r.get("Категория").into());
    t.name = r.get("Название").trim().into();
    t.film = match r.get("Формат") {
        "Фильм" => true,
        "Сериал" => false,
        _ => return Err("Формат: ожидается Фильм или Сериал".into()),
    };
    if !r.get("Стиль").is_empty() {
        t.style = Some(
            ProjectStyle::ALL
                .into_iter()
                .find(|s| s.to_string() == r.get("Стиль"))
                .ok_or("Неизвестный стиль")?,
        )
    }
    if t.category.is_empty() {
        t.category = t.default_category().into()
    }
    // Accept exports made while the preview exposed the bookmark as a status.
    let preview_announcement = r.get("Статус") == "Анонс";
    if !preview_announcement && !r.get("Статус").is_empty() {
        t.status = STATUSES
            .iter()
            .position(|s| *s == r.get("Статус"))
            .ok_or("Неизвестный статус")?
    }
    t.seen = if t.film {
        u32::from(t.status == WATCHED)
    } else {
        r.fields
            .get("Просмотрено серий")
            .map(|s| s.parse())
            .transpose()?
            .unwrap_or(0)
    };
    t.episodes = if t.film {
        Some(1)
    } else {
        r.fields.get("Всего серий").map(|s| s.parse()).transpose()?
    };
    for (i, k) in RATINGS.iter().enumerate() {
        if !r.get(k).is_empty() {
            t.ratings[i] = r.get(k).parse()?
        }
    }
    t.description = r.get("Описание").into();
    t.premiere = r.get("Премьера").into();
    t.end = r.get("Последняя серия").into();
    t.link_name = r.get("Название в связях").into();
    if !r.get("Состояние выпуска").is_empty() {
        t.release = r.get("Состояние выпуска").into()
    }
    t.favorite = flag(r, "Избранное")?;
    t.upcoming = flag(r, "Анонс тайтла")? || preview_announcement;
    t.downloaded = flag(r, "Скачано")?;
    t.validate()?;
    Ok(t)
}
fn name(slot: &mut String, input: &str) -> Result<()> {
    let input = normalized_name(input);
    if !input.is_empty() {
        if !slot.is_empty() && slot != &input {
            return Err("Разные названия у одного локального номера связи".into());
        }
        *slot = input
    }
    Ok(())
}
#[derive(Default)]
struct Project {
    name: String,
    order: BTreeMap<u64, Uuid>,
    works: BTreeMap<u64, Work>,
}
pub(super) fn merge(base: &Cinema, rows: &[Record]) -> Result<Cinema> {
    merge_with(base, rows, None)
}
pub(super) fn merge_with(
    base: &Cinema,
    rows: &[Record],
    progress: Option<&Progress>,
) -> Result<Cinema> {
    let mut next = base.clone();
    if next.needs_link_upgrade() {
        return Err("Сначала обновите формат связей кинотеки".into());
    }
    let mut projects = BTreeMap::<u64, Project>::new();
    for (index, r) in rows.iter().enumerate() {
        if let Some(p) = progress
            && !p.record(index)?
        {
            break;
        }
        let t = title(r).map_err(|e| format!("ID {}: {e}", r.get("ID")))?;
        if ["Хронология", "Порядок", "Произведение"]
            .iter()
            .any(|k| !r.get(k).is_empty())
        {
            let number = |k: &str| {
                r.get(k)
                    .parse::<u64>()
                    .ok()
                    .filter(|n| *n > 0)
                    .ok_or_else(|| format!("ID {}: некорректное поле {k}", r.get("ID")))
            };
            let project = projects.entry(number("Хронология")?).or_default();
            if project.order.insert(number("Порядок")?, t.id).is_some() {
                return Err("Повторный порядок внутри хронологии".into());
            }
            name(&mut project.name, r.get("Название хронологии"))?;
            let work = project
                .works
                .entry(number("Произведение")?)
                .or_insert_with(|| Work {
                    id: Uuid::new_v4(),
                    short: String::new(),
                    titles: vec![],
                    unresolved: false,
                });
            name(&mut work.short, r.get("Короткое название"))?;
            work.titles.push(t.id);
        }
        if !next.catalog.categories.contains(&t.category) {
            next.catalog.categories.push(t.category.clone())
        }
        next.catalog.ids.push(t.id);
        next.titles.insert(t.id, t);
    }
    if let Some(p) = progress {
        // A stop can arrive while the last title is being prepared. Publish exactly
        // the prefix shown in the confirmation, rebuilding its chronology if needed.
        let processed = next.catalog.ids.len() - base.catalog.ids.len();
        p.record(processed)?;
        let keep = p.finish()?;
        if keep != processed {
            return merge(base, &rows[..keep]);
        }
    }
    let mut names: HashSet<_> = next
        .catalog
        .links
        .chronologies
        .iter()
        .map(|c| name_key(&c.name))
        .collect();
    for (_, project) in projects {
        let mut title = project.name.clone();
        for i in 2.. {
            if title.is_empty() || names.insert(name_key(&title)) {
                break;
            }
            title = format!(
                "{} ({i})",
                project.name.chars().take(80).collect::<String>()
            );
        }
        next.catalog.links.chronologies.push(Chronology {
            id: Uuid::new_v4(),
            name: title,
            order: project.order.into_values().collect(),
            works: project.works.into_values().collect(),
        });
    }
    next.validate()?;
    Ok(next)
}

#[cfg(test)]
mod status_tests {
    use super::*;
    use crate::storage::cinema::PLANNED;

    #[test]
    fn imported_replay_starts_a_private_round_only_after_a_complete_first_watch() {
        use crate::storage::{cinema::REWATCHING, library::Library};
        let mut row = Record::default();
        row.put("ID", 1);
        row.put("Название", "Сезон");
        row.put("Формат", "Сериал");
        row.put("Статус", "Пересматриваю");
        row.put("Всего серий", 12);
        row.put("Просмотрено серий", 11);
        assert!(title(&row).is_err());
        row.put("Просмотрено серий", 12);
        let dir = tempfile::tempdir().unwrap();
        let lib = Library::create_for_ui(&dir.path().join("library")).unwrap();
        let old = lib.cinema().unwrap();
        let data = merge(&old, &[row]).unwrap();
        lib.save_cinema(&old, data, None).unwrap();
        let loaded = lib.cinema().unwrap();
        let t = loaded.active_titles().next().unwrap();
        assert_eq!(t.status, REWATCHING);
        assert_eq!(t.seen, 12);
        let profile = &loaded.journal[&t.id];
        assert!(profile.replay_active);
        assert!(profile.replay_marks().is_empty());
        assert_eq!(records(&loaded).unwrap()[0].get("Статус"), "Пересматриваю");
    }

    #[test]
    fn announcement_bookmark_import_keeps_separate_status() {
        let mut row = Record::default();
        row.put("Название", "Премьера");
        row.put("Формат", "Фильм");
        row.put("Статус", "Анонс");
        let t = title(&row).unwrap();
        assert_eq!(t.status, PLANNED);
        assert!(t.upcoming);
        row.put("Статус", "Брошено");
        row.put("Анонс тайтла", "да");
        let t = title(&row).unwrap();
        assert_eq!(STATUSES[t.status], "Брошено");
        assert!(t.upcoming);
    }
}

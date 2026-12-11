use super::*;
use calamine::{Reader, Xlsx, open_workbook};
pub(super) fn write(rows: &[Record], path: &Path, progress: &Progress) -> Result<()> {
    let mut book = rust_xlsxwriter::Workbook::new();
    let sheet = book.add_worksheet();
    sheet.set_name("Тайтлы")?;
    for (c, key) in TITLE_FIELDS.iter().enumerate() {
        sheet.write_string(0, c as u16, *key)?;
        sheet.set_column_width(
            c as u16,
            if *key == "Название" || *key == "Описание" {
                35
            } else {
                18
            },
        )?;
    }
    for (i, r) in rows.iter().enumerate() {
        for (c, key) in TITLE_FIELDS.iter().enumerate() {
            let s = r.get(key);
            if !s.is_empty() {
                sheet
                    .write_string((i + 1).try_into()?, c as u16, s)
                    .map_err(|e| {
                        format!(
                            "Строка {}, {key}: {e}. Для длинных текстов используйте TXT.",
                            i + 2
                        )
                    })?;
            }
        }
        progress.record(i + 1)?;
    }
    sheet.set_freeze_panes(1, 1)?;
    struct CheckedWriter<'a>(&'a Progress, fs::File);
    impl std::io::Write for CheckedWriter<'_> {
        fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
            self.0.check().map_err(std::io::Error::other)?;
            self.1.write(bytes)
        }
        fn flush(&mut self) -> std::io::Result<()> {
            self.1.flush()
        }
    }
    progress.start("Упаковка таблицы", 0)?;
    book.save_to_writer(CheckedWriter(progress, fs::File::create(path)?))?;
    Ok(())
}
pub(super) fn read(path: &Path) -> Result<Vec<Record>> {
    let mut book: Xlsx<_> = open_workbook(path)?;
    let range = book.worksheet_range("Тайтлы")?;
    let mut iter = range.rows();
    let headers = iter
        .next()
        .ok_or("Пустой лист Тайтлы")?
        .iter()
        .map(ToString::to_string)
        .collect::<Vec<_>>();
    let mut used = std::collections::HashSet::new();
    for key in &headers {
        if !TITLE_FIELDS.contains(&key.as_str()) || !used.insert(key) {
            return Err(format!("Недопустимая колонка {key}").into());
        }
    }
    let mut rows = Vec::new();
    for cells in iter {
        let mut r = Record::default();
        for (k, v) in headers.iter().zip(cells) {
            if !matches!(v, calamine::Data::Empty) {
                r.put(k, v)
            }
        }
        if !r.fields.is_empty() {
            rows.push(r)
        }
    }
    if rows.is_empty() {
        return Err("Пустой лист Тайтлы".into());
    }
    Ok(rows)
}

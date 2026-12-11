use super::*;
pub fn valid_separator(s: &str) -> bool {
    !s.is_empty()
        && s.trim() == s
        && s.chars().count() <= 32
        && !s.contains(':')
        && !s.chars().any(char::is_control)
}
pub(super) fn header(section: Section, sep: &str) -> Result<String> {
    if !valid_separator(sep) {
        return Err(
            "Разделитель: 1–32 символа без двоеточия, управляющих символов и крайних пробелов"
                .into(),
        );
    }
    Ok(format!(
        "DreamList/1 {}\nРазделитель: {sep}\n",
        section.label()
    ))
}
pub(super) fn encode(section: Section, rows: &[Record], sep: &str) -> Result<String> {
    let mut out = header(section, sep)?;
    for (i, r) in rows.iter().enumerate() {
        if i > 0 {
            out.push_str(sep);
            out.push('\n')
        }
        append_record(section, r, &mut out);
    }
    Ok(out)
}
pub(super) fn append_record(section: Section, r: &Record, out: &mut String) {
    for &key in fields(section) {
        let val = r.get(key);
        if val.is_empty() {
            continue;
        }
        out.push_str(key);
        if matches!(key, "Описание" | "Комментарий") || val.contains('\n') {
            out.push_str(":\n");
            for line in val.split('\n') {
                out.push_str("  ");
                out.push_str(line);
                out.push('\n')
            }
        } else {
            out.push_str(": ");
            out.push_str(val);
            out.push('\n')
        }
    }
}
pub(super) fn decode(section: Section, data: &str) -> Result<(Vec<Record>, String)> {
    let mut lines = data.trim_start_matches('\u{feff}').lines();
    if lines.next() != Some(&format!("DreamList/1 {}", section.label())) {
        return Err("Строка 1: неверный раздел или версия DreamList".into());
    }
    let sep = lines
        .next()
        .and_then(|s| s.strip_prefix("Разделитель: "))
        .filter(|s| valid_separator(s))
        .ok_or("Строка 2: неверный разделитель")?;
    let mut rows = Vec::new();
    let mut row = Record::default();
    let mut block = None;
    let mut parts = Vec::new();
    let finish = |row: &mut Record, block: &mut Option<String>, parts: &mut Vec<String>| {
        if let Some(field) = block.take() {
            row.put(&field, parts.join("\n"));
            parts.clear()
        }
    };
    for (i, line) in lines.enumerate() {
        if let Some(part) = line.strip_prefix("  ")
            && block.is_some()
        {
            parts.push(part.to_owned());
            continue;
        }
        finish(&mut row, &mut block, &mut parts);
        if line == sep && !row.get("ID").is_empty() {
            rows.push(std::mem::take(&mut row));
            continue;
        }
        let (k, v) = line
            .split_once(':')
            .ok_or_else(|| format!("Строка {}: ожидается поле или отступ описания", i + 3))?;
        if !fields(section).contains(&k)
            || row.fields.contains_key(k)
            || (row.fields.is_empty() && k != "ID")
        {
            return Err(format!("Строка {}: неожиданное поле «{k}»", i + 3).into());
        }
        if v.is_empty() {
            block = Some(k.into())
        }
        row.put(k, v.strip_prefix(' ').unwrap_or(v));
    }
    finish(&mut row, &mut block, &mut parts);
    if row.fields.is_empty() {
        return Err("После разделителя ожидается запись с ID".into());
    }
    rows.push(row);
    Ok((rows, sep.into()))
}

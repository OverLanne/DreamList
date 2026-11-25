//! User-facing descriptions for common filesystem failures, without card content.
use std::{error::Error, io};
pub fn describe(error: &(dyn Error + 'static)) -> String {
    let mut current = Some(error);
    while let Some(source) = current {
        if let Some(error) = source.downcast_ref::<io::Error>() {
            return match error.kind() {
                io::ErrorKind::StorageFull => "На диске недостаточно свободного места.".into(),
                io::ErrorKind::PermissionDenied => "Нет доступа к файлу или папке. Проверьте разрешения и повторите операцию.".into(),
                io::ErrorKind::ReadOnlyFilesystem => "Папка находится на диске, доступном только для чтения.".into(),
                io::ErrorKind::NotFound => "Файл или папка недоступны. Проверьте подключение библиотеки и наличие исходника.".into(),
                _ => error.to_string(),
            };
        }
        current = source.source();
    }
    error.to_string()
}

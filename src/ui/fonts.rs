//! Redistributable local fonts; system font fallback supplies emoji/other scripts.
pub const REGULAR: &[u8] = include_bytes!("../../assets/fonts/NotoSans-Regular.ttf");
pub const BOLD: &[u8] = include_bytes!("../../assets/fonts/NotoSans-Bold.ttf");
pub const ITALIC: &[u8] = include_bytes!("../../assets/fonts/NotoSans-Italic.ttf");
pub const BOLD_ITALIC: &[u8] = include_bytes!("../../assets/fonts/NotoSans-BoldItalic.ttf");
pub const FAMILY: iced::Font = iced::Font::with_name("Noto Sans");
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn bundled_faces_cover_russian_and_have_expected_styles() {
        for (bytes, bold, italic) in [
            (REGULAR, false, false),
            (BOLD, true, false),
            (ITALIC, false, true),
            (BOLD_ITALIC, true, true),
        ] {
            let face = ttf_parser::Face::parse(bytes, 0).unwrap();
            assert_eq!(face.is_bold(), bold);
            assert_eq!(face.is_italic(), italic);
            for character in
                "АБВГДЕЁЖЗИЙКЛМНОПРСТУФХЦЧШЩЪЫЬЭЮЯабвгдеёжзийклмнопрстуфхцчшщъыьэюя0123456789№"
                    .chars()
            {
                assert!(face.glyph_index(character).is_some(), "Missing {character}");
            }
        }
    }
}

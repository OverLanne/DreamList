//! Experimental rich-text document used to validate the iced input adapter.
pub mod blocks;
pub mod history;

use serde::{Deserialize, Serialize};
use unicode_segmentation::UnicodeSegmentation;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Marks {
    pub bold: bool,
    pub italic: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Glyph {
    pub text: String,
    pub marks: Marks,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Document {
    pub glyphs: Vec<Glyph>,
}

impl Document {
    pub fn plain(&self) -> String {
        self.glyphs.iter().map(|g| g.text.as_str()).collect()
    }

    /// Adapts plain-text editing to styled grapheme ranges. Prototype only:
    /// production editing must use explicit edit operations, not whole-buffer diff.
    pub fn reconcile(&mut self, text: &str, marks: Marks) {
        let next: Vec<&str> = text.graphemes(true).collect();
        let prefix = self
            .glyphs
            .iter()
            .zip(&next)
            .take_while(|(a, b)| a.text == **b)
            .count();
        let suffix = self.glyphs[prefix..]
            .iter()
            .rev()
            .zip(next[prefix..].iter().rev())
            .take_while(|(a, b)| a.text == **b)
            .count();
        let old_end = self.glyphs.len() - suffix;
        let new_end = next.len() - suffix;
        self.glyphs.splice(
            prefix..old_end,
            next[prefix..new_end].iter().map(|s| Glyph {
                text: (*s).into(),
                marks,
            }),
        );
    }

    pub fn toggle(&mut self, start: usize, end: usize, bold: bool) {
        let text = self.plain();
        let mut offset = 0;
        let all = self
            .glyphs
            .iter()
            .filter(|g| {
                let a = offset;
                offset += g.text.len();
                a < end && offset > start
            })
            .all(|g| if bold { g.marks.bold } else { g.marks.italic });
        offset = 0;
        for g in &mut self.glyphs {
            let a = offset;
            offset += g.text.len();
            if a < end && offset > start {
                if bold {
                    g.marks.bold = !all
                } else {
                    g.marks.italic = !all
                }
            }
        }
        debug_assert_eq!(text, self.plain());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn emoji_and_cyrillic_preserve_styles_across_insert_delete_and_json() {
        let mut d = Document::default();
        d.reconcile("Сон 👩‍🚀", Marks::default());
        d.toggle(0, 6, true);
        d.reconcile(
            "Сон яркий 👩‍🚀",
            Marks {
                italic: true,
                bold: false,
            },
        );
        assert!(d.glyphs[0].marks.bold);
        assert!(d.glyphs[4].marks.italic);
        assert_eq!(d.glyphs.last().unwrap().text, "👩‍🚀");
        let copy: Document = serde_json::from_str(&serde_json::to_string(&d).unwrap()).unwrap();
        assert_eq!(copy, d);
        d.reconcile("Сон 👩‍🚀", Marks::default());
        assert!(d.glyphs[0].marks.bold);
        assert_eq!(d.plain(), "Сон 👩‍🚀");
    }
}

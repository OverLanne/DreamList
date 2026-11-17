//! Explicit grapheme-based edits; no ambiguous whole-buffer matching.
use super::{Document, Glyph, Marks};
use std::ops::Range;
use unicode_segmentation::UnicodeSegmentation;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Selection {
    pub anchor: usize,
    pub focus: usize,
}
impl Selection {
    fn range(self) -> Range<usize> {
        self.anchor.min(self.focus)..self.anchor.max(self.focus)
    }
}
#[derive(Debug, Clone, PartialEq, Eq)]
struct Snapshot {
    document: Document,
    selection: Selection,
    typing: Marks,
}

#[derive(Debug, Clone, Default)]
pub struct EditHistory {
    pub document: Document,
    pub selection: Selection,
    pub typing: Marks,
    undo: Vec<Snapshot>,
    redo: Vec<Snapshot>,
}
impl EditHistory {
    fn snapshot(&self) -> Snapshot {
        Snapshot {
            document: self.document.clone(),
            selection: self.selection,
            typing: self.typing,
        }
    }
    fn apply(&mut self, snapshot: Snapshot) {
        self.document = snapshot.document;
        self.selection = snapshot.selection;
        self.typing = snapshot.typing;
    }
    fn checkpoint(&mut self) {
        self.undo.push(self.snapshot());
        self.redo.clear();
    }
    pub fn select(&mut self, anchor: usize, focus: usize) -> bool {
        if anchor > self.document.glyphs.len() || focus > self.document.glyphs.len() {
            return false;
        }
        self.selection = Selection { anchor, focus };
        true
    }
    /// IME callers commit the complete composition once; preedit is not persisted.
    pub fn insert(&mut self, text: &str) {
        let range = self.selection.range();
        if range.end > self.document.glyphs.len() {
            return;
        }
        if text.is_empty() && range.is_empty() {
            return;
        }
        self.checkpoint();
        let replacement: Vec<_> = text
            .graphemes(true)
            .map(|text| Glyph {
                text: text.into(),
                marks: self.typing,
            })
            .collect();
        let end = range.start + replacement.len();
        self.document.glyphs.splice(range, replacement);
        self.selection = Selection {
            anchor: end,
            focus: end,
        };
    }
    pub fn backspace(&mut self) {
        let original = self.selection;
        if self.selection.range().is_empty() {
            if self.selection.focus == 0 {
                return;
            }
            self.selection.anchor = self.selection.focus - 1;
        }
        self.insert("");
        if let Some(snapshot) = self.undo.last_mut() {
            snapshot.selection = original;
        }
    }
    pub fn delete(&mut self) {
        let original = self.selection;
        if self.selection.range().is_empty() {
            if self.selection.focus >= self.document.glyphs.len() {
                return;
            }
            self.selection.anchor = self.selection.focus + 1;
        }
        self.insert("");
        if let Some(snapshot) = self.undo.last_mut() {
            snapshot.selection = original;
        }
    }
    pub fn toggle(&mut self, bold: bool) {
        let range = self.selection.range();
        if range.end > self.document.glyphs.len() {
            return;
        }
        self.checkpoint();
        if range.is_empty() {
            if bold {
                self.typing.bold = !self.typing.bold;
            } else {
                self.typing.italic = !self.typing.italic;
            }
            return;
        }
        let all = self.document.glyphs[range.clone()]
            .iter()
            .all(|g| if bold { g.marks.bold } else { g.marks.italic });
        for glyph in &mut self.document.glyphs[range] {
            if bold {
                glyph.marks.bold = !all;
            } else {
                glyph.marks.italic = !all;
            }
        }
    }
    pub fn undo(&mut self) -> bool {
        if let Some(snapshot) = self.undo.pop() {
            self.redo.push(self.snapshot());
            self.apply(snapshot);
            true
        } else {
            false
        }
    }
    pub fn redo(&mut self) -> bool {
        if let Some(snapshot) = self.redo.pop() {
            self.undo.push(self.snapshot());
            self.apply(snapshot);
            true
        } else {
            false
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn repeated_words_keep_their_own_styles() {
        let mut editor = EditHistory::default();
        editor.insert("сон сон");
        editor.select(4, 7);
        editor.toggle(true);
        editor.select(0, 3);
        editor.insert("сон");
        assert!(editor.document.glyphs[4].marks.bold);
        assert!(!editor.document.glyphs[0].marks.bold);
        editor.undo();
        editor.undo();
        assert!(editor.document.glyphs.iter().all(|g| !g.marks.bold));
        editor.redo();
        assert!(editor.document.glyphs[4].marks.bold);
    }
    #[test]
    fn composition_and_emoji_delete_as_units() {
        let mut editor = EditHistory::default();
        editor.insert("Сон 👩‍🚀");
        let cursor = editor.selection;
        editor.backspace();
        assert_eq!(editor.document.plain(), "Сон ");
        editor.undo();
        assert_eq!(editor.selection, cursor);
        assert_eq!(editor.document.plain(), "Сон 👩‍🚀");
        editor.select(4, 5);
        editor.insert("月");
        assert_eq!(editor.document.plain(), "Сон 月");
        editor.undo();
        assert_eq!(editor.document.plain(), "Сон 👩‍🚀");
    }
    #[test]
    fn new_edit_discards_redo_and_invalid_selection_is_rejected() {
        let mut editor = EditHistory::default();
        editor.insert("А");
        editor.insert("Б");
        editor.undo();
        editor.insert("В");
        assert!(!editor.redo());
        assert!(!editor.select(999, 0));
        assert_eq!(editor.document.plain(), "АВ");
    }
}

//! Versioned block format shared by renderer and persistence.
use super::Marks;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Span {
    pub text: String,
    pub marks: Marks,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    Paragraph,
    Heading1,
    Heading2,
    Bullet,
    Numbered,
    Cell {
        row: usize,
        column: usize,
        columns: usize,
    },
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Block {
    pub kind: Kind,
    pub spans: Vec<Span>,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BlockDocument {
    pub version: u32,
    pub blocks: Vec<Block>,
}
impl Default for BlockDocument {
    fn default() -> Self {
        Self {
            version: 1,
            blocks: vec![Block {
                kind: Kind::Paragraph,
                spans: vec![],
            }],
        }
    }
}
impl BlockDocument {
    pub fn validate(&self) -> Result<(), String> {
        if self.version != 1 {
            return Err(format!(
                "Неподдерживаемая версия документа: {}",
                self.version
            ));
        }
        if self.blocks.is_empty() {
            return Err("Документ должен содержать хотя бы один абзац".into());
        }
        if self
            .blocks
            .iter()
            .flat_map(|b| &b.spans)
            .any(|s| s.text.contains(['\n', '\r']))
        {
            return Err("Перенос строки должен быть отдельным блоком".into());
        }
        Ok(())
    }
    pub fn plain(&self) -> String {
        self.join_blocks('\t')
    }

    /// TextKit attaches a paragraph style to each cell, including its terminator.
    pub fn paragraph_text(&self) -> String {
        self.join_blocks('\n')
    }

    fn join_blocks(&self, cell_separator: char) -> String {
        let mut text = String::new();
        for (index, block) in self.blocks.iter().enumerate() {
            if index > 0 {
                text.push(match block.kind {
                    Kind::Cell { column: 1.., .. } => cell_separator,
                    _ => '\n',
                });
            }
            for span in &block.spans {
                text.push_str(&span.text);
            }
        }
        text
    }
    /// Maps flat prototype spans to paragraphs without losing empty lines or marks.
    pub fn from_spans(spans: impl IntoIterator<Item = Span>) -> Self {
        let mut doc = Self::default();
        for span in spans {
            for (index, line) in span.text.split('\n').enumerate() {
                if index > 0 {
                    doc.blocks.push(Block {
                        kind: Kind::Paragraph,
                        spans: vec![],
                    });
                }
                doc.blocks
                    .last_mut()
                    .expect("initial paragraph")
                    .spans
                    .push(Span {
                        text: line.into(),
                        marks: span.marks,
                    });
            }
        }
        doc.normalize();
        doc
    }
    pub fn normalize(&mut self) {
        for block in &mut self.blocks {
            let mut spans: Vec<Span> = vec![];
            for span in std::mem::take(&mut block.spans) {
                if span.text.is_empty() {
                    continue;
                }
                if let Some(last) = spans.last_mut()
                    && last.marks == span.marks
                {
                    last.text.push_str(&span.text);
                } else {
                    spans.push(span);
                }
            }
            block.spans = spans;
        }
    }
    pub fn from_plain(text: &str) -> Self {
        Self {
            version: 1,
            blocks: text
                .replace("\r\n", "\n")
                .replace('\r', "\n")
                .split('\n')
                .map(|s| Block {
                    kind: Kind::Paragraph,
                    spans: vec![Span {
                        text: s.into(),
                        marks: Marks::default(),
                    }],
                })
                .collect(),
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn blocks_preserve_blank_lines_and_styled_lists() {
        let mut doc = BlockDocument::from_plain("Сон\n\n月 🌙\n");
        doc.blocks[0].kind = Kind::Heading1;
        doc.blocks[2].kind = Kind::Numbered;
        doc.blocks[2].spans[0].marks.italic = true;
        doc.normalize();
        assert_eq!(doc.plain(), "Сон\n\n月 🌙\n");
        let decoded: BlockDocument =
            serde_json::from_str(&serde_json::to_string(&doc).unwrap()).unwrap();
        assert_eq!(doc, decoded);
        assert!(decoded.validate().is_ok());
    }
    #[test]
    fn mixed_spans_split_into_blocks_without_losing_marks() {
        let doc = BlockDocument::from_spans([
            Span {
                text: "Заголовок\nНачало ".into(),
                marks: Marks {
                    bold: true,
                    italic: false,
                },
            },
            Span {
                text: "сна\n\n".into(),
                marks: Marks {
                    bold: false,
                    italic: true,
                },
            },
        ]);
        assert_eq!(doc.blocks.len(), 4);
        assert_eq!(doc.blocks[1].spans.len(), 2);
        assert!(doc.blocks[1].spans[1].marks.italic);
        assert_eq!(doc.plain(), "Заголовок\nНачало сна\n\n");
        assert!(doc.validate().is_ok());
    }
    #[test]
    fn unknown_versions_and_inline_newlines_are_rejected() {
        let mut doc = BlockDocument {
            version: 2,
            ..Default::default()
        };
        assert!(doc.validate().is_err());
        doc.version = 1;
        doc.blocks[0].spans.push(Span {
            text: "a\nb".into(),
            marks: Marks::default(),
        });
        assert!(doc.validate().is_err());
    }
}

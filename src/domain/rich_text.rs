use crate::editor::{
    Marks,
    blocks::{BlockDocument, Kind, Span},
};
use serde::{Deserialize, Serialize};
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum Block {
    Paragraph {
        spans: Vec<Span>,
    },
    Heading {
        level: u8,
        spans: Vec<Span>,
    },
    List {
        ordered: bool,
        items: Vec<Vec<Span>>,
    },
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Document {
    pub version: u32,
    pub blocks: Vec<Block>,
}
impl Default for Document {
    fn default() -> Self {
        Self {
            version: 1,
            blocks: vec![Block::Paragraph { spans: vec![] }],
        }
    }
}
impl Document {
    pub fn validate(&self) -> Result<(), String> {
        if self.version != 1 {
            return Err("Неподдерживаемая версия описания".into());
        }
        if self.blocks.is_empty() {
            return Err("Описание должно иметь хотя бы один блок".into());
        }
        for block in &self.blocks {
            let paragraphs = match block {
                Block::Paragraph { spans } => vec![spans],
                Block::Heading { level, spans } => {
                    if ![1, 2].contains(level) {
                        return Err("Допустимы заголовки H1/H2".into());
                    }
                    vec![spans]
                }
                Block::List { items, .. } => {
                    if items.is_empty() {
                        return Err("Список должен иметь пункты".into());
                    }
                    items.iter().collect()
                }
            };
            if paragraphs
                .into_iter()
                .flatten()
                .any(|span| span.text.contains(['\r', '\n']))
            {
                return Err("Перенос строки должен разделять блоки".into());
            }
        }
        Ok(())
    }
    fn plain_lines(&self) -> impl Iterator<Item = &[Span]> {
        self.blocks
            .iter()
            .flat_map(|block| match block {
                Block::Paragraph { spans } | Block::Heading { spans, .. } => {
                    std::slice::from_ref(spans)
                }
                Block::List { items, .. } => items,
            })
            .map(Vec::as_slice)
    }
    pub fn plain(&self) -> String {
        let mut value = String::new();
        for (index, spans) in self.plain_lines().enumerate() {
            if index > 0 {
                value.push('\n');
            }
            for span in spans {
                value.push_str(&span.text);
            }
        }
        value
    }
    pub fn plain_preview(&self, limit: usize) -> String {
        self.plain_lines()
            .enumerate()
            .flat_map(|(index, spans)| {
                (index > 0)
                    .then_some('\n')
                    .into_iter()
                    .chain(spans.iter().flat_map(|span| span.text.chars()))
            })
            .take(limit)
            .collect()
    }
    pub fn from_plain(value: &str) -> Self {
        Self::from_editor(&BlockDocument::from_plain(value))
            .expect("plain text produces valid blocks")
    }
    pub fn from_editor(editor: &BlockDocument) -> Result<Self, String> {
        editor.validate()?;
        let mut blocks = Vec::new();
        for block in &editor.blocks {
            let spans = block.spans.clone();
            match block.kind {
                Kind::Paragraph => blocks.push(Block::Paragraph { spans }),
                Kind::Heading1 | Kind::Heading2 => blocks.push(Block::Heading {
                    level: if block.kind == Kind::Heading1 { 1 } else { 2 },
                    spans,
                }),
                Kind::Bullet | Kind::Numbered => {
                    let ordered = block.kind == Kind::Numbered;
                    if let Some(Block::List {
                        ordered: previous,
                        items,
                    }) = blocks.last_mut()
                        && *previous == ordered
                    {
                        items.push(spans)
                    } else {
                        blocks.push(Block::List {
                            ordered,
                            items: vec![spans],
                        })
                    }
                }
            }
        }
        Ok(Self {
            version: editor.version,
            blocks,
        })
    }
    pub fn to_editor(&self) -> Result<BlockDocument, String> {
        self.validate()?;
        let mut blocks = Vec::new();
        for block in &self.blocks {
            match block {
                Block::Paragraph { spans } => blocks.push(crate::editor::blocks::Block {
                    kind: Kind::Paragraph,
                    spans: spans.clone(),
                }),
                Block::Heading { level, spans } => blocks.push(crate::editor::blocks::Block {
                    kind: if *level == 1 {
                        Kind::Heading1
                    } else {
                        Kind::Heading2
                    },
                    spans: spans.clone(),
                }),
                Block::List { ordered, items } => {
                    for spans in items {
                        blocks.push(crate::editor::blocks::Block {
                            kind: if *ordered {
                                Kind::Numbered
                            } else {
                                Kind::Bullet
                            },
                            spans: spans.clone(),
                        })
                    }
                }
            }
        }
        Ok(BlockDocument {
            version: self.version,
            blocks,
        })
    }
    pub fn normalize(&mut self) {
        for block in &mut self.blocks {
            match block {
                Block::Paragraph { spans } | Block::Heading { spans, .. } => normalize_spans(spans),
                Block::List { items, .. } => {
                    for spans in items {
                        normalize_spans(spans)
                    }
                }
            }
        }
    }
}
fn normalize_spans(spans: &mut Vec<Span>) {
    let mut merged: Vec<Span> = vec![];
    for span in std::mem::take(spans) {
        if span.text.is_empty() {
            continue;
        }
        if let Some(last) = merged.last_mut()
            && last.marks == span.marks
        {
            last.text.push_str(&span.text)
        } else {
            merged.push(span)
        }
    }
    *spans = merged;
}
pub fn plain_span(value: impl Into<String>) -> Span {
    Span {
        text: value.into(),
        marks: Marks::default(),
    }
}

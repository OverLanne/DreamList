use dreamlist::editor::{Document, Marks};
use iced::advanced::text::{Highlighter, highlighter};
use iced::widget::{button, column, container, row, text, text_editor};
use iced::{Element, Font, Task, Theme, font};
use std::ops::Range;

fn main() -> iced::Result {
    iced::application(Editor::default, Editor::update, Editor::view)
        .title("DreamList · прототип редактора")
        .theme(Theme::Dark)
        .run()
}

struct Editor {
    content: text_editor::Content,
    document: Document,
    undo: Vec<(Document, text_editor::Cursor)>,
    redo: Vec<(Document, text_editor::Cursor)>,
    typing: Marks,
    status: String,
}
impl Default for Editor {
    fn default() -> Self {
        let mut document = Document::default();
        document.reconcile(
            "Сон начинается здесь. Выделите текст и выберите стиль.\nКириллица и emoji: 👩‍🚀 🌙",
            Marks::default(),
        );
        Self {
            content: text_editor::Content::with_text(&document.plain()),
            document,
            undo: vec![],
            redo: vec![],
            typing: Marks::default(),
            status: String::new(),
        }
    }
}
#[derive(Debug, Clone)]
enum Message {
    Input(text_editor::Action),
    Bold,
    Italic,
    Undo,
    Redo,
    RoundTrip,
}
impl Editor {
    fn checkpoint(&mut self) {
        self.undo
            .push((self.document.clone(), self.content.cursor()));
        self.redo.clear();
    }
    fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::Input(action) => {
                if action.is_edit() {
                    self.checkpoint();
                }
                self.content.perform(action);
                self.document.reconcile(&self.content.text(), self.typing);
            }
            Message::Bold | Message::Italic => {
                let bold = matches!(message, Message::Bold);
                let cursor = self.content.cursor();
                if let Some(anchor) = cursor.selection {
                    let source = self.content.text();
                    let offset = |p: text_editor::Position| -> usize {
                        source
                            .split_inclusive('\n')
                            .take(p.line)
                            .map(str::len)
                            .sum::<usize>()
                            + p.column
                    };
                    let a = offset(anchor);
                    let b = offset(cursor.position);
                    self.checkpoint();
                    self.document.toggle(a.min(b), a.max(b), bold);
                } else if bold {
                    self.typing.bold = !self.typing.bold;
                } else {
                    self.typing.italic = !self.typing.italic;
                }
            }
            Message::Undo | Message::Redo => {
                let undo = matches!(message, Message::Undo);
                let source = if undo { &mut self.undo } else { &mut self.redo };
                if let Some((doc, cursor)) = source.pop() {
                    let old = (self.document.clone(), self.content.cursor());
                    if undo {
                        self.redo.push(old)
                    } else {
                        self.undo.push(old)
                    }
                    self.document = doc;
                    self.content = text_editor::Content::with_text(&self.document.plain());
                    self.content.move_to(cursor);
                }
            }
            Message::RoundTrip => {
                let result = serde_json::to_string(&self.document)
                    .and_then(|s| serde_json::from_str::<Document>(&s));
                self.status = match result {
                    Ok(doc) if doc == self.document => "JSON: текст и стили сохранены".into(),
                    _ => "Ошибка сериализации".into(),
                };
            }
        }
        Task::none()
    }
    fn view(&self) -> Element<'_, Message> {
        container(column![
            text("Прототип визуального ввода").size(24),
            row![button("Жирный").on_press(Message::Bold),button("Курсив").on_press(Message::Italic),button("Отменить").on_press(Message::Undo),button("Повторить").on_press(Message::Redo),button("Проверить JSON").on_press(Message::RoundTrip)].spacing(8),
            text_editor(&self.content).on_action(Message::Input).height(400).size(20)
                .highlight_with::<Styled>(self.document.clone(), |marks,_| highlighter::Format {color:None,font:Some(Font {weight:if marks.bold {font::Weight::Bold}else{font::Weight::Normal},style:if marks.italic {font::Style::Italic}else{font::Style::Normal},..Font::DEFAULT})}),
            text(&self.status),
            text("Исследовательская версия: заголовки, списки, IME и системные сочетания ещё требуют проверки.")
        ].spacing(16)).padding(24).into()
    }
}
struct Styled {
    document: Document,
    line: usize,
}
impl Highlighter for Styled {
    type Settings = Document;
    type Highlight = Marks;
    type Iterator<'a> = std::vec::IntoIter<(Range<usize>, Marks)>;
    fn new(settings: &Document) -> Self {
        Self {
            document: settings.clone(),
            line: 0,
        }
    }
    fn update(&mut self, settings: &Document) {
        self.document = settings.clone();
        self.line = 0;
    }
    fn change_line(&mut self, line: usize) {
        self.line = line;
    }
    fn current_line(&self) -> usize {
        self.line
    }
    fn highlight_line(&mut self, line: &str) -> Self::Iterator<'_> {
        let plain = self.document.plain();
        let start = plain
            .split_inclusive('\n')
            .take(self.line)
            .map(str::len)
            .sum::<usize>();
        self.line += 1;
        let mut offset = 0;
        self.document
            .glyphs
            .iter()
            .filter_map(|g| {
                let a = offset;
                offset += g.text.len();
                if a >= start && a < start + line.len() {
                    Some((a - start..offset - start, g.marks))
                } else {
                    None
                }
            })
            .collect::<Vec<_>>()
            .into_iter()
    }
}

use dreamlist::editor::{Document, Marks, history::EditHistory};
use iced::advanced::text::{Highlighter, highlighter};
use iced::widget::{button, column, container, row, text, text_editor};
use iced::{Element, Font, Task, Theme, font};
use std::ops::Range;
use unicode_segmentation::UnicodeSegmentation;

fn main() -> iced::Result {
    iced::application(Editor::default, Editor::update, Editor::view)
        .title("DreamList · прототип редактора")
        .theme(Theme::Dark)
        .run()
}

struct Editor {
    content: text_editor::Content,
    document: Document,
    history: EditHistory,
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
            history: {
                let mut h = EditHistory::default();
                h.document = document.clone();
                h
            },
            document,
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
    fn sync_selection(&mut self) {
        let cursor = self.content.cursor();
        let source = self.content.text();
        let offset = |p: text_editor::Position| {
            let bytes = source
                .split_inclusive('\n')
                .take(p.line)
                .map(str::len)
                .sum::<usize>()
                + p.column;
            source
                .get(..bytes)
                .map(|s| s.graphemes(true).count())
                .unwrap_or(0)
        };
        self.history.select(
            offset(cursor.selection.unwrap_or(cursor.position)),
            offset(cursor.position),
        );
    }
    fn refresh(&mut self) {
        self.document = self.history.document.clone();
        let source = self.document.plain();
        self.content = text_editor::Content::with_text(&source);
        let position = |index: usize| {
            let prefix: String = source.graphemes(true).take(index).collect();
            text_editor::Position {
                line: prefix.matches('\n').count(),
                column: prefix.rsplit('\n').next().unwrap_or("").len(),
            }
        };
        let selection = self.history.selection;
        self.content.move_to(text_editor::Cursor {
            position: position(selection.focus),
            selection: if selection.anchor != selection.focus {
                Some(position(selection.anchor))
            } else {
                None
            },
        });
    }
    fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::Input(action) => {
                self.sync_selection();
                match action {
                    text_editor::Action::Edit(edit) => {
                        match edit {
                            text_editor::Edit::Insert(c) => self.history.insert(&c.to_string()),
                            text_editor::Edit::Paste(text) => self.history.insert(&text),
                            text_editor::Edit::Enter => self.history.insert("\n"),
                            text_editor::Edit::Backspace => self.history.backspace(),
                            text_editor::Edit::Delete => self.history.delete(),
                            text_editor::Edit::Indent => self.history.insert("\t"),
                            text_editor::Edit::Unindent => {
                                self.status =
                                    "Снятие отступа ещё не реализовано в прототипе".into();
                            }
                        }
                        self.refresh();
                    }
                    action => {
                        self.content.perform(action);
                        self.sync_selection();
                    }
                }
            }
            Message::Bold | Message::Italic => {
                self.sync_selection();
                self.history.toggle(matches!(message, Message::Bold));
                self.refresh();
            }
            Message::Undo => {
                self.history.undo();
                self.refresh();
            }
            Message::Redo => {
                self.history.redo();
                self.refresh();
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

use iced::widget::{column, container, text};
use iced::{Element, Task};

fn main() -> iced::Result {
    iced::application(App::default, App::update, App::view)
        .font(dreamlist::ui::fonts::REGULAR)
        .font(dreamlist::ui::fonts::BOLD)
        .font(dreamlist::ui::fonts::ITALIC)
        .font(dreamlist::ui::fonts::BOLD_ITALIC)
        .default_font(dreamlist::ui::fonts::FAMILY)
        .title("DreamList")
        .theme(iced::Theme::Dark)
        .window_size((1280.0, 850.0))
        .run()
}

#[derive(Default)]
struct App;

#[derive(Debug, Clone)]
enum Message {}

impl App {
    fn update(&mut self, message: Message) -> Task<Message> {
        match message {}
    }

    fn view(&self) -> Element<'_, Message> {
        container(column![text("DreamList").size(30), text("Библиотека снов")].spacing(12))
            .padding(24)
            .into()
    }
}

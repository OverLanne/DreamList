//! Visual geometry probe. Fixture labels are not stored in a user library.
use iced::widget::{button, column, container, float, mouse_area, row, text};
use iced::{Background, Border, Color, Element, Fill, Subscription, Task, Theme};
use std::time::Instant;

fn main() -> iced::Result {
    iced::application(Cards::default, Cards::update, Cards::view)
        .title("DreamList · прототип карточек")
        .theme(Theme::custom(
            "Lunaris",
            iced::theme::Palette {
                background: Color::from_rgb8(6, 6, 7),
                text: Color::from_rgb8(242, 242, 242),
                primary: Color::from_rgb8(128, 51, 204),
                success: Color::from_rgb8(90, 150, 110),
                warning: Color::from_rgb8(180, 145, 70),
                danger: Color::from_rgb8(230, 65, 65),
            },
        ))
        .subscription(Cards::subscription)
        .window_size((1000., 720.))
        .run()
}
#[derive(Default)]
struct Cards {
    hover: Option<usize>,
    values: [f32; 4],
    last: Option<Instant>,
    reduce: bool,
}
#[derive(Debug, Clone)]
enum Message {
    Hover(usize),
    Leave(usize),
    Tick(Instant),
    Reduce,
}
impl Cards {
    fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::Hover(i) => self.hover = Some(i),
            Message::Leave(i) => {
                if self.hover == Some(i) {
                    self.hover = None
                }
            }
            Message::Reduce => {
                self.reduce = !self.reduce;
            }
            Message::Tick(now) => {
                let dt = self
                    .last
                    .map(|t| now.duration_since(t).as_secs_f32())
                    .unwrap_or(0.0)
                    .min(0.05);
                self.last = Some(now);
                for (i, value) in self.values.iter_mut().enumerate() {
                    let target = if self.hover == Some(i) { 1.0 } else { 0.0 };
                    if self.reduce {
                        *value = target;
                    } else if *value < target {
                        *value = (*value + dt / 0.5).min(target)
                    } else {
                        *value = (*value - dt / 0.5).max(target)
                    }
                }
            }
        }
        Task::none()
    }
    fn subscription(&self) -> Subscription<Message> {
        iced::window::frames().map(Message::Tick)
    }
    fn view(&self) -> Element<'_, Message> {
        let mut cards = row![].spacing(16);
        for i in 0..4 {
            let value = self.values[i];
            let details = if value > 0.5 {
                "Обитель · Азатти\nФрагмент описания\nМедиа: 0 · Связи: 2"
            } else {
                ""
            };
            let inside = column![
                text(format!("№{}", i + 1)).size(14),
                iced::widget::Space::new().height(Fill),
                text(if i == 1 {
                    ""
                } else {
                    "Название сна"
                })
                .size(22),
                text("17.11.2026 08:00").size(14),
                text(details).size(14)
            ]
            .spacing(12);
            let tile = container(inside)
                .padding(12)
                .width(200)
                .height(500)
                .style(move |_| container::Style {
                    background: Some(Background::Gradient(
                        iced::gradient::Linear::new(iced::Radians(std::f32::consts::PI))
                            .add_stop(0., Color::from_rgb8(24, 24, 30))
                            .add_stop(1., Color::BLACK)
                            .into(),
                    )),
                    border: Border {
                        color: Color::from_rgba(1., 1., 1., 0.05 + value * 0.15),
                        width: 1.,
                        radius: 12.into(),
                    },
                    ..Default::default()
                });
            cards = cards.push(
                mouse_area(float(tile).scale(if self.reduce { 1. } else { 1. + 0.025 * value }))
                    .on_enter(Message::Hover(i))
                    .on_exit(Message::Leave(i)),
            );
        }
        container(column![row![text("Карточки · геометрия 2:5").size(30),button(if self.reduce {"Анимация выключена"}else{"Уменьшить движение"}).on_press(Message::Reduce)].spacing(24),cards,text("Прототип: hover scale и границы. Обложки, плавное раскрытие, фокус и системная настройка ещё не приняты.").size(14)].spacing(24)).padding(32).into()
    }
}

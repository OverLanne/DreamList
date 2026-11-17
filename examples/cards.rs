//! Visual geometry probe using an original procedural fixture, no user media.
use dreamlist::ui::motion::Transition;
use iced::widget::{
    button, column, container, float, image, mouse_area, row, scrollable, stack, text,
};
use iced::{Background, Border, Color, Element, Fill, Subscription, Task, Theme};
use std::time::Instant;
fn main() -> iced::Result {
    iced::application(Cards::default, Cards::update, Cards::view)
        .font(dreamlist::ui::fonts::REGULAR)
        .font(dreamlist::ui::fonts::BOLD)
        .font(dreamlist::ui::fonts::ITALIC)
        .font(dreamlist::ui::fonts::BOLD_ITALIC)
        .default_font(dreamlist::ui::fonts::FAMILY)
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
        .window_size((1280., 850.))
        .run()
}
struct Cards {
    window_size: iced::Size,
    height: Transition,
    hover: Option<usize>,
    focus: Option<usize>,
    outer: [Transition; 4],
    inner: [Transition; 4],
    last: Option<Instant>,
    reduce: bool,
    system_reduce: bool,
    cover: image::Handle,
    status: String,
}
impl Default for Cards {
    fn default() -> Self {
        // Geometric checkerboard makes zoom and clipping easy to inspect.
        let mut pixels = Vec::with_capacity(200 * 500 * 4);
        for y in 0..500 {
            for x in 0..200 {
                let light = (x / 25 + y / 25) % 2 == 0;
                pixels.extend_from_slice(if light {
                    &[68, 62, 83, 255]
                } else {
                    &[30, 29, 40, 255]
                });
            }
        }
        #[cfg(target_os = "macos")]
        let system_reduce = dreamlist::platform::macos::reduced_motion(
            objc2::MainThreadMarker::new().expect("main thread"),
        );
        #[cfg(not(target_os = "macos"))]
        let system_reduce = false;
        Self {
            window_size: iced::Size::new(1280., 850.),
            height: {
                let mut height = Transition::default();
                height.target(500., 0., true);
                height
            },
            hover: None,
            focus: None,
            outer: Default::default(),
            inner: Default::default(),
            last: None,
            reduce: false,
            system_reduce,
            cover: image::Handle::from_rgba(200, 500, pixels),
            status: "Tab / Shift+Tab — фокус, Enter — открыть, Esc — снять фокус".into(),
        }
    }
}
#[derive(Debug, Clone)]
enum Message {
    Resize(iced::Size),
    Hover(usize),
    Leave(usize),
    Tick(Instant),
    Reduce,
    Key(iced::keyboard::Event),
    Open(usize),
}
impl Cards {
    fn update(&mut self, message: Message) -> Task<Message> {
        let was_animating = self
            .outer
            .iter()
            .chain(self.inner.iter())
            .chain(std::iter::once(&self.height))
            .any(Transition::active);
        match message {
            Message::Resize(size) => self.window_size = size,
            Message::Hover(i) => self.hover = Some(i),
            Message::Leave(i) => {
                if self.hover == Some(i) {
                    self.hover = None
                }
            }
            Message::Reduce => self.reduce = !self.reduce,
            Message::Open(i) => self.status = format!("Открыта тестовая карточка №{}", i + 1),
            Message::Key(iced::keyboard::Event::KeyPressed { key, modifiers, .. }) => {
                use iced::keyboard::{Key, key::Named};
                match key {
                    Key::Named(Named::Tab) => {
                        self.focus = Some(match self.focus {
                            None => {
                                if modifiers.shift() {
                                    3
                                } else {
                                    0
                                }
                            }
                            Some(i) => {
                                if modifiers.shift() {
                                    (i + 3) % 4
                                } else {
                                    (i + 1) % 4
                                }
                            }
                        })
                    }
                    Key::Named(Named::Escape) => self.focus = None,
                    Key::Named(Named::Enter) => {
                        if let Some(i) = self.focus {
                            self.status = format!("Открыта тестовая карточка №{}", i + 1)
                        }
                    }
                    _ => {}
                }
            }
            Message::Key(_) => {}
            Message::Tick(now) => {
                let dt = self
                    .last
                    .map(|last| now.duration_since(last).as_secs_f32())
                    .unwrap_or(0.);
                self.last = Some(now);
                self.height.tick(dt);
                for animation in self.outer.iter_mut().chain(self.inner.iter_mut()) {
                    animation.tick(dt);
                }
            }
        }
        let reduce = self.reduce || self.system_reduce;
        self.height.target(
            dreamlist::ui::card_layout::Density::for_window(
                self.window_size.width,
                self.window_size.height,
            )
            .card_height(200.),
            0.3,
            reduce,
        );
        for i in 0..4 {
            let target = if self.hover == Some(i) || self.focus == Some(i) {
                1.
            } else {
                0.
            };
            self.outer[i].target(target, 0.3, reduce);
            self.inner[i].target(target, 0.5, reduce);
        }
        if !was_animating {
            self.last = None;
        }
        Task::none()
    }
    fn subscription(&self) -> Subscription<Message> {
        Subscription::batch([
            if self
                .outer
                .iter()
                .chain(self.inner.iter())
                .chain(std::iter::once(&self.height))
                .any(Transition::active)
            {
                iced::window::frames().map(Message::Tick)
            } else {
                Subscription::none()
            },
            iced::keyboard::listen().map(Message::Key),
            iced::window::resize_events().map(|(_, size)| Message::Resize(size)),
        ])
    }
    fn view(&self) -> Element<'_, Message> {
        let density = dreamlist::ui::card_layout::Density::for_window(
            self.window_size.width,
            self.window_size.height,
        );
        let card_height = self.height.value();
        let mut cards = row![].spacing(16);
        let reduce = self.reduce || self.system_reduce;
        for i in 0..4 {
            let outer = self.outer[i].value();
            let inner = self.inner[i].value();
            let focused = self.focus == Some(i);
            let cover = image(self.cover.clone())
                .content_fit(iced::ContentFit::Cover)
                .width(200)
                .height(card_height)
                .border_radius(12)
                .scale(if reduce { 1. } else { 1. + 0.1 * inner });
            let shade = container(iced::widget::Space::new())
                .width(200)
                .height(card_height)
                .style(move |_| container::Style {
                    background: Some(Background::Gradient(
                        iced::gradient::Linear::new(iced::Radians(std::f32::consts::PI))
                            .add_stop(0., Color::from_rgba(0., 0., 0., 0.05 + inner * 0.15))
                            .add_stop(1., Color::from_rgba(0., 0., 0., 0.95))
                            .into(),
                    )),
                    border: Border {
                        radius: 12.into(),
                        ..Default::default()
                    },
                    ..Default::default()
                });
            let details = container(
                text("Обитель · Азатти\nФрагмент описания\nМедиа: 0 · Связи: 2")
                    .size(14)
                    .color(Color::from_rgba(0.95, 0.95, 0.95, inner)),
            )
            .height(72. * inner)
            .clip(true);
            let content = container(
                column![
                    text(format!("№{}", i + 1)).size(14),
                    iced::widget::Space::new().height(Fill),
                    text(if i == 1 {
                        ""
                    } else {
                        "Название сна"
                    })
                    .size(22),
                    text("17.11.2026 08:00").size(14),
                    details
                ]
                .spacing(12),
            )
            .width(200)
            .height(card_height)
            .padding(12)
            .style(move |_| container::Style {
                border: Border {
                    color: Color::from_rgba(
                        1.,
                        1.,
                        1.,
                        if focused { 0.8 } else { 0.07 + outer * 0.13 },
                    ),
                    width: if focused { 2. } else { 1. },
                    radius: 12.into(),
                },
                ..Default::default()
            });
            let tile = stack![cover, shade, content];
            cards = cards.push(
                mouse_area(float(tile).scale(if reduce { 1. } else { 1. + 0.025 * outer }))
                    .on_enter(Message::Hover(i))
                    .on_exit(Message::Leave(i))
                    .on_press(Message::Open(i)),
            );
        }
        scrollable(
            container(
                column![
                    row![
                        text(if density == dreamlist::ui::card_layout::Density::Compact {
                            "Карточки · компактные"
                        } else {
                            "Карточки · геометрия 2:5"
                        })
                        .size(30),
                        button(if reduce {
                            "Движение уменьшено"
                        } else {
                            "Уменьшить движение"
                        })
                        .on_press(Message::Reduce)
                    ]
                    .spacing(24),
                    cards.wrap(),
                    text(&self.status).size(14)
                ]
                .spacing(24),
            )
            .padding(24),
        )
        .into()
    }
}

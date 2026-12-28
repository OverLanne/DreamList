//! Render the compact copy result without sending animation ticks to the shell.
use super::*;
use iced::widget::column;
use iced::{
    Point,
    advanced::{
        Clipboard, Renderer as _,
        svg::{Handle as SvgHandle, Renderer as _, Svg},
    },
};
use std::{sync::OnceLock, time::Duration};

const DURATION: Duration = Duration::from_millis(1550);
const CHART: f32 = 218.;
const GAP: f32 = 18.;
const TOP: f32 = 24.;
const HEIGHT: f32 = 160.;
const BADGE: f32 = 18.;

fn ramp(t: f32, start: f32, end: f32) -> f32 {
    let x = ((t - start) / (end - start)).clamp(0., 1.);
    x * x * (3. - 2. * x)
}

fn square(center: Point, side: f32) -> Rectangle {
    Rectangle {
        x: center.x - side / 2.,
        y: center.y - side / 2.,
        width: side,
        height: side,
    }
}

struct Animation {
    start: Option<Instant>,
    accent: Color,
    muted: Color,
    saved: u8,
}

impl Animation {
    fn ring_percent(&self, t: f32) -> u8 {
        let gain = 1. - (1. - ((t - 0.52) / 0.48).clamp(0., 1.)).powi(3);
        (gain * f32::from(self.saved)).round() as u8
    }
    fn moving(&self, now: Instant) -> bool {
        // Once the stamp lands and the last whole percent has appeared,
        // any remaining caption fade schedules its own frames.
        let t = self.progress(now);
        t < 0.715 || self.ring_percent(t) != self.saved
    }
    fn progress(&self, now: Instant) -> f32 {
        self.start.map_or(1., |start| {
            (now.saturating_duration_since(start).as_secs_f32() / DURATION.as_secs_f32()).min(1.)
        })
    }
}

fn stamp(bounds: Rectangle, t: f32) -> Rectangle {
    let f = ramp(t, 0.325, 0.715);
    let arc = (std::f32::consts::PI * f).sin().max(0.);
    let origin = bounds.center();
    let end = Point::new(
        bounds.x + CHART + GAP + BADGE / 2.,
        bounds.y + TOP + BADGE / 2.,
    );
    let pos = Point::new(
        origin.x + (end.x - origin.x) * f - 68. * arc,
        origin.y + (end.y - origin.y) * f - 26. * arc,
    );
    let hit = 1. + 0.16 * (1. - ramp(t, 0., 0.105))
        - 0.06 * (std::f32::consts::PI * ramp(t, 0.05, 0.18)).sin();
    square(pos, hit * (72. - (72. - BADGE) * f))
}

fn tick(progress: f32) -> SvgHandle {
    // Cache a bounded set of strokes, including the static final tick.
    static TICKS: [OnceLock<SvgHandle>; 17] = [const { OnceLock::new() }; 17];
    let i = (progress * 16.).round() as usize;
    TICKS[i].get_or_init(||{
        let dash=48.*i as f32/16.;
        SvgHandle::from_memory(format!(r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 72 72"><path d="M20 36l11 11 22-23" fill="none" stroke="white" stroke-width="6" stroke-linecap="round" stroke-linejoin="round" stroke-dasharray="{dash} 80"/></svg>"#).into_bytes())
    }).clone()
}

impl Widget<Message, iced::Theme, iced::Renderer> for Animation {
    fn size(&self) -> Size<Length> {
        Size::new(Fill, HEIGHT.into())
    }
    fn layout(
        &mut self,
        _: &mut Tree,
        _: &iced::Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        layout::atomic(limits, Fill, HEIGHT)
    }
    fn update(
        &mut self,
        _: &mut Tree,
        e: &iced::Event,
        l: Layout<'_>,
        _: mouse::Cursor,
        _: &iced::Renderer,
        _: &mut dyn Clipboard,
        sh: &mut iced::advanced::Shell<'_, Message>,
        v: &Rectangle,
    ) {
        if let iced::Event::Window(iced::window::Event::RedrawRequested(now)) = e
            && l.bounds().intersects(v)
            && self.moving(*now)
        {
            sh.request_redraw_at(*now + crate::ui::effects::FRAME_INTERVAL);
        }
    }
    fn draw(
        &self,
        _: &Tree,
        r: &mut iced::Renderer,
        _: &iced::Theme,
        _: &renderer::Style,
        l: Layout<'_>,
        _: mouse::Cursor,
        v: &Rectangle,
    ) {
        let b = l.bounds();
        let Some(clip) = b.intersection(v) else {
            return;
        };
        let t = self.progress(Instant::now());
        r.with_layer(clip, |r| {
            let ring = square(Point::new(b.x + CHART / 2., b.center_y()), 134.);
            if t > 0.52 {
                let a = ramp(t, 0.52, 0.69);
                crate::ui::effects::draw_ring(r, ring, self.muted.scale_alpha(0.16 * a), 100);
                crate::ui::effects::draw_ring(
                    r,
                    ring,
                    self.accent.scale_alpha(a),
                    usize::from(self.ring_percent(t)),
                );
            }
            // The glints belong to the impact point. Only the ink follows the arc.
            let glow = ramp(t, 0.04, 0.17) * (1. - ramp(t, 0.31, 0.57));
            if glow > 0. {
                let origin = b.center();
                for (size, opacity) in [(86., 0.4), (102., 0.18)] {
                    r.fill_quad(
                        renderer::Quad {
                            bounds: square(origin, size),
                            border: iced::border::rounded(size / 2.)
                                .width(1.)
                                .color(self.accent.scale_alpha(glow * opacity)),
                            ..Default::default()
                        },
                        Color::TRANSPARENT,
                    );
                }
                for (x, y, n) in [
                    (-64., -20., 4.),
                    (62., 29., 4.),
                    (55., -32., 3.),
                    (-59., 34., 3.),
                    (-75., 8., 13.),
                    (72., -9., 10.),
                ] {
                    let p = Point::new(origin.x + x, origin.y + y);
                    let w = f32::min(n, 3.);
                    for (width, height) in [(n, w), (w, n)] {
                        r.fill_quad(
                            renderer::Quad {
                                bounds: Rectangle {
                                    x: p.x - width / 2.,
                                    y: p.y - height / 2.,
                                    width,
                                    height,
                                },
                                border: iced::border::rounded(2.),
                                ..Default::default()
                            },
                            self.accent.scale_alpha(glow),
                        );
                    }
                }
            }
            let face = stamp(b, t);
            let c = self.accent.scale_alpha(ramp(t, 0., 0.055));
            let f = ramp(t, 0.325, 0.715);
            r.fill_quad(
                renderer::Quad {
                    bounds: face,
                    border: iced::border::rounded(face.width / 2.)
                        .width(1.6)
                        .color(c.scale_alpha(0.24 + 0.76 * f)),
                    ..Default::default()
                },
                c.scale_alpha(0.13),
            );
            if t > 0.07 {
                r.draw_svg(Svg::new(tick(ramp(t, 0.07, 0.22))).color(c), face, face);
            }
        });
    }
}

impl Shell {
    pub(super) fn completion_panel(
        &self,
        w: &Wizard,
        done: &Completion,
        head: El<'static>,
    ) -> El<'static> {
        let accent = green(self.light_theme);
        let muted = tokens::muted(self.light_theme);
        let start = self.motion_enabled().then_some(done.started);
        let reveal_row = |delay, child: El<'static>| {
            motion(
                MotionFx::WizardRow(start.map(|s| s + Duration::from_millis(delay)), None),
                child,
            )
        };
        let change =
            (done.original.abs_diff(done.size) as f64 * 100. / done.original.max(1) as f64).round();
        let saved = if done.size < done.original {
            change as u8
        } else {
            0
        };
        let (number, label) = if done.original == 0 {
            ("—".into(), "нет данных")
        } else if done.size > done.original {
            (format!("+{change:.0}%"), "прирост")
        } else {
            (format!("{change:.0}%"), "экономия")
        };
        let disk = container(reveal_row(
            920,
            column![strong(number).size(29), text(label).size(12).color(muted)]
                .align_x(Center)
                .into(),
        ))
        .center_x(CHART)
        .center_y(HEIGHT);
        let amount = |label: &'static str, n| {
            row![text(label).size(13).color(muted), space(), strong(mb(n))]
                .align_y(Center)
                .height(20)
        };
        let summary = column![
            reveal_row(
                960,
                row![
                    Space::new().width(BADGE),
                    text("Всё готово").color(accent).size(13)
                ]
                .height(BADGE)
                .spacing(7)
                .align_y(Center)
                .into()
            ),
            reveal_row(
                1010,
                strong(if done.replaced {
                    "Библиотека обновлена"
                } else {
                    "Копия создана"
                })
                .size(23)
                .into()
            ),
            reveal_row(
                1060,
                amount(
                    if done.replaced {
                        "Было"
                    } else {
                        "Библиотека"
                    },
                    done.original
                )
                .into()
            ),
            reveal_row(
                1100,
                amount(
                    if done.replaced {
                        "Без нового ZIP"
                    } else {
                        "Копия"
                    },
                    done.size
                )
                .into()
            )
        ]
        .spacing(10)
        .width(Fill);
        let hero = stack![
            row![
                disk,
                container(summary)
                    .padding(iced::Padding {
                        top: TOP,
                        ..iced::Padding::ZERO
                    })
                    .width(Fill)
            ]
            .spacing(GAP),
            Element::new(Animation {
                start,
                accent,
                muted,
                saved
            })
        ];
        let folder = container(
            row![
                icon(Icon::Folder, accent),
                text(done.path.display().to_string())
                    .size(13)
                    .wrapping(iced::widget::text::Wrapping::WordOrGlyph)
            ]
            .spacing(10)
            .align_y(Center),
        )
        .width(Fill)
        .padding([12, 14])
        .style(move |_| badge(muted.scale_alpha(0.12), 10.));
        let safety = container(
            row![
                icon(Icon::Shield, accent),
                text(if done.replaced {
                    "Новая библиотека открыта. Оригинал сохранён в «Архивах»."
                } else {
                    "Файлы и связи проверены. Рабочая библиотека не изменилась."
                })
                .size(12)
                .color(muted)
            ]
            .spacing(7)
            .align_y(Center),
        )
        .center_x(Fill);
        let mut body = column![
            hero,
            reveal_row(1140, folder.into()),
            reveal_row(1180, safety.into())
        ]
        .width(Fill)
        .spacing(14);
        if let Some(limit) = w.limit_bytes().filter(|n| *n > 0 && done.size > *n) {
            body = body.push(self.confirm_warning(
                format!("Копия превышает лимит на {}.", mb(done.size - limit)),
                Tone::Warning,
            ));
        }
        if let Some(err) = &w.error {
            body = body.push(self.confirm_warning(err.clone(), Tone::Danger));
        }
        let foot = row![
            space(),
            self.compact_btn(
                ShowCopy,
                "Открыть в Finder",
                Some(Icon::Folder),
                false,
                true
            ),
            self.compact_btn(Close, "Закрыть", None, true, true)
        ]
        .align_y(Center)
        .spacing(10);
        let content = column![
            container(head).padding([14, 18]),
            rule::horizontal(1),
            container(
                scrollable(container(body).id("compact-result").padding([18, 24]))
                    .height(Length::Shrink)
            )
            .max_height(self.size.height - 208.),
            rule::horizontal(1),
            container(foot).id("compact-footer").padding([13, 18])
        ];
        self.backdrop_with(
            container(content)
                .width((self.size.width - 48.).min(630.))
                .style(|t| {
                    let mut style = storage_panel(t);
                    style.border.radius = 16.into();
                    style
                })
                .into(),
            Message::Dismiss,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ring_stops_scheduling_at_the_last_visible_frame() {
        let start = Instant::now();
        let mut animation = Animation {
            start: Some(start),
            accent: Color::BLACK,
            muted: Color::WHITE,
            saved: 60,
        };
        assert!(animation.moving(start));
        assert!(animation.moving(start + Duration::from_millis(1170)));
        assert!(!animation.moving(start + Duration::from_millis(1500)));
        assert_eq!(animation.ring_percent(1.), 60);
        animation.saved = 0;
        assert!(!animation.moving(start + Duration::from_millis(1110)));
        animation.start = None;
        assert!(!animation.moving(start));
    }

    #[test]
    fn stamp_follows_arc_and_stops_at_caption() {
        let b = Rectangle::with_size(Size::new(582., HEIGHT));
        let hit = stamp(b, 0.25);
        let end = stamp(b, 1.);
        assert_eq!(hit.center(), b.center());
        assert_eq!(hit.width, 72.);
        assert_eq!(end.width, BADGE);
        assert_eq!(end.center(), Point::new(CHART + GAP + 9., TOP + 9.));
        assert!(stamp(b, 0.52).center_x() < end.center_x());
        for i in 0..=100 {
            let face = stamp(b, i as f32 / 100.);
            assert!(face.y >= 0. && face.y + face.height <= HEIGHT);
        }
    }
}

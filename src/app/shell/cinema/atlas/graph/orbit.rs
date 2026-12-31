//! Stable positions for the visible season controls and their connection points.
use super::*;
use std::{f32::consts::TAU, fmt::Write};

fn watched(t: &Title) -> bool {
    matches!(t.status, WATCHED | REWATCHING)
}

fn segment_ink(c: &State, part: &[Uuid], light: bool) -> (Color, f32, bool) {
    let playing = part.iter().any(|i| c.data.titles[i].status == WATCHING);
    let finished = part.iter().filter(|i| watched(&c.data.titles[i])).count();
    let (ink, alpha) = if playing {
        (color(2, light), 1.)
    } else if finished > 0 {
        (
            tokens::accent(light),
            0.45 + 0.55 * finished as f32 / part.len() as f32,
        )
    } else {
        (tokens::muted(light), 0.56)
    };
    (ink, alpha, playing)
}
pub(super) fn inks(c: &State, ids: &[Uuid], light: bool) -> Vec<Color> {
    let count = ids.len().min(36);
    (0..count)
        .map(|i| {
            let (ink, alpha, _) = segment_ink(
                c,
                &ids[i * ids.len() / count..(i + 1) * ids.len() / count],
                light,
            );
            ink.scale_alpha(alpha)
        })
        .collect()
}

/// Shrink the existing rim pieces into the season buttons without generating
/// a new SVG or decoding artwork at every intermediate radius.
pub(super) struct Opening {
    pub flight: Flight,
    pub orbit: Orbit,
    pub colors: Vec<Color>,
}
impl Opening {
    pub fn draw(&self, r: &mut iced::Renderer, b: Rectangle, t: f32) {
        if t >= 0.68 {
            return;
        }
        let (shift, scale) = self.flight.frame(t);
        let center = self.orbit.center + shift + iced::Vector::new(b.x, b.y);
        let count = self.colors.len();
        let step = TAU / count as f32;
        let span = step - (step * 0.36).min(0.19);
        let k = smooth(t / 0.56);
        let alpha = 1. - smooth((t - 0.4) / 0.28);
        let radius = (self.orbit.size + 8.) * scale / 2. + 3.;
        for (i, color) in self.colors.iter().enumerate() {
            let target = self.orbit.point(i, count) - self.orbit.center;
            let angle = target.y.atan2(target.x);
            let start = (i as f32 + 0.5) * step - TAU / 4.;
            let delta = (angle - start + TAU / 2.).rem_euclid(TAU) - TAU / 2.;
            let arc = span * (1. - k);
            let reach = radius + (self.orbit.radius - radius) * smooth((t - 0.26) / 0.66);
            let samples = (arc * reach / 1.3).ceil().max(1.) as usize;
            for j in 0..=samples {
                let a = start + delta * k + arc * (j as f32 / samples as f32 - 0.5);
                let p = center + iced::Vector::new(a.cos() * reach, a.sin() * reach);
                let w = (radius * 0.09).clamp(2., 4.);
                r.fill_quad(
                    renderer::Quad {
                        bounds: Rectangle {
                            x: p.x - w / 2.,
                            y: p.y - w / 2.,
                            width: w,
                            height: w,
                        },
                        border: iced::border::rounded(w),
                        ..Default::default()
                    },
                    color.scale_alpha(alpha),
                );
            }
        }
    }
}

pub(super) fn segments(c: &State, ids: &[Uuid], light: bool) -> (Svg, usize) {
    let done = ids.iter().filter(|i| watched(&c.data.titles[i])).count();
    let mut svg = String::from(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="120" height="120" fill="none" stroke-linecap="round">"#,
    );
    // Beyond this density keep a proportional ring rather than painting
    // subpixel arcs on top of one another.
    let count = ids.len().min(36);
    let stride = TAU / count as f32;
    let gap = (stride * 0.36).min(0.19);
    for j in 0..count {
        let part = &ids[j * ids.len() / count..(j + 1) * ids.len() / count];
        let (ink, alpha, playing) = segment_ink(c, part, light);
        let [r, g, b, _] = ink.into_rgba8();
        let width = (if playing { 8.0_f32 } else { 5. }).min(54. * gap * 0.7);
        let point = |angle: f32| (60. + 54. * angle.sin(), 60. - 54. * angle.cos());
        let (x, y) = point(j as f32 * stride + gap / 2.);
        let (u, v) = point((j + 1) as f32 * stride - gap / 2.);
        let _ = write!(
            svg,
            "<path d='M{x:.2} {y:.2} A54 54 0 0 1 {u:.2} {v:.2}' stroke='#{r:02x}{g:02x}{b:02x}' stroke-width='{width}' opacity='{alpha}'/>"
        );
    }
    svg.push_str("</svg>");
    (Svg::new(Handle::from_memory(svg.into_bytes())), done)
}

pub(in crate::app::shell::cinema::atlas) fn counter(
    done: usize,
    total: usize,
    dim: bool,
) -> Element<'static, Message> {
    let label = if total < 100 {
        format!("{done} из {total}")
    } else {
        format!("{done}/{total}")
    };
    let badge = container(text(label).size(10).line_height(iced::Pixels(12.)))
        .padding([2, 6])
        .style(move |theme: &iced::Theme| {
            let ink = if dim {
                tokens::muted(tokens::light(theme))
            } else {
                tokens::accent(tokens::light(theme))
            };
            container::Style {
                background: Some(tokens::surface(theme).into()),
                text_color: Some(ink),
                border: iced::Border::default()
                    .rounded(10.)
                    .width(1.)
                    .color(ink.scale_alpha(0.65)),
                ..Default::default()
            }
        });
    container(badge).center_x(LABEL_WIDTH).into()
}

#[derive(Clone, Copy)]
pub(super) struct Orbit {
    pub center: Point,
    pub size: f32,
    radius: f32,
}
const KEY: f32 = 30.;
impl Orbit {
    pub fn new(h: f32, x: f32, zoom: i8) -> Self {
        let radius = (h * 0.245).min(109. * scale(zoom)).clamp(75., 132.).round();
        let size = (radius * 0.45).floor() * 2.;
        Self {
            center: Point::new(x, (h * 0.516).round()),
            size,
            radius,
        }
    }
    pub(super) fn point(&self, i: usize, count: usize) -> Point {
        let arc = if count == 2 { 154. } else { 236. };
        let angle = (270.0_f32 + arc * (i as f32 / (count - 1) as f32 - 0.5)).to_radians();
        self.center
            + iced::Vector::new(
                (self.radius * angle.cos()).round(),
                (self.radius * angle.sin()).round(),
            )
    }
    pub(super) fn rim(&self, i: usize, count: usize) -> Point {
        let angle = (i as f32 / (count - 1) as f32 - 0.5) * 236_f32.to_radians();
        let r = self.size / 2. + 7.;
        self.center + iced::Vector::new((r * angle.sin()).round(), (-r * angle.cos()).round())
    }
    pub fn line(&self, ink: Color) -> (Svg, Rectangle) {
        let r = self.radius + 2.;
        let w = 2. * r;
        let svg = format!(
            "<svg xmlns='http://www.w3.org/2000/svg' width='{w}' height='{w}' stroke='white' fill='none'><circle cx='{r}' cy='{r}' r='{}' stroke-width='1.35' stroke-dasharray='3 4'/></svg>",
            self.radius
        );
        (
            Svg::new(Handle::from_memory(svg.into_bytes()))
                .color(ink)
                .opacity(0.62),
            Rectangle {
                x: self.center.x - r,
                y: self.center.y - r,
                width: w,
                height: w,
            },
        )
    }
    pub fn moons(
        &self,
        c: &State,
        ids: &[Uuid],
        pick: Uuid,
        flight: Option<Flight>,
        returning: Option<f32>,
    ) -> Vec<Element<'static, Message>> {
        let labels = super::super::season_chips(c, ids, pick, 5);
        let count = labels.len();
        if count < 2 {
            return vec![];
        }
        labels
            .into_iter()
            .enumerate()
            .map(|(i, (id, label))| {
                let point = self.point(i, count);
                let active = id == pick;
                let title = &c.data.titles[&id];
                let done = watched(title);
                let playing = title.status == WATCHING;
                let label_text = label.chip();
                let font_size = match label_text.chars().count() {
                    1 | 2 => 14,
                    3 => 12,
                    _ => 9,
                };
                let number = if label_text.chars().count() > 4 {
                    "…".to_string()
                } else {
                    label_text
                };
                let key = iced::widget::button(container(text(number).size(font_size)).center(KEY))
                    .padding(0)
                    .style(move |theme: &iced::Theme, status| {
                        let light = tokens::light(theme);
                        let accent = tokens::accent(light);
                        let hovered =
                            matches!(status, button::Status::Hovered | button::Status::Pressed);
                        let ink = if playing { color(2, light) } else { accent };
                        let surface = tokens::surface(theme);
                        let mut st = button::text(theme, status);
                        st.background = Some(
                            if active {
                                accent
                            } else if done || hovered {
                                if light {
                                    Color::from_rgb8(216, 246, 236)
                                } else {
                                    Color::from_rgb8(16, 62, 54)
                                }
                            } else {
                                surface
                            }
                            .into(),
                        );
                        st.text_color = if active {
                            surface
                        } else if done || playing || hovered {
                            ink
                        } else {
                            theme.palette().text
                        };
                        st.border = iced::Border::default()
                            .rounded(KEY)
                            .width(if active || hovered { 2. } else { 1. })
                            .color(if active {
                                surface
                            } else if done || hovered || playing {
                                ink
                            } else {
                                tokens::muted(light)
                            });
                        if active || hovered {
                            st.shadow = iced::Shadow {
                                color: accent.scale_alpha(0.6),
                                blur_radius: 8.,
                                ..Default::default()
                            };
                        }
                        st
                    })
                    .on_press_maybe((!c.atlas.all_links).then_some(send(Command::Select(id))));
                let mut moon = stack![container(key).center(KEY + 6.)];
                if done {
                    let tick = Icon::Check.view().width(9).height(9).style(|theme, _| {
                        iced::widget::svg::Style {
                            color: Some(tokens::surface(theme)),
                        }
                    });
                    let badge = container(tick).center(12).style(|theme| container::Style {
                        background: Some(tokens::accent(tokens::light(theme)).into()),
                        border: iced::Border::default()
                            .rounded(6.)
                            .width(1.)
                            .color(tokens::surface(theme)),
                        ..Default::default()
                    });
                    moon = moon.push(pin(badge).x(KEY - 6.).y(KEY - 6.));
                }
                let mut hint = format!("{} · {}", label.long(), STATUSES[title.status]);
                if let Some(p) = progress::Progress::new(c, title) {
                    hint.push_str(&format!(" · {}", p.summary()));
                }
                let half = KEY / 2. + 3.;
                let moon = motion(
                    MotionFx::AtlasMoon(self.center - point, !c.atlas.all_links),
                    if c.atlas.all_links {
                        moon.into()
                    } else {
                        link_hint(moon, hint)
                    },
                );
                let delta = self.center - point;
                let part = returning.map_or(Part::Moon(delta), |k| Part::Retract(delta, k));
                pin(expand(flight, part, moon))
                    .x(point.x - half)
                    .y(point.y - half)
                    .into()
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn satellites_fit_and_do_not_overlap_the_sphere_or_each_other() {
        for h in [304., 317., 380., 460., 527., 820.] {
            for zoom in -1..=3 {
                let o = Orbit::new(h, 450., zoom);
                for count in 2..=5 {
                    for i in 0..count {
                        let p = o.point(i, count);
                        assert!(p.y > KEY / 2. && p.y + KEY / 2. < h);
                        assert!(p.distance(o.center) >= KEY / 2. + o.size / 2. + 4.);
                        if i > 0 {
                            assert!(p.distance(o.point(i - 1, count)) > KEY + 6.);
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn ring_counts_watched_and_rewatching_but_not_watching() {
        let mut c = State::demo();
        let ids = [105, 100, 106].map(Uuid::from_u128);
        for (id, status) in ids.into_iter().zip([WATCHED, WATCHING, REWATCHING]) {
            c.data.titles.get_mut(&id).unwrap().status = status;
        }
        for light in [true, false] {
            let (ring, count) = segments(&c, &ids, light);
            assert_eq!(count, 2);
            assert_eq!(ring.handle.id(), segments(&c, &ids, light).0.handle.id());
        }
    }
}

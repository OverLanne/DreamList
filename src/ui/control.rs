//! Shared button builder. Keep iced's input handling, layout and accessibility.
use super::effects::{Effect, motion};
use iced::widget::button::{Status, Style};
use iced::{Background, Color, Element, Length, Padding, Theme, widget::Button};
use std::{cell::Cell, rc::Rc};
pub mod button {
    pub use iced::widget::button::*;
}
pub fn button<'a, M: 'a>(content: impl Into<Element<'a, M>>) -> Press<'a, M> {
    Press(Button::new(content), false, Default::default())
}
pub struct Press<'a, M>(Button<'a, M>, bool, Rc<Cell<Option<f32>>>);
impl<'a, M: 'a> Press<'a, M> {
    pub fn clip(self, v: bool) -> Self {
        Self(self.0.clip(v), self.1, self.2)
    }
    pub fn padding(self, p: impl Into<Padding>) -> Self {
        Self(self.0.padding(p), self.1, self.2)
    }
    pub fn width(self, w: impl Into<Length>) -> Self {
        Self(self.0.width(w), self.1, self.2)
    }
    pub fn height(self, h: impl Into<Length>) -> Self {
        Self(self.0.height(h), self.1, self.2)
    }
    pub fn style(self, f: impl Fn(&Theme, Status) -> Style + 'a) -> Self {
        let hover = self.2.clone();
        Self(
            self.0.style(move |theme, status| {
                let mut style = f(theme, status);
                if let Some(t) = hover.get()
                    && matches!(status, Status::Active | Status::Hovered)
                {
                    let a = f(theme, Status::Active).background;
                    let b = f(theme, Status::Hovered).background;
                    style.background = match (a, b) {
                        (Some(Background::Color(a)), Some(Background::Color(b))) => {
                            Some(Background::Color(Color {
                                r: a.r + (b.r - a.r) * t,
                                g: a.g + (b.g - a.g) * t,
                                b: a.b + (b.b - a.b) * t,
                                a: a.a + (b.a - a.a) * t,
                            }))
                        }
                        (None, Some(Background::Color(b))) => Some(b.scale_alpha(t).into()),
                        (Some(Background::Color(a)), None) => Some(a.scale_alpha(1. - t).into()),
                        _ => style.background,
                    };
                }
                style
            }),
            self.1,
            self.2,
        )
    }
    pub fn on_press(self, m: M) -> Self {
        Self(self.0.on_press(m), true, self.2)
    }
    pub fn on_press_maybe(self, m: Option<M>) -> Self {
        let enabled = m.is_some();
        Self(self.0.on_press_maybe(m), enabled, self.2)
    }
}
impl<'a, M: Clone + 'a> From<Press<'a, M>> for Element<'a, M> {
    fn from(b: Press<'a, M>) -> Self {
        motion(Effect::Press(b.1, b.2), b.0)
    }
}

//! The native text view occupies the exact rectangle laid out by iced.
use iced::{
    Rectangle,
    advanced::widget::{Id, Operation, operation::Outcome},
};
pub struct EditorBounds {
    target: Id,
    bounds: Option<Rectangle>,
}
impl Default for EditorBounds {
    fn default() -> Self {
        Self::named("description")
    }
}
impl EditorBounds {
    pub fn named(name: &'static str) -> Self {
        Self {
            target: Id::new(name),
            bounds: None,
        }
    }
}
impl Operation<Option<Rectangle>> for EditorBounds {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation<Option<Rectangle>>)) {
        operate(self);
    }
    fn container(&mut self, id: Option<&Id>, bounds: Rectangle) {
        if id == Some(&self.target) {
            self.bounds = Some(bounds);
        }
    }
    fn finish(&self) -> Outcome<Option<Rectangle>> {
        Outcome::Some(self.bounds)
    }
}

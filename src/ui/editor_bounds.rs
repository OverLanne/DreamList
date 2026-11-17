//! The native text view occupies the exact rectangle laid out by iced.
use iced::{
    Rectangle,
    advanced::widget::{Id, Operation, operation::Outcome},
};
#[derive(Default)]
pub struct EditorBounds(Option<Rectangle>);
impl Operation<Option<Rectangle>> for EditorBounds {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation<Option<Rectangle>>)) {
        operate(self);
    }
    fn container(&mut self, id: Option<&Id>, bounds: Rectangle) {
        if id == Some(&Id::new("description")) {
            self.0 = Some(bounds);
        }
    }
    fn finish(&self) -> Outcome<Option<Rectangle>> {
        Outcome::Some(self.0)
    }
}

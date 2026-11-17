//! Measure actual laid-out card positions, including wrapped headers and tabs.
use crate::domain::ids::CardId;
use iced::{
    Rectangle,
    advanced::widget::{
        Id, Operation,
        operation::{Outcome, Scrollable},
    },
};
#[derive(Debug, Clone, Default)]
pub struct Positions {
    pub cards: Vec<(CardId, f32)>,
    origin: f32,
}
impl Operation<Self> for Positions {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation<Self>)) {
        operate(self);
    }
    fn scrollable(
        &mut self,
        id: Option<&Id>,
        _: Rectangle,
        content: Rectangle,
        _: iced::Vector,
        _: &mut dyn Scrollable,
    ) {
        if id == Some(&Id::new("list")) {
            self.origin = content.y;
        }
    }
    fn container(&mut self, id: Option<&Id>, bounds: Rectangle) {
        if let Some(id) = id {
            // IDs are opaque: compare against the supplied known card IDs.
            for (card, y) in &mut self.cards {
                if *id == Id::from(format!("tile-{card}")) {
                    *y = bounds.y - self.origin;
                    break;
                }
            }
        }
    }
    fn finish(&self) -> Outcome<Self> {
        Outcome::Some(self.clone())
    }
}
impl Positions {
    pub fn new(ids: impl IntoIterator<Item = CardId>) -> Self {
        Self {
            cards: ids.into_iter().map(|id| (id, f32::NAN)).collect(),
            origin: 0.,
        }
    }
}

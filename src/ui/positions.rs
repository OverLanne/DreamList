//! Measure actual laid-out card positions, including wrapped headers and tabs.
use crate::domain::ids::{CardId, TagId};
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
    cells: std::collections::HashMap<Id, usize>,
    pub viewport: Option<f32>,
    pub grid_top: Option<f32>,
}
impl Operation<Self> for Positions {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation<Self>)) {
        operate(self);
    }
    fn scrollable(
        &mut self,
        id: Option<&Id>,
        bounds: Rectangle,
        content: Rectangle,
        _: iced::Vector,
        _: &mut dyn Scrollable,
    ) {
        if id == Some(&Id::new("list")) {
            self.origin = content.y;
            self.viewport = Some(bounds.height);
        }
    }
    fn container(&mut self, id: Option<&Id>, bounds: Rectangle) {
        if let Some(id) = id {
            if *id == Id::new("catalog-content") {
                self.viewport = self.viewport.map(|h| h - (bounds.y - self.origin));
                self.origin = bounds.y;
            }
            if *id == Id::new("catalog-grid") {
                self.grid_top = Some(bounds.y - self.origin);
            }
            if let Some(index) = self.cells.get(id) {
                let y = &mut self.cards[*index].1;
                let top = bounds.y - self.origin;
                if !y.is_finite() || top < *y {
                    *y = top;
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
        Self::with_cells(ids.into_iter().map(|id| (id, None)))
    }
    pub fn with_cells(cells: impl IntoIterator<Item = (CardId, Option<TagId>)>) -> Self {
        let mut ids = std::collections::HashMap::new();
        let mut cards = vec![];
        let mut mapping = std::collections::HashMap::new();
        for (card, group) in cells {
            let index = *ids.entry(card).or_insert_with(|| {
                let index = cards.len();
                cards.push((card, f32::NAN));
                index
            });
            mapping.insert(Id::from(cell_id(card, group)), index);
        }
        Self {
            cards,
            cells: mapping,
            grid_top: None,
            viewport: None,
            origin: 0.,
        }
    }
}
pub fn cell_id(card: CardId, group: Option<TagId>) -> String {
    match group {
        Some(group) => format!("tile-{card}-{group}"),
        None => format!("tile-{card}"),
    }
}

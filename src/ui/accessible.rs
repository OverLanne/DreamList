//! Collect accessibility proxy bounds from the same layout used for drawing.
use crate::platform::accessible::Node;
use iced::{
    Rectangle, Vector,
    advanced::widget::{
        Id, Operation,
        operation::{Outcome, Scrollable},
    },
};
use std::collections::HashMap;

#[derive(Debug, Clone)]
pub struct Control {
    pub label: String,
    pub enabled: bool,
    pub id: String,
}

pub struct Bounds {
    controls: HashMap<Id, Control>,
    nodes: Vec<Node>,
    clip: Rectangle,
    offset: Vector,
    pending_scroll: Option<(Rectangle, Vector)>,
}

impl Bounds {
    pub fn new(controls: HashMap<Id, Control>, clip: Rectangle) -> Self {
        Self {
            controls,
            nodes: Vec::new(),
            clip,
            offset: Vector::ZERO,
            pending_scroll: None,
        }
    }
}

impl Operation<Vec<Node>> for Bounds {
    fn traverse(&mut self, children: &mut dyn FnMut(&mut dyn Operation<Vec<Node>>)) {
        if let Some((viewport, translation)) = self.pending_scroll.take() {
            let old_clip = self.clip;
            let old_offset = self.offset;
            if let Some(clip) = self.clip.intersection(&(viewport - self.offset)) {
                self.clip = clip;
                self.offset += translation;
                children(self);
                self.clip = old_clip;
                self.offset = old_offset;
            }
        } else {
            children(self);
        }
    }

    fn scrollable(
        &mut self,
        _: Option<&Id>,
        viewport: Rectangle,
        _: Rectangle,
        translation: Vector,
        _: &mut dyn Scrollable,
    ) {
        self.pending_scroll = Some((viewport, translation));
    }

    fn container(&mut self, id: Option<&Id>, bounds: Rectangle) {
        if let Some(control) = id.and_then(|id| self.controls.get(id))
            && let Some(bounds) = self.clip.intersection(&(bounds - self.offset))
        {
            self.nodes.push(Node {
                id: control.id.clone(),
                label: control.label.clone(),
                bounds,
                enabled: control.enabled,
            });
        }
    }

    fn finish(&self) -> Outcome<Vec<Node>> {
        Outcome::Some(self.nodes.clone())
    }
}

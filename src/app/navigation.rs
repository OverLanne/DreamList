//! Navigation is independent of rendering and cannot bypass unsaved edits.
use crate::domain::{
    ids::{CardId, TabId},
    query::{Direction, Filter, SortBy},
};
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Page {
    #[default]
    Home,
    List,
    Cinema,
}
#[derive(Debug, Clone)]
pub struct ListContext {
    pub search: String,
    pub filter: Filter,
    pub sort: SortBy,
    pub direction: Direction,
    pub scroll_anchor: Option<CardId>,
    pub scroll_y: f32,
    pub anchor_offset: f32,
    pub focus: Option<CardId>,
    pub tab: Option<TabId>,
}
impl Default for ListContext {
    fn default() -> Self {
        Self {
            search: String::new(),
            filter: Filter::default(),
            sort: SortBy::DreamDate,
            direction: Direction::Descending,
            scroll_anchor: None,
            scroll_y: 0.,
            anchor_offset: 0.,
            focus: None,
            tab: None,
        }
    }
}
impl ListContext {
    pub fn remember_positions(&mut self, positions: &[(CardId, f32)], y: f32) {
        self.scroll_y = y;
        let anchor = positions
            .iter()
            .filter(|(_, top)| top.is_finite() && *top <= y)
            .max_by(|a, b| a.1.total_cmp(&b.1))
            .or_else(|| positions.iter().find(|(_, top)| top.is_finite()));
        if let Some((id, top)) = anchor {
            self.scroll_anchor = Some(*id);
            self.anchor_offset = y - top;
        }
    }
    pub fn restore_positions(&self, positions: &[(CardId, f32)]) -> f32 {
        self.scroll_anchor
            .and_then(|id| {
                positions
                    .iter()
                    .find(|(card, y)| *card == id && y.is_finite())
            })
            .map(|(_, top)| (top + self.anchor_offset).max(0.))
            .unwrap_or(self.scroll_y)
    }
    pub fn reset_scroll(&mut self) {
        self.scroll_y = 0.;
        self.scroll_anchor = None;
        self.anchor_offset = 0.;
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Overlay {
    Card(CardId),
    NewCard,
    Settings,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Dialog {
    Media,
    LinkPicker,
    Calendar,
    Catalog,
    Trash,
    Storage,
    QualityForecast,
    QualityReview,
    ConfirmLeave,
    Error,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Intent {
    Page(Page),
    Open(Overlay),
    Close,
    SwitchLibrary,
    Quit,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Effect {
    None,
    Save,
    SwitchLibrary,
    Quit,
}
#[derive(Debug, Clone, Copy)]
pub enum LeaveChoice {
    Save,
    Discard,
    Cancel,
}
#[derive(Debug, Default)]
pub struct Navigation {
    pub page: Page,
    pub list: ListContext,
    pub overlay: Option<Overlay>,
    pub dialog: Option<Dialog>,
    pub dirty: bool,
    pub saving: bool,
    pending: Option<Intent>,
}
impl Navigation {
    pub fn request(&mut self, intent: Intent) -> Effect {
        if self.saving {
            return Effect::None;
        }
        if self.dirty {
            self.pending = Some(intent);
            self.dialog = Some(Dialog::ConfirmLeave);
            Effect::None
        } else {
            self.apply(intent)
        }
    }
    fn apply(&mut self, intent: Intent) -> Effect {
        self.dialog = None;
        match intent {
            Intent::Page(page) => {
                self.page = page;
                self.overlay = None;
                Effect::None
            }
            Intent::Open(overlay) => {
                self.overlay = Some(overlay);
                Effect::None
            }
            Intent::Close => {
                self.overlay = None;
                Effect::None
            }
            Intent::SwitchLibrary => Effect::SwitchLibrary,
            Intent::Quit => Effect::Quit,
        }
    }
    pub fn escape(&mut self) -> Effect {
        if self.saving {
            return Effect::None;
        }
        if let Some(dialog) = self.dialog.take() {
            if dialog == Dialog::ConfirmLeave {
                self.pending = None;
            } else if dialog == Dialog::Error && self.pending.is_some() {
                self.dialog = Some(Dialog::ConfirmLeave);
            }
            Effect::None
        } else if self.overlay.is_some() {
            self.request(Intent::Close)
        } else {
            Effect::None
        }
    }
    pub fn resolve(&mut self, choice: LeaveChoice) -> Effect {
        if self.saving || self.dialog != Some(Dialog::ConfirmLeave) {
            return Effect::None;
        }
        match choice {
            LeaveChoice::Cancel => {
                self.pending = None;
                self.dialog = None;
                Effect::None
            }
            LeaveChoice::Save => {
                self.saving = true;
                Effect::Save
            }
            LeaveChoice::Discard => {
                self.dirty = false;
                self.pending
                    .take()
                    .map(|intent| self.apply(intent))
                    .unwrap_or(Effect::None)
            }
        }
    }
    pub fn saved(&mut self, success: bool) -> Effect {
        self.saving = false;
        if success {
            self.dirty = false;
            self.dialog = None;
            self.pending
                .take()
                .map(|intent| self.apply(intent))
                .unwrap_or(Effect::None)
        } else {
            self.dialog = Some(Dialog::Error);
            Effect::None
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RequestKind {
    Library,
    Cards,
    Card,
    Save,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RequestToken {
    generation: u64,
    sequence: u64,
    kind: RequestKind,
}
#[derive(Debug, Default)]
pub struct Requests {
    generation: u64,
    sequence: u64,
    current: std::collections::HashMap<RequestKind, u64>,
}
impl Requests {
    pub fn begin(&mut self, kind: RequestKind) -> RequestToken {
        self.sequence = self
            .sequence
            .checked_add(1)
            .expect("request sequence exhausted");
        self.current.insert(kind, self.sequence);
        RequestToken {
            generation: self.generation,
            sequence: self.sequence,
            kind,
        }
    }
    pub fn accepts(&self, token: RequestToken) -> bool {
        token.generation == self.generation
            && self.current.get(&token.kind) == Some(&token.sequence)
    }
    pub fn switch_library(&mut self) {
        self.generation = self
            .generation
            .checked_add(1)
            .expect("library generation exhausted");
        self.current.clear();
    }
}

//! One event stream for the app's native text view; no frame polling.
use iced::futures::channel::mpsc::{UnboundedReceiver, UnboundedSender, unbounded};
use std::sync::{Mutex, OnceLock};
#[derive(Debug, Clone, Copy)]
pub enum Kind {
    Changed,
    Selection,
    Escape,
    Tab(bool),
    Focused,
    Blurred,
}
#[derive(Debug, Clone, Copy)]
pub struct Event {
    pub generation: u64,
    pub kind: Kind,
}
static SENDER: OnceLock<Mutex<Option<UnboundedSender<Event>>>> = OnceLock::new();
pub fn stream() -> UnboundedReceiver<Event> {
    let (sender, receiver) = unbounded();
    *SENDER
        .get_or_init(Default::default)
        .lock()
        .expect("event sender") = Some(sender);
    receiver
}
pub fn emit(generation: u64, kind: Kind) {
    if generation == 0 {
        return;
    }
    if let Ok(sender) = SENDER.get_or_init(Default::default).lock()
        && let Some(sender) = &*sender
    {
        let _ = sender.unbounded_send(Event { generation, kind });
    }
}

//! Native ownership never crosses iced's window thread. Generation rejects stale commands.
use super::rich_text::{Command, RichTextView};
use crate::domain::rich_text::Document;
use objc2::{MainThreadMarker, msg_send, runtime::AnyObject};
use objc2_foundation::{NSPoint, NSRect, NSSize};
use std::cell::RefCell;
thread_local! { static HOST: RefCell<Option<(u64, RichTextView)>> = const { RefCell::new(None) }; }
pub fn sync(
    parent: &AnyObject,
    generation: u64,
    document: &Document,
    rect: iced::Rectangle,
    editable: bool,
    focus_and_theme: (bool, bool),
    animate_mount: bool,
) -> Result<(), String> {
    let (focus, light) = focus_and_theme;
    let main = MainThreadMarker::new().expect("window thread");
    // SAFETY: parent is the live winit NSView, borrowed by window::run.
    let frame = unsafe {
        let flipped: bool = msg_send![parent, isFlipped];
        let bounds: NSRect = msg_send![parent, bounds];
        let y = if flipped {
            f64::from(rect.y)
        } else {
            bounds.size.height - f64::from(rect.y + rect.height)
        };
        NSRect::new(
            NSPoint::new(f64::from(rect.x), y),
            NSSize::new(f64::from(rect.width), f64::from(rect.height)),
        )
    };
    HOST.with(|host| {
        let mut host = host.borrow_mut();
        if host
            .as_ref()
            .is_none_or(|(id, view)| *id != generation || view.editable() != editable)
        {
            host.take();
            let view = RichTextView::new(main, frame, document, editable)?;
            view.set_light_theme(light);
            view.set_generation(generation);
            view.attach(parent);
            if animate_mount {
                view.transition(None);
            }
            *host = Some((generation, view));
        }
        let (_, view) = host.as_ref().expect("mounted");
        view.set_frame(frame);
        view.set_hidden(false);
        if focus {
            view.focus();
        }
        Ok(())
    })
}
pub fn capture(generation: u64) -> Result<Document, String> {
    HOST.with(|host| match &*host.borrow() {
        Some((id, view)) if *id == generation => view.document(),
        _ => Err("Редактор ещё не готов или уже закрыт".into()),
    })
}
pub fn command(generation: u64, command: Command) -> Result<(), String> {
    HOST.with(|host| match &mut *host.borrow_mut() {
        Some((id, view)) if *id == generation => view.command(command),
        _ => Err("Редактор уже закрыт".into()),
    })
}
pub fn focus(generation: u64, focused: bool) {
    HOST.with(|host| {
        if let Some((id, view)) = &*host.borrow()
            && *id == generation
        {
            if focused {
                view.focus();
            } else {
                view.blur();
            }
        }
    });
}
pub fn set_opacity(generation: u64, opacity: f32) {
    HOST.with(|host| {
        if let Some((id, view)) = &*host.borrow()
            && *id == generation
        {
            view.set_opacity(opacity);
        }
    });
}
pub fn dismiss(generation: u64, ms: u64) {
    HOST.with(|host| {
        if let Some((id, view)) = &*host.borrow()
            && *id == generation
        {
            view.transition(Some(ms));
        }
    });
}
pub fn hide() {
    HOST.with(|host| {
        if let Some((_, view)) = &*host.borrow() {
            view.set_hidden(true);
        }
    });
}
pub fn close() {
    HOST.with(|host| {
        host.borrow_mut().take();
    });
}

pub fn formatting_state(generation: u64) -> Option<[Option<bool>; 8]> {
    HOST.with(|host| match &*host.borrow() {
        Some((id, view)) if *id == generation => Some(view.formatting_state()),
        _ => None,
    })
}

//! Disposable visual fixture for the exact editor component, without a user library.
use dreamlist::{
    domain::rich_text::{Block, Document},
    platform::rich_text::RichTextView,
};
use objc2::{MainThreadMarker, class, msg_send, runtime::AnyObject, sel};
use objc2_foundation::{NSPoint, NSRect, NSSize, NSString};
#[link(name = "AppKit", kind = "framework")]
unsafe extern "C" {}
fn main() {
    let main = MainThreadMarker::new().unwrap();
    unsafe {
        let app: *mut AnyObject = msg_send![class!(NSApplication), sharedApplication];
        let _: bool = msg_send![app, setActivationPolicy: 0isize];
        let menu: *mut AnyObject = msg_send![class!(NSMenu), new];
        let root: *mut AnyObject = msg_send![class!(NSMenuItem), new];
        let submenu: *mut AnyObject = msg_send![class!(NSMenu), new];
        let quit: *mut AnyObject = msg_send![class!(NSMenuItem), alloc];
        let quit: *mut AnyObject = msg_send![quit, initWithTitle: &*NSString::from_str("Закрыть проверку"), action: sel!(terminate:), keyEquivalent: &*NSString::from_str("q")];
        let _: () = msg_send![quit, setTarget: app];
        let _: () = msg_send![submenu, addItem: quit];
        let _: () = msg_send![root, setSubmenu: submenu];
        let _: () = msg_send![menu, addItem: root];
        let _: () = msg_send![app, setMainMenu: menu];
        let window: *mut AnyObject = msg_send![class!(NSWindow), alloc];
        let window: *mut AnyObject = msg_send![window, initWithContentRect: NSRect::new(NSPoint::new(100., 100.), NSSize::new(900., 640.)), styleMask: 15usize, backing: 2usize, defer: false];
        let _: () = msg_send![window, setTitle: &*NSString::from_str("DreamList — проверка списков и вставки")];
        let _: () = msg_send![window, setReleasedWhenClosed: false];
        let span = |text: &str| dreamlist::editor::blocks::Span {
            text: text.into(),
            marks: Default::default(),
        };
        let doc = Document {
            version: 1,
            blocks: vec![
                Block::Heading {
                    level: 1,
                    spans: vec![span("Проверка редактора 🌙")],
                },
                Block::Paragraph {
                    spans: vec![span(
                        "Маркеры должны быть видны слева; нумерация — 1, 2, 3.",
                    )],
                },
                Block::List {
                    ordered: false,
                    items: vec![vec![span("Первый сон")], vec![span("Второй сон")]],
                },
                Block::List {
                    ordered: true,
                    items: vec![
                        vec![span("Начало")],
                        vec![span("Продолжение")],
                        vec![span("Конец")],
                    ],
                },
            ],
        };
        let parent: *mut AnyObject = msg_send![window, contentView];
        let view = RichTextView::new(
            main,
            NSRect::new(NSPoint::new(16., 16.), NSSize::new(868., 608.)),
            &doc,
            true,
        )
        .unwrap();
        view.attach(&*parent);
        let _: () = msg_send![app, finishLaunching];
        let _: () = msg_send![window, center];
        let _: () = msg_send![window, makeKeyAndOrderFront: std::ptr::null::<AnyObject>()];
        let _: () = msg_send![app, activateIgnoringOtherApps: true];
        view.focus();
        let _: () = msg_send![app, run];
    }
}

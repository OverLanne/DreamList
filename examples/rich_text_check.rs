//! Run on macOS's main thread to check the reusable TextKit document adapter.
#[cfg(target_os = "macos")]
#[link(name = "AppKit", kind = "framework")]
unsafe extern "C" {}
#[cfg(target_os = "macos")]
fn main() {
    use dreamlist::{
        domain::rich_text::{Block, Document},
        editor::{Marks, blocks::Span},
        platform::rich_text::{Command, RichTextView},
    };
    use objc2::{MainThreadMarker, class, msg_send, runtime::AnyObject};
    use objc2_foundation::{NSPoint, NSRect, NSSize};
    let main = MainThreadMarker::new().unwrap();
    // SAFETY: pool and all text views live only on this main thread.
    unsafe {
        let pool: *mut AnyObject = msg_send![class!(NSAutoreleasePool), new];
        let span = |text: &str, bold, italic| Span {
            text: text.into(),
            marks: Marks { bold, italic },
        };
        let doc = Document {
            version: 1,
            blocks: vec![
                Block::Heading {
                    level: 1,
                    spans: vec![span("Сон 🌙", true, false)],
                },
                Block::Paragraph {
                    spans: vec![
                        span("Смешанный ", false, false),
                        span("курсив", false, true),
                    ],
                },
                Block::Paragraph { spans: vec![] },
                Block::List {
                    ordered: false,
                    items: vec![
                        vec![span("Первый", false, false)],
                        vec![span("Второй", true, true)],
                    ],
                },
                Block::Heading {
                    level: 2,
                    spans: vec![span("Конец", false, false)],
                },
                Block::Paragraph { spans: vec![] },
            ],
        };
        for editable in [true, false] {
            for _ in 0..20 {
                let mut view = RichTextView::new(
                    main,
                    NSRect::new(NSPoint::new(0., 0.), NSSize::new(600., 400.)),
                    &doc,
                    editable,
                )
                .unwrap();
                assert_eq!(view.editable(), editable);
                assert_eq!(view.document().unwrap(), doc);
                assert!(!view.take_changed());
                if editable {
                    view.command(Command::Heading(2)).unwrap();
                    assert!(view.take_changed());
                    assert!(!view.take_changed());
                } else {
                    assert!(view.command(Command::Bold).is_err());
                    assert_eq!(view.document().unwrap(), doc);
                }
                let empty = Document::default();
                view.load(&empty).unwrap();
                assert_eq!(view.document().unwrap(), empty);
                view.load(&doc).unwrap();
                assert_eq!(view.document().unwrap(), doc);
                view.set_frame(NSRect::new(NSPoint::new(0., 0.), NSSize::new(400., 300.)));
                view.set_hidden(true);
                view.set_hidden(false);
            }
        }
        let _: () = msg_send![pool, drain];
    }
    println!(
        "TextKit adapter: mixed styles, headings, list metadata, empty blocks, read-only configuration and 40 lifecycles passed"
    );
}
#[cfg(not(target_os = "macos"))]
fn main() {
    eprintln!("Requires macOS");
}

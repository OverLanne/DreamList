//! Native adapter timing on a hidden window, not a GUI frame/input-latency measurement.
use dreamlist::{domain::rich_text::Document, platform::rich_text::RichTextView};
use objc2::{MainThreadMarker, class, msg_send, runtime::AnyObject};
use objc2_foundation::{NSPoint, NSRect, NSSize};
use std::time::Instant;
fn main() {
    let paragraph = "Сон 🌙 у тихого берега. ".repeat(64);
    let count = 1_048_576usize.div_ceil(paragraph.len());
    let text = std::iter::repeat_n(paragraph.as_str(), count)
        .collect::<Vec<_>>()
        .join("\n");
    let document = Document::from_plain(&text);
    let main = MainThreadMarker::new().unwrap();
    unsafe {
        let pool: *mut AnyObject = msg_send![class!(NSAutoreleasePool), new];
        let _: *mut AnyObject = msg_send![class!(NSApplication), sharedApplication];
        let window: *mut AnyObject = msg_send![class!(NSWindow), alloc];
        let window: *mut AnyObject = msg_send![window, initWithContentRect: NSRect::new(NSPoint::new(0.,0.),NSSize::new(800.,500.)), styleMask: 3usize, backing: 2usize, defer: false];
        let parent: *mut AnyObject = msg_send![window, contentView];
        let start = Instant::now();
        let mut view = RichTextView::new(
            main,
            NSRect::new(NSPoint::new(0., 0.), NSSize::new(800., 500.)),
            &document,
            true,
        )
        .unwrap();
        view.attach(&*parent);
        let load_ms = start.elapsed().as_secs_f64() * 1000.;
        let mut times = vec![];
        for i in 1..=40 {
            view.move_to_start();
            let start = Instant::now();
            view.insert_plain_text("я🌙").unwrap();
            let output = view.document().unwrap();
            times.push(start.elapsed().as_secs_f64() * 1000.);
            assert_eq!(output.plain().len(), text.len() + i * "я🌙".len());
        }
        times.sort_by(f64::total_cmp);
        let p95 = times[38];
        println!(
            "utf8_bytes={} paragraphs={} load_ms={load_ms:.1} insert_plus_export_p95_ms={p95:.2} (hidden native adapter; excludes UI frame)",
            text.len(),
            count
        );
        drop(view);
        let _: () = msg_send![window, release];
        let _: () = msg_send![pool, drain];
    }
}

//! Integration check of the macOS text-input protocol; run on the main thread.
#[cfg(target_os = "macos")]
#[link(name = "AppKit", kind = "framework")]
unsafe extern "C" {}
#[cfg(target_os = "macos")]
fn main() {
    use objc2::{MainThreadMarker, class, msg_send, runtime::AnyObject};
    use objc2_foundation::{NSRange, NSString};
    let _main = MainThreadMarker::new().expect("AppKit requires the main thread");
    // SAFETY: all objects are created, accessed and released on the main thread.
    // No borrowed object survives its owning text view or autorelease pool.
    unsafe {
        let pool: *mut AnyObject = msg_send![class!(NSAutoreleasePool), new];
        let _: *mut AnyObject = msg_send![class!(NSApplication), sharedApplication];
        let view: *mut AnyObject = msg_send![class!(NSTextView), alloc];
        let view: *mut AnyObject = msg_send![view, initUsingTextLayoutManager: true];
        let _: () = msg_send![view, setAllowsUndo: true];
        let original = NSString::from_str("Сон 🌙\n");
        let _: () = msg_send![view, setString: &*original];
        let _: () = msg_send![view, setSelectedRange: NSRange::new(7, 0)];
        let pending = NSString::from_str("ni");
        let _: () = msg_send![view, setMarkedText: &*pending, selectedRange: NSRange::new(2,0), replacementRange: NSRange::new(usize::MAX,0)];
        let marked: bool = msg_send![view, hasMarkedText];
        assert!(marked, "preedit must remain marked");
        let candidate = NSString::from_str("に");
        let _: () = msg_send![view, setMarkedText: &*candidate, selectedRange: NSRange::new(1,0), replacementRange: NSRange::new(usize::MAX,0)];
        let committed = NSString::from_str("日🌙");
        let _: () =
            msg_send![view, insertText: &*committed, replacementRange: NSRange::new(usize::MAX,0)];
        let marked: bool = msg_send![view, hasMarkedText];
        assert!(!marked, "commit must end composition");
        let value: *mut NSString = msg_send![view, string];
        assert_eq!((*value).to_string(), "Сон 🌙\n日🌙");
        // A cancelled composition must remove only the marked region.
        let pending = NSString::from_str("temporary");
        let _: () = msg_send![view, setMarkedText: &*pending, selectedRange: NSRange::new(9,0), replacementRange: NSRange::new(usize::MAX,0)];
        let empty = NSString::from_str("");
        let _: () =
            msg_send![view, insertText: &*empty, replacementRange: NSRange::new(usize::MAX,0)];
        let value: *mut NSString = msg_send![view, string];
        assert_eq!((*value).to_string(), "Сон 🌙\n日🌙");
        let _: () = msg_send![view, release];
        let _: () = msg_send![pool, drain];
    }
    println!(
        "PASS: AppKit marked text replacement, commit, cancellation, Cyrillic and UTF-16 emoji boundaries"
    );
}
#[cfg(not(target_os = "macos"))]
fn main() {
    panic!("This check requires macOS");
}

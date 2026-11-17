//! Small main-thread-only AppKit integration points.
use objc2::{MainThreadMarker, class, msg_send, runtime::AnyObject, sel};
use objc2_foundation::NSString;

/// Install standard responder-chain editing commands alongside iced's app menu.
/// Calling this twice is harmless; ownership transfers to the menu hierarchy.
pub fn install_edit_menu(_main_thread: MainThreadMarker) {
    // SAFETY: MainThreadMarker proves AppKit's threading requirement. Allocated
    // objects are released after their parent retains them; selectors target the
    // current first responder, never a retained editor pointer.
    unsafe {
        let app: *mut AnyObject = msg_send![class!(NSApplication), sharedApplication];
        let menu: *mut AnyObject = msg_send![app, mainMenu];
        if menu.is_null() {
            return;
        }
        let title = NSString::from_str("Правка");
        let existing: *mut AnyObject = msg_send![menu, itemWithTitle: &*title];
        if !existing.is_null() {
            return;
        }
        let root: *mut AnyObject = msg_send![class!(NSMenuItem), new];
        let _: () = msg_send![root, setTitle: &*title];
        let submenu: *mut AnyObject = msg_send![class!(NSMenu), alloc];
        let submenu: *mut AnyObject = msg_send![submenu, initWithTitle: &*title];
        for (label, action, key, shift) in [
            ("Отменить", sel!(undo:), "z", false),
            ("Повторить", sel!(redo:), "z", true),
            ("Вырезать", sel!(cut:), "x", false),
            ("Копировать", sel!(copy:), "c", false),
            ("Вставить", sel!(paste:), "v", false),
            ("Выделить всё", sel!(selectAll:), "a", false),
        ] {
            let label = NSString::from_str(label);
            let key = NSString::from_str(key);
            let item: *mut AnyObject = msg_send![class!(NSMenuItem), alloc];
            let item: *mut AnyObject =
                msg_send![item, initWithTitle: &*label, action: action, keyEquivalent: &*key];
            let modifiers = (1usize << 20) | if shift { 1usize << 17 } else { 0 };
            let _: () = msg_send![item, setKeyEquivalentModifierMask: modifiers];
            let _: () = msg_send![submenu, addItem: item];
            let _: () = msg_send![item, release];
        }
        let _: () = msg_send![root, setSubmenu: submenu];
        let _: () = msg_send![menu, addItem: root];
        let _: () = msg_send![submenu, release];
        let _: () = msg_send![root, release];
    }
}

/// Read the user's preference without changing system settings.
pub fn reduced_motion(_main_thread: MainThreadMarker) -> bool {
    // SAFETY: NSWorkspace is accessed on the main thread; the shared object is borrowed.
    unsafe {
        let workspace: *mut AnyObject = msg_send![class!(NSWorkspace), sharedWorkspace];
        msg_send![workspace, accessibilityDisplayShouldReduceMotion]
    }
}

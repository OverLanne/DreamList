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

/// Route the application menu's Cmd+Q through iced's close-request guard.
pub fn install_window_menu(_main_thread: MainThreadMarker, view: &AnyObject) {
    // SAFETY: the view is borrowed from iced's live window on the AppKit thread.
    // NSMenuItem's target is non-owning; it never outlives this sole app window.
    unsafe {
        let app: *mut AnyObject = msg_send![class!(NSApplication), sharedApplication];
        let menu: *mut AnyObject = msg_send![app, mainMenu];
        if menu.is_null() {
            return;
        }
        let count: isize = msg_send![menu, numberOfItems];
        if count == 0 {
            return;
        }
        let root: *mut AnyObject = msg_send![menu, itemAtIndex: 0isize];
        let submenu: *mut AnyObject = msg_send![root, submenu];
        if submenu.is_null() {
            return;
        }
        let window: *mut AnyObject = msg_send![view, window];
        if window.is_null() {
            return;
        }
        let count: isize = msg_send![submenu, numberOfItems];
        for index in 0..count {
            let item: *mut AnyObject = msg_send![submenu, itemAtIndex: index];
            let key: *mut NSString = msg_send![item, keyEquivalent];
            if !key.is_null() && (&*key).to_string() == "q" {
                let _: () = msg_send![item, setAction: sel!(performClose:)];
                let _: () = msg_send![item, setTarget: window];
            }
        }
    }
}

/// Native responder shortcuts must not consume iced text-input shortcuts.
pub fn native_edit_shortcuts(main: MainThreadMarker, active: bool) {
    install_edit_menu(main);
    // SAFETY: this application's menu hierarchy is accessed on the AppKit thread.
    unsafe {
        let app: *mut AnyObject = msg_send![class!(NSApplication), sharedApplication];
        let menu: *mut AnyObject = msg_send![app, mainMenu];
        if menu.is_null() {
            return;
        }
        let title = NSString::from_str("Правка");
        let root: *mut AnyObject = msg_send![menu, itemWithTitle: &*title];
        if root.is_null() {
            return;
        }
        let submenu: *mut AnyObject = msg_send![root, submenu];
        if submenu.is_null() {
            return;
        }
        for (index, key) in ["z", "z", "x", "c", "v", "a"].iter().enumerate() {
            let count: usize = msg_send![submenu, numberOfItems];
            if index >= count {
                break;
            }
            let item: *mut AnyObject = msg_send![submenu, itemAtIndex: index];
            let key = NSString::from_str(if active { key } else { "" });
            let _: () = msg_send![item, setKeyEquivalent: &*key];
        }
    }
}

/// Native directory chooser. Library initialization happens only after the user chooses.
pub fn pick_library_directory(_main: MainThreadMarker, create: bool) -> Option<std::path::PathBuf> {
    // SAFETY: synchronous NSOpenPanel is used solely on AppKit's main thread.
    unsafe {
        let panel: *mut AnyObject = msg_send![class!(NSOpenPanel), openPanel];
        let _: () = msg_send![panel, setCanChooseDirectories: true];
        let _: () = msg_send![panel, setCanChooseFiles: false];
        let _: () = msg_send![panel, setAllowsMultipleSelection: false];
        let _: () = msg_send![panel, setCanCreateDirectories: create];
        let title = NSString::from_str(if create {
            "Выберите пустую папку для новой библиотеки"
        } else {
            "Открыть библиотеку DreamList"
        });
        let _: () = msg_send![panel, setMessage: &*title];
        let response: isize = msg_send![panel, runModal];
        if response != 1 {
            return None;
        }
        let url: *mut AnyObject = msg_send![panel, URL];
        if url.is_null() {
            return None;
        }
        let path: *mut NSString = msg_send![url, path];
        if path.is_null() {
            return None;
        }
        Some(std::path::PathBuf::from((&*path).to_string()))
    }
}

pub fn pick_media(main: MainThreadMarker) -> Vec<std::path::PathBuf> {
    pick_media_files(main, false)
}

pub fn pick_cover(main: MainThreadMarker) -> Option<std::path::PathBuf> {
    pick_media_files(main, true).into_iter().next()
}

fn pick_media_files(_main: MainThreadMarker, cover: bool) -> Vec<std::path::PathBuf> {
    // SAFETY: native picker runs synchronously on the window thread.
    unsafe {
        let panel: *mut AnyObject = msg_send![class!(NSOpenPanel), openPanel];
        let _: () = msg_send![panel, setCanChooseDirectories: false];
        let _: () = msg_send![panel, setCanChooseFiles: true];
        let _: () = msg_send![panel, setAllowsMultipleSelection: !cover];
        let prompt = if cover {
            let extensions = ["jpg", "jpeg", "png", "webp"].map(NSString::from_str);
            let types = objc2_foundation::NSArray::from_slice(&extensions.each_ref().map(|s| &**s));
            let _: () = msg_send![panel, setAllowedFileTypes: &*types];
            "Выберите изображение для обложки (JPEG, PNG или WebP)."
        } else {
            "Выберите фото JPEG, PNG, WebP или видео MP4. Всего до 20 вложений."
        };
        let _: () = msg_send![panel, setMessage: &*NSString::from_str(prompt)];
        let response: isize = msg_send![panel, runModal];
        if response != 1 {
            return vec![];
        }
        let urls: *mut AnyObject = msg_send![panel, URLs];
        let count: usize = msg_send![urls, count];
        let mut paths = vec![];
        for index in 0..count {
            let url: *mut AnyObject = msg_send![urls, objectAtIndex: index];
            let path: *mut NSString = msg_send![url, path];
            if !path.is_null() {
                paths.push(std::path::PathBuf::from((*path).to_string()));
            }
        }
        paths
    }
}

pub fn open_library_in_finder(
    _main: MainThreadMarker,
    path: &std::path::Path,
) -> Result<(), String> {
    // SAFETY: NSWorkspace and its local file URL are used on AppKit's main thread.
    unsafe {
        let workspace: *mut AnyObject = msg_send![class!(NSWorkspace), sharedWorkspace];
        let name = NSString::from_str(&path.to_string_lossy());
        let url: *mut AnyObject =
            msg_send![class!(NSURL), fileURLWithPath: &*name, isDirectory: true];
        let opened: bool = msg_send![workspace, openURL: url];
        if opened {
            Ok(())
        } else {
            Err("Не удалось открыть папку библиотеки в Finder".into())
        }
    }
}

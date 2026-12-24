//! Main-thread owned TextKit editor. Persistence remains a Rust Document.
mod table;
use crate::{
    domain::rich_text::Document,
    editor::{
        Marks,
        blocks::{BlockDocument, Kind, Span},
    },
};
use objc2::{MainThreadMarker, class, msg_send, rc::Retained, runtime::AnyObject};
use objc2_foundation::{NSPoint, NSRange, NSRect, NSSize, NSString};

use super::editor_events::{Kind as EventKind, emit};
use objc2::{DefinedClass, MainThreadOnly, define_class, sel};
use objc2_foundation::NSObject;
use std::cell::{Cell, RefCell};
#[derive(Default)]
struct ObserverState {
    changed: Cell<bool>,
    generation: Cell<u64>,
    pending_list: RefCell<Option<Retained<AnyObject>>>,
}
define_class!(
    // SAFETY: NSObject has no additional subclass invariants; callbacks run on AppKit's main thread.
    #[unsafe(super = NSObject)]
    #[thread_kind = MainThreadOnly]
    #[ivars = ObserverState]
    struct DreamListTextObserver;
    impl DreamListTextObserver {
        #[unsafe(method(clipBoundsChanged:))]
        fn clip_bounds_changed(&self, notification: &AnyObject) {
            // SAFETY: this notification is registered for the editor's own NSClipView.
            unsafe {
                let clip: *mut AnyObject = msg_send![notification, object];
                let document: *mut AnyObject = msg_send![clip, documentView];
                if !document.is_null() {
                    let visible: NSRect = msg_send![clip, documentVisibleRect];
                    let _: () = msg_send![document, setNeedsDisplayInRect: visible];
                }
            }
        }
        #[unsafe(method(textDidChange:))]
        fn text_changed(&self, notification: &AnyObject) {
            // TextKit normally invalidates glyph rectangles only; markers occupy the gutter.
            unsafe {
                let view: *mut AnyObject = msg_send![notification, object];
                let visible: NSRect = msg_send![view, visibleRect];
                let _: () = msg_send![view, setNeedsDisplayInRect: visible];
            }
            let pending = self.ivars().pending_list.borrow_mut().take();
            if let Some(style) = pending {
                // SAFETY: AppKit notification carries this main-thread NSTextView.
                // Only attributes change; marked text and its UTF-16 contents stay untouched.
                unsafe {
                    let view: *mut AnyObject = msg_send![notification, object];
                    let storage: *mut AnyObject = msg_send![view, textStorage];
                    let length: usize = msg_send![storage, length];
                    if length > 0 {
                        let value: *mut NSString = msg_send![view, string];
                        let range: NSRange = msg_send![value, paragraphRangeForRange: NSRange::new(0, 0)];
                        let key = NSString::from_str("NSParagraphStyle");
                        let _: () = msg_send![storage, addAttribute: &*key, value: &*style, range: range];
                        let attributes: *mut AnyObject = msg_send![view, typingAttributes];
                        let mutable: *mut AnyObject = msg_send![attributes, mutableCopy];
                        let _: () = msg_send![mutable, setObject: &*style, forKey: &*key];
                        let _: () = msg_send![view, setTypingAttributes: mutable];
                        let _: () = msg_send![mutable, release];
                    } else {
                        *self.ivars().pending_list.borrow_mut() = Some(style);
                    }
                }
            }
            self.ivars().changed.set(true);
            emit(self.ivars().generation.get(), EventKind::Changed);
        }
        #[unsafe(method(textViewDidChangeSelection:))]
        fn selection_changed(&self, _notification: &AnyObject) {
            emit(self.ivars().generation.get(), EventKind::Selection);
        }
        #[unsafe(method(textDidBeginEditing:))]
        fn began(&self, _notification: &AnyObject) {
            emit(self.ivars().generation.get(), EventKind::Focused);
        }
        #[unsafe(method(textDidEndEditing:))]
        fn ended(&self, _notification: &AnyObject) {
            emit(self.ivars().generation.get(), EventKind::Blurred);
        }
        #[unsafe(method(textView:shouldChangeTextInRange:replacementString:))]
        fn allow_edit(&self, view: &AnyObject, range: NSRange, replacement: Option<&NSString>) -> bool {
            replacement.is_none_or(|text| table::allow_edit(view, range, text))
        }
        #[unsafe(method(textView:doCommandBySelector:))]
        fn command(&self, view: &AnyObject, command: objc2::runtime::Sel) -> bool {
            if command == sel!(insertTab:) || command == sel!(insertBacktab:) || command == sel!(insertNewline:) {
                // SAFETY: never interrupt an active input-method composition.
                let marked: bool = unsafe { msg_send![view, hasMarkedText] };
                if !marked && table::navigate(view, command == sel!(insertBacktab:)) { return true.into(); }
            }
            if command == sel!(insertNewline:) || command == sel!(deleteBackward:) {
                // SAFETY: TextKit invokes the delegate on the editor's main thread.
                unsafe {
                    let marked: bool = msg_send![view, hasMarkedText];
                    if marked { return false.into(); }
                    let selected: NSRange = msg_send![view, selectedRange];
                    let value: *mut NSString = msg_send![view, string];
                    let range: NSRange = msg_send![value, paragraphRangeForRange: selected];
                    let paragraph: *mut NSString = msg_send![value, substringWithRange: range];
                    let attributes: *mut AnyObject = msg_send![view, typingAttributes];
                    let key = NSString::from_str("NSParagraphStyle");
                    let style: *mut AnyObject = msg_send![attributes, objectForKey: &*key];
                    let count: usize = if style.is_null() { 0 } else {
                        let lists: *mut AnyObject = msg_send![style, textLists];
                        msg_send![lists, count]
                    };
                    let exits_list = if command == sel!(insertNewline:) {
                        (*paragraph).to_string().trim().is_empty()
                    } else { selected.length == 0 && selected.location == range.location };
                    if exits_list && count > 0 {
                        if range.length > 0 {
                            let allowed: bool = msg_send![view, shouldChangeTextInRange: range, replacementString: std::ptr::null::<NSString>()];
                            if !allowed { return true.into(); }
                        }
                        let plain: *mut AnyObject = msg_send![class!(NSParagraphStyle), defaultParagraphStyle];
                        if range.length > 0 {
                            let storage: *mut AnyObject = msg_send![view, textStorage];
                            let _: () = msg_send![storage, addAttribute: &*key, value: plain, range: range];
                        }
                        let mutable: *mut AnyObject = msg_send![attributes, mutableCopy];
                        let _: () = msg_send![mutable, setObject: plain, forKey: &*key];
                        let _: () = msg_send![view, setTypingAttributes: mutable];
                        let _: () = msg_send![mutable, release];
                        self.ivars().pending_list.borrow_mut().take();
                        let _: () = msg_send![view, didChangeText];
                        return true.into();
                    }
                }
            }
            let kind = if command == sel!(cancelOperation:) { EventKind::Escape }
                else if command == sel!(insertTab:) { EventKind::Tab(false) }
                else if command == sel!(insertBacktab:) { EventKind::Tab(true) }
                else { return false.into(); };
            if self.ivars().generation.get() == 0 { return false.into(); }
            emit(self.ivars().generation.get(), kind); true
        }
    }
);
impl DreamListTextObserver {
    fn new(main: MainThreadMarker) -> Retained<Self> {
        let this = Self::alloc(main).set_ivars(ObserverState::default());
        // SAFETY: NSObject init has this exact signature.
        unsafe { msg_send![super(this), init] }
    }
}
#[derive(Debug, Clone, Copy)]
pub enum Command {
    Bold,
    Italic,
    Undo,
    Redo,
    Heading(u8),
    Bullet,
    Numbered,
    Clear,
    Table,
    AddRow,
    AddColumn,
    DeleteRow,
    DeleteColumn,
}
pub struct RichTextView {
    scroll: Retained<AnyObject>,
    editor: Retained<AnyObject>,
    _main: MainThreadMarker,
    editable: bool,
    frame: Cell<NSRect>,
    observer: Retained<DreamListTextObserver>,
}
impl RichTextView {
    pub fn new(
        main: MainThreadMarker,
        frame: NSRect,
        document: &Document,
        editable: bool,
    ) -> Result<Self, String> {
        document.validate()?;
        // SAFETY: AppKit objects are created and retained on the main thread.
        unsafe {
            let _: *mut AnyObject = msg_send![class!(NSApplication), sharedApplication];
            let scroll: *mut AnyObject = msg_send![class!(NSScrollView), alloc];
            let scroll: *mut AnyObject = msg_send![scroll, initWithFrame: frame];
            let scroll =
                Retained::from_raw(scroll).ok_or("Не удалось создать прокрутку редактора")?;
            let editor: *mut AnyObject = msg_send![clipboard_editor_class(), alloc];
            let editor: *mut AnyObject = msg_send![editor, initUsingTextLayoutManager: true];
            let editor = Retained::from_raw(editor).ok_or("Не удалось создать редактор")?;
            let custom: bool = msg_send![&*editor, isKindOfClass: clipboard_editor_class()];
            if !custom {
                return Err("TextKit заменил класс редактора".into());
            }
            let _: () = msg_send![&*editor, setFrame: NSRect::new(Default::default(), frame.size)];
            let _: () = msg_send![&*editor, setRichText: true];
            let _: () = msg_send![&*editor, setImportsGraphics: false];
            let _: () = msg_send![&*editor, setAllowsUndo: true];
            let _: () = msg_send![&*editor, setEditable: editable];
            let _: () = msg_send![&*editor, setSelectable: true];
            let _: () = msg_send![&*editor, setTextContainerInset: NSSize::new(8., 9.)];
            let _: () = msg_send![&*editor, setVerticallyResizable: true];
            let _: () = msg_send![&*editor, setHorizontallyResizable: false];
            let _: () = msg_send![&*editor, setAutoresizingMask: 2usize];
            let container: *mut AnyObject = msg_send![&*editor, textContainer];
            let _: () = msg_send![container, setWidthTracksTextView: true];
            let _: () =
                msg_send![container, setContainerSize: NSSize::new(frame.size.width, f64::MAX)];
            let background: *mut AnyObject =
                msg_send![class!(NSColor), colorWithCalibratedWhite: 0.04f64, alpha: 1.0f64];
            let foreground: *mut AnyObject =
                msg_send![class!(NSColor), colorWithCalibratedWhite: 0.95f64, alpha: 1.0f64];
            let _: () = msg_send![&*editor, setBackgroundColor: background];
            let _: () = msg_send![&*editor, setTextColor: foreground];
            let _: () = msg_send![&*editor, setInsertionPointColor: foreground];
            // Give TextKit its own drawing surface above the GPU-backed parent.
            let _: () = msg_send![&*scroll, setWantsLayer: true];
            let clip: *mut AnyObject = msg_send![&*scroll, contentView];

            let _: () = msg_send![&*scroll, setHasVerticalScroller: true];
            let _: () = msg_send![&*scroll, setDocumentView: &*editor];
            let observer = DreamListTextObserver::new(main);
            let center: *mut AnyObject = msg_send![class!(NSNotificationCenter), defaultCenter];
            let bounds_changed = NSString::from_str("NSViewBoundsDidChangeNotification");
            let _: () = msg_send![clip, setPostsBoundsChangedNotifications: true];
            let _: () = msg_send![center, addObserver: &*observer, selector: sel!(clipBoundsChanged:), name: &*bounds_changed, object: clip];
            let _: () = msg_send![&*editor, setDelegate: &*observer];
            let mut view = Self {
                scroll,
                editor,
                _main: main,
                editable,
                frame: Cell::new(frame),
                observer,
            };
            view.load(document)?;
            Ok(view)
        }
    }
    pub fn set_light_theme(&self, light: bool) {
        // SAFETY: the view and its colors belong to the AppKit main thread.
        unsafe {
            let background: *mut AnyObject = msg_send![class!(NSColor), colorWithCalibratedWhite: if light {1.0f64} else {0.04f64}, alpha: 1.0f64];
            let foreground: *mut AnyObject = msg_send![class!(NSColor), colorWithCalibratedWhite: if light {0.10f64} else {0.95f64}, alpha: 1.0f64];
            let _: () = msg_send![&*self.scroll, setBackgroundColor: background];
            let _: () = msg_send![&*self.editor, setBackgroundColor: background];
            // The rounded panel underneath is painted by iced. Opaque AppKit
            // backgrounds would cover it with a second square-edged rectangle.
            let _: () = msg_send![&*self.scroll, setDrawsBackground: false];
            let _: () = msg_send![&*self.editor, setDrawsBackground: false];
            let _: () = msg_send![&*self.editor, setTextColor: foreground];
            let _: () = msg_send![&*self.editor, setInsertionPointColor: foreground];
        }
    }
    pub fn set_generation(&self, generation: u64) {
        self.observer.ivars().generation.set(generation);
    }
    pub fn blur(&self) {
        // SAFETY: restore the parent responder before iced focuses one of its fields.
        unsafe {
            let window: *mut AnyObject = msg_send![&*self.editor, window];
            let parent: *mut AnyObject = msg_send![&*self.scroll, superview];
            if !window.is_null() && !parent.is_null() {
                let responder: *mut AnyObject = msg_send![window, firstResponder];
                if std::ptr::eq(responder, &*self.editor) {
                    let _: bool = msg_send![window, makeFirstResponder: parent];
                }
            }
        }
    }
    pub fn attach(&self, parent: &AnyObject) {
        // SAFETY: self carries a non-Send main-thread marker; parent is a live borrowed NSView.
        unsafe {
            let _: () = msg_send![parent, addSubview: &*self.scroll];
        }
    }
    pub fn set_frame(&self, frame: NSRect) {
        if self.frame.replace(frame) == frame {
            return;
        }
        // SAFETY: retained view, main thread.
        unsafe {
            let _: () = msg_send![&*self.scroll, setFrame: frame];
        }
    }
    // Animate presentation only. When closing is interrupted, Core Animation
    // automatically restores the live view, even if no more iced events arrive.
    pub fn transition(&self, closing_ms: Option<u64>) {
        // SAFETY: layer-backed AppKit scroll view on the main thread. The
        // keyframe arrays are copied synchronously by Core Animation.
        unsafe {
            let layer: *mut AnyObject = msg_send![&*self.scroll, layer];
            if layer.is_null() {
                return;
            }
            let key = NSString::from_str("dreamlist.text");
            let property = NSString::from_str("opacity");
            let anim: *mut AnyObject =
                msg_send![class!(CAKeyframeAnimation), animationWithKeyPath: &*property];
            let duration = closing_ms.map_or(0.24, |ms| ms as f64 / 1000. + 0.06);
            let (values, times) = if closing_ms.is_some() {
                let current: *mut AnyObject = msg_send![layer, presentationLayer];
                let alpha: f32 = if current.is_null() {
                    msg_send![layer, opacity]
                } else {
                    msg_send![current, opacity]
                };
                ([f64::from(alpha), 0., 0.], [0., 0.06 / duration, 1.])
            } else {
                ([0., 0., 1.], [0., 0.23, 1.])
            };
            let array = |items: [f64; 3]| -> *mut AnyObject {
                let numbers: [*mut AnyObject; 3] =
                    items.map(|v| msg_send![class!(NSNumber), numberWithDouble: v]);
                msg_send![class!(NSArray), arrayWithObjects: numbers.as_ptr(), count: numbers.len()]
            };
            let _: () = msg_send![anim, setValues: array(values)];
            let _: () = msg_send![anim, setKeyTimes: array(times)];
            let _: () = msg_send![anim, setDuration: duration];
            let _: () = msg_send![layer, addAnimation: anim, forKey: &*key];
        }
    }
    pub fn set_opacity(&self, opacity: f32) {
        // SAFETY: the scroll view is retained by this main-thread-only owner.
        unsafe {
            // Follow the same horizontal reveal as the iced description panel.
            let mut origin = self.frame.get().origin;
            origin.x += f64::from(crate::ui::effects::CASCADE_SHIFT * (1. - opacity));
            let current: NSRect = msg_send![&*self.scroll, frame];
            if current.origin != origin {
                let _: () = msg_send![&*self.scroll, setFrameOrigin: origin];
            }
            let _: () = msg_send![&*self.scroll,setAlphaValue:f64::from(opacity)];
        }
    }
    pub fn set_hidden(&self, hidden: bool) {
        if hidden {
            self.blur();
        }
        // SAFETY: retained view on the main thread; iced remains the first responder.
        unsafe {
            if hidden {
                let layer: *mut AnyObject = msg_send![&*self.scroll, layer];
                if !layer.is_null() {
                    let _: () = msg_send![layer, removeAnimationForKey: &*NSString::from_str("dreamlist.text")];
                }
            }
            let _: () = msg_send![&*self.scroll, setHidden: hidden];
        }
    }
    pub fn focus(&self) {
        // SAFETY: the window is borrowed only during this synchronous call.
        unsafe {
            let window: *mut AnyObject = msg_send![&*self.editor, window];
            if !window.is_null() {
                let _: bool = msg_send![window, makeFirstResponder: &*self.editor];
            }
        }
    }
    /// Avoid exporting a large document on frames where no edit occurred.
    pub fn take_changed(&self) -> bool {
        self.observer.ivars().changed.replace(false)
    }
    pub fn editable(&self) -> bool {
        self.editable
    }
    pub fn copy_selection_to_pasteboard(&self, pasteboard: &AnyObject) -> Result<(), String> {
        // SAFETY: native selection export is read-only and uses an explicit pasteboard.
        unsafe {
            let types: *mut AnyObject = msg_send![&*self.editor, writablePasteboardTypes];
            let written: bool =
                msg_send![&*self.editor, writeSelectionToPasteboard: pasteboard, types: types];
            if !written {
                return Err("Не удалось скопировать выделение".into());
            }
        }
        Ok(())
    }
    /// Paste through the same sanitized path used by Cmd+V, without changing the general clipboard.
    pub fn paste_from_pasteboard(&mut self, pasteboard: &AnyObject) -> Result<(), String> {
        paste_into(&self.editor, pasteboard)
    }
    /// Toolbar states: Some(true/false) means uniform, None means mixed.
    pub fn formatting_state(&self) -> [Option<bool>; 9] {
        let mut result = [Some(false); 9];
        let mut first = true;
        // SAFETY: all attribute reads use valid UTF-16 indices from the native selection.
        unsafe {
            let selected: NSRange = msg_send![&*self.editor, selectedRange];
            let storage: *mut AnyObject = msg_send![&*self.editor, textStorage];
            let typing: *mut AnyObject = msg_send![&*self.editor, typingAttributes];
            let manager: *mut AnyObject = msg_send![class!(NSFontManager), sharedFontManager];
            let font_key = NSString::from_str("NSFont");
            let paragraph_key = NSString::from_str("NSParagraphStyle");
            // Grid commands use the first selected character. If a selection
            // starts outside a grid but reaches one, neither grid commands
            // nor paragraph styles apply. Check that during the existing walk.
            if selected.length == 0 {
                result[8] = Some(table::contains_cell(&self.editor, selected));
            }
            let mut index = selected.location;
            let end = selected.location + selected.length;
            loop {
                let mut font_range = NSRange::new(index, 1);
                let mut paragraph_range = NSRange::new(index, 1);
                let font: *mut AnyObject = if selected.length == 0 {
                    msg_send![typing, objectForKey: &*font_key]
                } else {
                    msg_send![storage, attribute: &*font_key, atIndex: index, effectiveRange: &mut font_range]
                };
                let style: *mut AnyObject = if selected.length == 0 {
                    msg_send![typing, objectForKey: &*paragraph_key]
                } else {
                    msg_send![storage, attribute: &*paragraph_key, atIndex: index, effectiveRange: &mut paragraph_range]
                };
                let size: f64 = if font.is_null() {
                    20.
                } else {
                    msg_send![font, pointSize]
                };
                let traits: usize = if font.is_null() {
                    0
                } else {
                    msg_send![manager, traitsOfFont: font]
                };
                let mut values = [false; 8];
                values[3] = traits & 2 != 0;
                values[4] = traits & 1 != 0;
                let mut list = None;
                if !style.is_null() {
                    if selected.length > 0
                        && result[8] == Some(false)
                        && table::table_block(&*style).is_some()
                    {
                        result[8] = first.then_some(true);
                    }
                    let lists: *mut AnyObject = msg_send![style, textLists];
                    let count: usize = msg_send![lists, count];
                    if count > 0 {
                        let item: *mut AnyObject = msg_send![lists, objectAtIndex: 0usize];
                        let marker: *mut NSString = msg_send![item, markerFormat];
                        list = Some((*marker).to_string().contains("decimal"));
                    }
                }
                let block = if let Some(ordered) = list {
                    if ordered { 7 } else { 6 }
                } else if size >= 29. {
                    1
                } else if size >= 23. {
                    2
                } else {
                    0
                };
                values[block] = true;
                for i in 0..8 {
                    if first {
                        result[i] = Some(values[i]);
                    } else if result[i] != Some(values[i]) {
                        result[i] = None;
                    }
                }
                first = false;
                if selected.length == 0 {
                    break;
                }
                let next = font_range
                    .location
                    .saturating_add(font_range.length)
                    .min(
                        paragraph_range
                            .location
                            .saturating_add(paragraph_range.length),
                    )
                    .min(end);
                if next <= index || next >= end {
                    break;
                }
                index = next;
            }
        }
        result
    }
    /// UTF-16 selection used by TextKit, including the caret for an empty range.
    pub fn selection(&self) -> NSRange {
        // SAFETY: retained main-thread NSTextView.
        unsafe { msg_send![&*self.editor, selectedRange] }
    }
    /// Native input-method composition, kept inside TextKit until committed.
    pub fn update_composition(&mut self, text: &str) -> Result<(), String> {
        if !self.editable {
            return Err("Карточка открыта для просмотра".into());
        }
        // SAFETY: selectedRange counts UTF-16; NSNotFound lets TextKit replace its marked range.
        unsafe {
            let value = NSString::from_str(text);
            let _: () = msg_send![&*self.editor, setMarkedText: &*value, selectedRange: NSRange::new(text.encode_utf16().count(), 0), replacementRange: NSRange::new(usize::MAX, 0)];
        }
        Ok(())
    }
    pub fn has_composition(&self) -> bool {
        // SAFETY: native input state on the main thread.
        unsafe { msg_send![&*self.editor, hasMarkedText] }
    }
    pub fn move_to_start(&self) {
        // SAFETY: zero is a valid UTF-16 caret position in every document.
        unsafe {
            let _: () = msg_send![&*self.editor, setSelectedRange: NSRange::new(0, 0)];
        }
    }
    pub fn delete_backward(&mut self) -> Result<(), String> {
        if !self.editable {
            return Err("Карточка открыта для просмотра".into());
        }
        // SAFETY: native editing command, dispatched through the delegate.
        unsafe {
            let _: () = msg_send![&*self.editor, doCommandBySelector: sel!(deleteBackward:)];
        }
        Ok(())
    }
    pub fn insert_newline(&mut self) -> Result<(), String> {
        if !self.editable {
            return Err("Карточка открыта для просмотра".into());
        }
        // SAFETY: use the native command path, including the TextKit delegate.
        unsafe {
            let _: () = msg_send![&*self.editor, doCommandBySelector: sel!(insertNewline:)];
        }
        Ok(())
    }
    pub fn select_all(&self) {
        // SAFETY: selection alone is allowed in both editing and read-only modes.
        unsafe {
            let storage: *mut AnyObject = msg_send![&*self.editor, textStorage];
            let length: usize = msg_send![storage, length];
            let _: () = msg_send![&*self.editor, setSelectedRange: NSRange::new(0, length)];
        }
    }
    /// Insert plain text through TextKit, preserving active typing attributes and undo.
    pub fn insert_plain_text(&mut self, text: &str) -> Result<(), String> {
        if !self.editable {
            return Err("Карточка открыта для просмотра".into());
        }
        // SAFETY: NSString and the selected range belong to this main-thread editor.
        unsafe {
            let value = NSString::from_str(text);
            let range: NSRange = if self.has_composition() {
                msg_send![&*self.editor, markedRange]
            } else {
                msg_send![&*self.editor, selectedRange]
            };
            let _: () = msg_send![&*self.editor, insertText: &*value, replacementRange: range];
        }
        Ok(())
    }
    pub fn command(&mut self, command: Command) -> Result<(), String> {
        if !self.editable {
            return Err("Карточка открыта для просмотра".into());
        }
        if matches!(command, Command::Heading(level) if level > 2) {
            return Err("Допустимы абзац, H1 и H2".into());
        }
        let editor = &*self.editor;
        // SAFETY: main-thread retained NSTextView; ranges come from its selection.
        unsafe {
            let selected: NSRange = msg_send![editor, selectedRange];
            let inside = table::contains_cell(editor, selected);
            if inside
                && matches!(
                    command,
                    Command::Heading(_) | Command::Bullet | Command::Numbered
                )
            {
                return Ok(());
            }
            match command {
                Command::Table
                | Command::AddRow
                | Command::AddColumn
                | Command::DeleteRow
                | Command::DeleteColumn => {
                    if self.has_composition() {
                        return Ok(());
                    }
                    self.observer.ivars().pending_list.borrow_mut().take();
                    table::edit(editor, command)?;
                    self.focus();
                }
                Command::Clear => {
                    self.observer.ivars().pending_list.borrow_mut().take();
                    let selection: NSRange = msg_send![editor, selectedRange];
                    let font_key = NSString::from_str("NSFont");
                    let paragraph_key = NSString::from_str("NSParagraphStyle");
                    let font: *mut AnyObject = msg_send![class!(NSFont), systemFontOfSize: 20.0f64];
                    let style: *mut AnyObject =
                        msg_send![class!(NSParagraphStyle), defaultParagraphStyle];
                    let value: *mut NSString = msg_send![editor, string];
                    let paragraph: NSRange = msg_send![value, paragraphRangeForRange: selection];
                    if paragraph.length > 0 {
                        let allowed: bool = msg_send![editor, shouldChangeTextInRange: paragraph, replacementString: std::ptr::null::<NSString>()];
                        if !allowed {
                            return Err("Изменение отклонено".into());
                        }
                        let value: *mut NSString = msg_send![editor, string];
                        let paragraph: NSRange =
                            msg_send![value, paragraphRangeForRange: selection];
                        let storage: *mut AnyObject = msg_send![editor, textStorage];
                        let _: () = msg_send![storage, addAttribute: &*font_key, value: font, range: paragraph];
                        if !inside {
                            let _: () = msg_send![storage, addAttribute: &*paragraph_key, value: style, range: paragraph];
                        }
                    }
                    let attributes: *mut AnyObject = msg_send![editor, typingAttributes];
                    let mutable: *mut AnyObject = msg_send![attributes, mutableCopy];
                    let _: () = msg_send![mutable, setObject: font, forKey: &*font_key];
                    if !inside {
                        let _: () = msg_send![mutable, setObject: style, forKey: &*paragraph_key];
                    }
                    let _: () = msg_send![editor, setTypingAttributes: mutable];
                    let _: () = msg_send![mutable, release];
                    let _: () = msg_send![editor, didChangeText];
                }
                Command::Bold | Command::Italic => {
                    let selection: NSRange = msg_send![editor, selectedRange];
                    if selection.length == 0 {
                        let key = NSString::from_str("NSFont");
                        let attributes: *mut AnyObject = msg_send![editor, typingAttributes];
                        let mutable: *mut AnyObject = msg_send![attributes, mutableCopy];
                        let mut font: *mut AnyObject = msg_send![attributes, objectForKey: &*key];
                        if font.is_null() {
                            font = msg_send![class!(NSFont), systemFontOfSize: 20.0f64];
                        }
                        let manager: *mut AnyObject =
                            msg_send![class!(NSFontManager), sharedFontManager];
                        let mask = if matches!(command, Command::Bold) {
                            2usize
                        } else {
                            1usize
                        };
                        let traits: usize = msg_send![manager, traitsOfFont: font];
                        let converted: *mut AnyObject = if traits & mask != 0 {
                            msg_send![manager, convertFont: font, toNotHaveTrait: mask]
                        } else {
                            msg_send![manager, convertFont: font, toHaveTrait: mask]
                        };
                        let _: () = msg_send![mutable, setObject: converted, forKey: &*key];
                        let _: () = msg_send![editor, setTypingAttributes: mutable];
                        let _: () = msg_send![mutable, release];
                        return Ok(());
                    }
                    let allowed: bool = msg_send![editor,shouldChangeTextInRange:selection, replacementString:std::ptr::null::<NSString>()];
                    if !allowed {
                        return Err("Изменение отклонено".into());
                    }
                    let storage: *mut AnyObject = msg_send![editor, textStorage];
                    let key = NSString::from_str("NSFont");
                    let manager: *mut AnyObject =
                        msg_send![class!(NSFontManager), sharedFontManager];
                    let trait_mask = if matches!(command, Command::Bold) {
                        2usize
                    } else {
                        1usize
                    };
                    // Mixed selection turns the style on; only a fully styled selection toggles off.
                    let end = selection.location + selection.length;
                    let mut probe = selection.location;
                    let mut remove = true;
                    while probe < end {
                        let mut effective = NSRange::new(0, 0);
                        let font: *mut AnyObject = msg_send![storage, attribute: &*key, atIndex: probe, effectiveRange: &mut effective];
                        let traits: usize = if font.is_null() {
                            0
                        } else {
                            msg_send![manager, traitsOfFont: font]
                        };
                        if traits & trait_mask == 0 {
                            remove = false;
                            break;
                        }
                        let next = (effective.location + effective.length).min(end);
                        if next <= probe {
                            remove = false;
                            break;
                        }
                        probe = next;
                    }
                    let mut index = selection.location;
                    let end = selection.location + selection.length;
                    while index < end {
                        let mut effective = NSRange::new(0, 0);
                        let mut font: *mut AnyObject = msg_send![storage,attribute:&*key, atIndex:index, effectiveRange:&mut effective];
                        if font.is_null() {
                            font = msg_send![class!(NSFont),systemFontOfSize:20.0f64];
                        }
                        let converted: *mut AnyObject = if remove {
                            msg_send![manager,convertFont:font, toNotHaveTrait:trait_mask]
                        } else {
                            msg_send![manager,convertFont:font, toHaveTrait:trait_mask]
                        };
                        let next = (effective.location + effective.length).min(end);
                        if next <= index {
                            break;
                        }
                        let range = NSRange::new(index, next - index);
                        let _: () =
                            msg_send![storage,addAttribute:&*key, value:converted, range:range];
                        index = next;
                    }
                    let _: () = msg_send![editor, didChangeText];
                    let _: () = msg_send![editor,setNeedsDisplay:true];
                }
                Command::Undo => {
                    let manager: *mut AnyObject = msg_send![editor, undoManager];
                    if !manager.is_null() {
                        let _: () = msg_send![manager, undo];
                    }
                }
                Command::Redo => {
                    let manager: *mut AnyObject = msg_send![editor, undoManager];
                    if !manager.is_null() {
                        let _: () = msg_send![manager, redo];
                    }
                }
                Command::Heading(level) => {
                    let size = match level {
                        1 => 30.0,
                        2 => 24.0,
                        _ => 20.0,
                    };
                    let selected: NSRange = msg_send![editor, selectedRange];
                    let value: *mut NSString = msg_send![editor, string];
                    let range: NSRange = msg_send![value,paragraphRangeForRange:selected];
                    let allowed: bool = msg_send![editor,shouldChangeTextInRange:range, replacementString:std::ptr::null::<NSString>()];
                    if !allowed {
                        return Err("Изменение отклонено".into());
                    }
                    let storage: *mut AnyObject = msg_send![editor, textStorage];
                    let manager: *mut AnyObject =
                        msg_send![class!(NSFontManager), sharedFontManager];
                    let key = NSString::from_str("NSFont");
                    if range.length == 0 {
                        let attributes: *mut AnyObject = msg_send![editor, typingAttributes];
                        let mutable: *mut AnyObject = msg_send![attributes, mutableCopy];
                        let mut font: *mut AnyObject = msg_send![attributes, objectForKey: &*key];
                        if font.is_null() {
                            font = msg_send![class!(NSFont), systemFontOfSize: 20.0f64];
                        }
                        let converted: *mut AnyObject =
                            msg_send![manager, convertFont: font, toSize: size];
                        let _: () = msg_send![mutable, setObject: converted, forKey: &*key];
                        let _: () = msg_send![editor, setTypingAttributes: mutable];
                        let _: () = msg_send![mutable, release];
                    }
                    let mut index = range.location;
                    let end = range.location + range.length;
                    while index < end {
                        let mut effective = NSRange::new(0, 0);
                        let mut font: *mut AnyObject = msg_send![storage,attribute:&*key, atIndex:index, effectiveRange:&mut effective];
                        if font.is_null() {
                            font = msg_send![class!(NSFont),systemFontOfSize:20.0f64];
                        }
                        let converted: *mut AnyObject =
                            msg_send![manager,convertFont:font, toSize:size];
                        let next = (effective.location + effective.length).min(end);
                        if next <= index {
                            break;
                        }
                        let _: () = msg_send![storage,addAttribute:&*key, value:converted, range:NSRange::new(index,next-index)];
                        index = next;
                    }
                    let _: () = msg_send![editor, didChangeText];
                }
                Command::Bullet | Command::Numbered => {
                    let value: *mut NSString = msg_send![editor, string];
                    let length: usize = msg_send![value, length];
                    let list: *mut AnyObject = msg_send![class!(NSTextList), alloc];
                    let marker = NSString::from_str(if matches!(command, Command::Bullet) {
                        "{disc}"
                    } else {
                        "{decimal}."
                    });
                    let list: *mut AnyObject =
                        msg_send![list,initWithMarkerFormat:&*marker, options:0usize];
                    let array: *mut AnyObject = msg_send![class!(NSArray),arrayWithObject:list];
                    let style: *mut AnyObject = msg_send![class!(NSMutableParagraphStyle), new];
                    let _: () = msg_send![style,setTextLists:array];
                    let _: () = msg_send![style, setHeadIndent: 28.0f64];
                    let _: () = msg_send![style, setFirstLineHeadIndent: 28.0f64];
                    if length == 0 {
                        *self.observer.ivars().pending_list.borrow_mut() = Retained::retain(style);
                    }
                    let selected: NSRange = msg_send![editor, selectedRange];
                    let value: *mut NSString = msg_send![editor, string];
                    let range: NSRange = msg_send![value,paragraphRangeForRange:selected];
                    let allowed: bool = msg_send![editor,shouldChangeTextInRange:range, replacementString:std::ptr::null::<NSString>()];
                    if !allowed {
                        let _: () = msg_send![style, release];
                        let _: () = msg_send![list, release];
                        return Err("Изменение отклонено".into());
                    }
                    let storage: *mut AnyObject = msg_send![editor, textStorage];
                    let key = NSString::from_str("NSParagraphStyle");
                    let _: () = msg_send![storage,addAttribute:&*key, value:style, range:range];
                    let _: () = msg_send![editor, didChangeText];
                    let typing: *mut AnyObject = msg_send![editor, typingAttributes];
                    let mutable: *mut AnyObject = msg_send![typing, mutableCopy];
                    let _: () = msg_send![mutable, setObject: style, forKey: &*key];
                    let _: () = msg_send![editor, setTypingAttributes: mutable];
                    let _: () = msg_send![mutable, release];
                    let _: () = msg_send![editor,setNeedsDisplay:true];
                    let _: () = msg_send![style, release];
                    let _: () = msg_send![list, release];
                }
            }
        }
        Ok(())
    }
    pub fn load(&mut self, document: &Document) -> Result<(), String> {
        self.observer.ivars().pending_list.borrow_mut().take();
        let mut document = document.to_editor()?;
        if document
            .blocks
            .iter()
            .any(|b| matches!(b.kind, Kind::Cell { .. }))
        {
            table::enable_layout(&self.editor);
        }
        // A final newline belongs to the last cell. Keep an insertion point outside it.
        if document
            .blocks
            .last()
            .is_some_and(|b| matches!(b.kind, Kind::Cell { .. }))
        {
            document.blocks.push(crate::editor::blocks::Block {
                kind: Kind::Paragraph,
                spans: vec![],
            });
        }
        let editor = &*self.editor;
        // SAFETY: validated document; all ranges count UTF-16 units as required by AppKit.
        unsafe {
            let value = NSString::from_str(&document.paragraph_text());
            let _: () = msg_send![editor,setString:&*value];
            let storage: *mut AnyObject = msg_send![editor, textStorage];
            let manager: *mut AnyObject = msg_send![class!(NSFontManager), sharedFontManager];
            let font_key = NSString::from_str("NSFont");
            let paragraph_key = NSString::from_str("NSParagraphStyle");
            let mut offset = 0;
            let total: usize = msg_send![storage, length];
            let empty_attributes: *mut AnyObject = msg_send![class!(NSDictionary), dictionary];
            let _: () =
                msg_send![storage,setAttributes:empty_attributes,range:NSRange::new(0,total)];
            let count = document.blocks.len();
            let mut active_list: Option<(Kind, Retained<AnyObject>)> = None;
            let mut active_table = None;
            let _: () = msg_send![storage, beginEditing];
            for (block_index, block) in document.blocks.into_iter().enumerate() {
                let start = offset;
                let size = match block.kind {
                    Kind::Heading1 => 30.0f64,
                    Kind::Heading2 => 24.0,
                    _ => 20.0,
                };
                let block_length = block
                    .spans
                    .iter()
                    .map(|span| span.text.encode_utf16().count())
                    .sum::<usize>();
                let attributed_length = block_length + usize::from(block_index + 1 < count);
                let base_font: *mut AnyObject = msg_send![class!(NSFont),systemFontOfSize:size];
                let paragraph_style = if let Kind::Cell {
                    row,
                    column,
                    columns,
                } = block.kind
                {
                    if row == 0 && column == 0 {
                        active_table = Some(table::new_table(columns));
                    }
                    table::style(active_table.as_ref().expect("validated table"), row, column)
                } else {
                    Retained::from_raw(msg_send![class!(NSMutableParagraphStyle), new])
                        .expect("paragraph style")
                };
                let attributes: *mut AnyObject = msg_send![class!(NSMutableDictionary), new];
                let _: () = msg_send![attributes,setObject:base_font,forKey:&*font_key];
                let _: () =
                    msg_send![attributes,setObject:&*paragraph_style,forKey:&*paragraph_key];
                let _: () = msg_send![storage,setAttributes:attributes,range:NSRange::new(start,attributed_length)];
                if block_index + 1 == count {
                    let _: () = msg_send![editor,setTypingAttributes:attributes];
                }
                let _: () = msg_send![attributes, release];
                for span in block.spans {
                    let length = span.text.encode_utf16().count();
                    let mut font: *mut AnyObject = msg_send![class!(NSFont),systemFontOfSize:size];
                    let traits = usize::from(span.marks.bold) * 2 + usize::from(span.marks.italic);
                    if traits != 0 {
                        font = msg_send![manager,convertFont:font, toHaveTrait:traits];
                    }
                    let _: () = msg_send![storage,addAttribute:&*font_key, value:font, range:NSRange::new(offset,length)];
                    offset += length;
                }
                if matches!(block.kind, Kind::Bullet | Kind::Numbered) {
                    if active_list
                        .as_ref()
                        .is_none_or(|(kind, _)| *kind != block.kind)
                    {
                        let list: *mut AnyObject = msg_send![class!(NSTextList), alloc];
                        let marker = NSString::from_str(if block.kind == Kind::Bullet {
                            "{disc}"
                        } else {
                            "{decimal}."
                        });
                        let list: *mut AnyObject =
                            msg_send![list, initWithMarkerFormat: &*marker, options: 0usize];
                        active_list = Some((
                            block.kind,
                            Retained::from_raw(list).ok_or("Не удалось создать список")?,
                        ));
                    }
                    let list = &*active_list.as_ref().expect("list initialized").1;
                    let array: *mut AnyObject = msg_send![class!(NSArray),arrayWithObject:list];
                    let style: *mut AnyObject = msg_send![class!(NSMutableParagraphStyle), new];
                    let _: () = msg_send![style,setTextLists:array];
                    let _: () = msg_send![style, setHeadIndent: 28.0f64];
                    let _: () = msg_send![style, setFirstLineHeadIndent: 28.0f64];
                    let _: () = msg_send![storage,addAttribute:&*paragraph_key, value:style, range:NSRange::new(start,attributed_length)];
                    if block_index + 1 == count {
                        let typing: *mut AnyObject = msg_send![editor, typingAttributes];
                        let mutable: *mut AnyObject = msg_send![typing, mutableCopy];
                        let _: () = msg_send![mutable,setObject:style,forKey:&*paragraph_key];
                        let _: () = msg_send![editor,setTypingAttributes:mutable];
                        let _: () = msg_send![mutable, release];
                    }
                    let _: () = msg_send![style, release];
                } else {
                    active_list = None;
                }
                offset += 1;
            }
            let _: () = msg_send![storage, endEditing];
            // The caret keeps the theme's foreground even after replacing all text.
            let foreground: *mut AnyObject = msg_send![editor, insertionPointColor];
            let _: () = msg_send![editor, setTextColor: foreground];
            let undo: *mut AnyObject = msg_send![editor, undoManager];
            if !undo.is_null() {
                let _: () = msg_send![undo, removeAllActions];
            }
        }
        self.observer.ivars().changed.set(false);
        Ok(())
    }
    pub fn document(&self) -> Result<Document, String> {
        let editor = &*self.editor;
        // SAFETY: effective attribute ranges come from this retained text storage.
        unsafe {
            let value: *mut NSString = msg_send![editor, string];
            let storage: *mut AnyObject = msg_send![editor, textStorage];
            let length: usize = msg_send![storage, length];
            let key = NSString::from_str("NSFont");
            let manager: *mut AnyObject = msg_send![class!(NSFontManager), sharedFontManager];
            let mut spans = Vec::new();
            let mut index = 0;
            while index < length {
                let mut range = NSRange::new(0, 0);
                let font: *mut AnyObject =
                    msg_send![storage,attribute:&*key, atIndex:index, effectiveRange:&mut range];
                let end = range.location.saturating_add(range.length).min(length);
                if end <= index {
                    return Err("Некорректный диапазон атрибутов TextKit".into());
                }
                // TextKit may return an effective range starting before the queried index.
                // Export only the unvisited suffix, never repeat preceding characters.
                range = NSRange::new(index, end - index);
                let substring: *mut NSString = msg_send![value,substringWithRange:range];
                let traits: usize = if font.is_null() {
                    0
                } else {
                    msg_send![manager,traitsOfFont:font]
                };
                spans.push(Span {
                    text: (*substring).to_string(),
                    marks: Marks {
                        bold: traits & 2 != 0,
                        italic: traits & 1 != 0,
                    },
                });
                index = end;
            }
            let mut blocks = BlockDocument::from_spans(spans);
            let paragraph_key = NSString::from_str("NSParagraphStyle");
            let mut offset = 0;
            for block in &mut blocks.blocks {
                {
                    let mut effective = NSRange::new(0, 0);
                    let typing: *mut AnyObject = if offset < length {
                        std::ptr::null_mut()
                    } else {
                        msg_send![editor, typingAttributes]
                    };
                    let font: *mut AnyObject = if offset < length {
                        msg_send![storage,attribute:&*key, atIndex:offset, effectiveRange:&mut effective]
                    } else {
                        msg_send![typing,objectForKey:&*key]
                    };
                    let size: f64 = if font.is_null() {
                        20.0
                    } else {
                        msg_send![font, pointSize]
                    };
                    block.kind = if size >= 29.0 {
                        Kind::Heading1
                    } else if size >= 23.0 {
                        Kind::Heading2
                    } else {
                        Kind::Paragraph
                    };
                    let style: *mut AnyObject = if offset < length {
                        msg_send![storage,attribute:&*paragraph_key, atIndex:offset, effectiveRange:&mut effective]
                    } else {
                        msg_send![typing,objectForKey:&*paragraph_key]
                    };
                    if offset < length
                        && let Some(kind) = style.as_ref().and_then(table::cell_kind)
                    {
                        block.kind = kind;
                    } else if !style.is_null() {
                        let lists: *mut AnyObject = msg_send![style, textLists];
                        let count: usize = msg_send![lists, count];
                        if count > 0 {
                            let list: *mut AnyObject = msg_send![lists,objectAtIndex:0usize];
                            let format: *mut NSString = msg_send![list, markerFormat];
                            block.kind = if (*format).to_string().contains("decimal") {
                                Kind::Numbered
                            } else {
                                Kind::Bullet
                            };
                        }
                    }
                }
                offset += block
                    .spans
                    .iter()
                    .map(|s| s.text.encode_utf16().count())
                    .sum::<usize>()
                    + 1;
            }
            Document::from_editor(&blocks)
        }
    }
}
impl Drop for RichTextView {
    fn drop(&mut self) {
        self.blur();
        // SAFETY: the main-thread marker prevents moving this owner to a worker.
        // Detach before releasing so the parent cannot retain a stale editor.
        unsafe {
            let center: *mut AnyObject = msg_send![class!(NSNotificationCenter), defaultCenter];
            let _: () = msg_send![center, removeObserver: &*self.observer];
            let _: () = msg_send![&*self.editor, setDelegate: std::ptr::null::<AnyObject>()];
            let _: () = msg_send![&*self.scroll, removeFromSuperview];
        }
    }
}

/// Restrict rich paste to self-contained RTF and plain text. HTML/RTFD/file URLs
/// never enter an AppKit importer, so external resources cannot be requested.
fn paste_into(editor: &AnyObject, pasteboard: &AnyObject) -> Result<(), String> {
    use crate::domain::rich_text::Block;
    let main = MainThreadMarker::new().ok_or("Вставка требует главный поток")?;
    // SAFETY: both objects are borrowed main-thread AppKit instances.
    unsafe {
        let editable: bool = msg_send![editor, isEditable];
        if !editable {
            return Err("Карточка открыта для просмотра".into());
        }
        let rtf_type = NSString::from_str("public.rtf");
        let data: *mut AnyObject = msg_send![pasteboard, dataForType: &*rtf_type];
        let self_contained = if data.is_null() {
            false
        } else {
            let length: usize = msg_send![data, length];
            let bytes: *const std::ffi::c_void = msg_send![data, bytes];
            // NSData owns this contiguous immutable byte range for the duration of the call.
            let bytes = if length == 0 {
                &[][..]
            } else {
                std::slice::from_raw_parts(bytes.cast::<u8>(), length)
            };
            ![
                b"\\field".as_slice(),
                b"\\object",
                b"\\objdata",
                b"\\file",
                b"\\pict",
                b"\\NeXTGraphic",
                b"\\html",
                b"\\fromhtml",
                b"\\bin",
            ]
            .iter()
            .any(|word| {
                bytes
                    .windows(word.len())
                    .any(|part| part.eq_ignore_ascii_case(word))
            })
        };
        let decoded = if !self_contained {
            None
        } else {
            let value: *mut AnyObject = msg_send![class!(NSAttributedString), alloc];
            let value: *mut AnyObject = msg_send![value, initWithRTF: data, documentAttributes: std::ptr::null_mut::<*mut AnyObject>()];
            Retained::from_raw(value)
        };
        let mut temporary = RichTextView::new(
            main,
            NSRect::new(Default::default(), NSSize::new(400., 300.)),
            &Document::default(),
            true,
        )?;
        let mut document = if let Some(decoded) = decoded {
            let storage: *mut AnyObject = msg_send![&*temporary.editor, textStorage];
            let _: () = msg_send![storage, setAttributedString: &*decoded];
            temporary.document()?
        } else {
            let plain_type = NSString::from_str("public.utf8-plain-text");
            let plain: *mut NSString = msg_send![pasteboard, stringForType: &*plain_type];
            if plain.is_null() {
                return Ok(());
            }
            Document::from_plain(&(*plain).to_string())
        };
        // Attachment placeholder characters are not description content.
        for block in &mut document.blocks {
            let paragraphs: Vec<_> = match block {
                Block::Paragraph { spans } | Block::Heading { spans, .. } => vec![spans],
                Block::List { items, .. } | Block::Table { cells: items, .. } => {
                    items.iter_mut().collect()
                }
            };
            for spans in paragraphs {
                for span in spans {
                    span.text = span.text.replace('\u{fffc}', "");
                }
            }
        }
        document.validate()?;
        // Paste into a cell as text, keeping its structural paragraph attributes.
        let selected: NSRange = msg_send![editor, selectedRange];
        let value: *mut NSString = msg_send![editor, string];
        let para: NSRange =
            msg_send![value, paragraphRangeForRange: NSRange::new(selected.location, 0)];
        if selected.location + selected.length < para.location + para.length
            && table::contains_cell(editor, selected)
        {
            let text = NSString::from_str(&document.plain().replace(['\r', '\n', '\u{2029}'], " "));
            let _: () = msg_send![editor, insertText: &*text, replacementRange: selected];
            return Ok(());
        }
        // Rebuild from the allowlisted Rust model; links, colors, attachments
        // and arbitrary font families are never inserted into the target.
        if document
            .blocks
            .iter()
            .any(|b| matches!(b, Block::Table { .. }))
        {
            table::enable_layout(editor);
        }
        let marked: bool = msg_send![editor, hasMarkedText];
        let range: NSRange = if marked {
            msg_send![editor, markedRange]
        } else {
            msg_send![editor, selectedRange]
        };
        // A pasted first cell must start a new paragraph. Otherwise TextKit
        // merges its style with the text before the caret and loses the grid.
        let prefix =
            matches!(document.blocks.first(), Some(Block::Table { .. })) && range.location > 0 && {
                let text: *mut NSString = msg_send![editor, string];
                let previous: u16 = msg_send![text, characterAtIndex: range.location - 1];
                previous != 10
            };
        if prefix {
            document
                .blocks
                .insert(0, Block::Paragraph { spans: Vec::new() });
        }
        temporary.load(&document)?;
        let foreground: *mut AnyObject = msg_send![editor, insertionPointColor];
        let _: () = msg_send![&*temporary.editor, setTextColor: foreground];
        let storage: *mut AnyObject = msg_send![&*temporary.editor, textStorage];
        if prefix {
            let target: *mut AnyObject = msg_send![editor, textStorage];
            let attrs: *mut AnyObject = msg_send![target, attributesAtIndex: range.location - 1, effectiveRange: std::ptr::null_mut::<NSRange>()];
            let _: () = msg_send![storage, setAttributes: attrs, range: NSRange::new(0, 1)];
        }
        let sanitized: *mut AnyObject = msg_send![storage, copy];
        let sanitized = Retained::from_raw(sanitized).ok_or("Не удалось подготовить вставку")?;
        drop(temporary);
        let plain: *mut NSString = msg_send![&*sanitized, string];
        let allowed: bool =
            msg_send![editor, shouldChangeTextInRange: range, replacementString: plain];
        if !allowed {
            return Err("Вставка отклонена редактором".into());
        }
        let storage: *mut AnyObject = msg_send![editor, textStorage];
        let _: () =
            msg_send![storage, replaceCharactersInRange: range, withAttributedString: &*sanitized];
        if marked {
            let _: () = msg_send![editor, unmarkText];
        }
        let length: usize = msg_send![&*sanitized, length];
        let _: () = msg_send![editor, setSelectedRange: NSRange::new(range.location + length, 0)];
        let _: () = msg_send![editor, didChangeText];
        let _: () =
            msg_send![editor, scrollRangeToVisible: NSRange::new(range.location + length, 0)];
    }
    Ok(())
}
// Markers are presentation only: they never become text characters or caret stops.
unsafe fn draw_list_markers(editor: &AnyObject) {
    // SAFETY: called only from drawRect with an active AppKit drawing context.
    unsafe {
        let window: *mut AnyObject = msg_send![editor, window];
        if window.is_null() {
            return;
        }
        let value: *mut NSString = msg_send![editor, string];
        let storage: *mut AnyObject = msg_send![editor, textStorage];
        let length: usize = msg_send![storage, length];
        let visible: NSRect = msg_send![editor, visibleRect];
        let origin: NSPoint = msg_send![editor, textContainerOrigin];
        let x = origin.x + 8.;
        let first: usize = msg_send![editor, characterIndexForInsertionAtPoint: NSPoint::new(x, visible.origin.y + 1.)];
        let last: usize = msg_send![editor, characterIndexForInsertionAtPoint: NSPoint::new(x, visible.origin.y + visible.size.height - 2.)];
        let key = NSString::from_str("NSParagraphStyle");
        let attributes: *mut AnyObject = msg_send![class!(NSMutableDictionary), new];
        let foreground: *mut AnyObject = msg_send![editor, insertionPointColor];
        let color: *mut AnyObject = msg_send![foreground, colorWithAlphaComponent: 0.84f64];
        let font: *mut AnyObject = msg_send![class!(NSFont), systemFontOfSize: 20.0f64];
        let _: () =
            msg_send![attributes, setObject: color, forKey: &*NSString::from_str("NSColor")];
        let _: () = msg_send![attributes, setObject: font, forKey: &*NSString::from_str("NSFont")];
        // Start at the first visible paragraph. AppKit supplies its list
        // number so scrolling does not walk the whole document on every draw.
        let start: NSRange =
            msg_send![value, paragraphRangeForRange: NSRange::new(first.min(length), 0)];
        let mut index = start.location;
        let mut previous = std::ptr::null_mut::<AnyObject>();
        let mut number = 0isize;
        while index <= length {
            if index == length && length > 0 {
                let last_char: u16 = msg_send![value, characterAtIndex: length - 1];
                if last_char != 10 {
                    break;
                }
            }
            let range: NSRange = msg_send![value, paragraphRangeForRange: NSRange::new(index, 0)];
            if range.location > last {
                break;
            }
            let style: *mut AnyObject = if index < length {
                msg_send![storage, attribute: &*key, atIndex: index, effectiveRange: std::ptr::null_mut::<NSRange>()]
            } else {
                let typing: *mut AnyObject = msg_send![editor, typingAttributes];
                msg_send![typing, objectForKey: &*key]
            };
            let lists: *mut AnyObject = if style.is_null() {
                std::ptr::null_mut()
            } else {
                msg_send![style, textLists]
            };
            let count: usize = if lists.is_null() {
                0
            } else {
                msg_send![lists, count]
            };
            if count > 0 {
                let list: *mut AnyObject = msg_send![lists, objectAtIndex: 0usize];
                number = if list == previous {
                    number + 1
                } else if index == start.location && index > 0 && index < length {
                    let ordinal: isize =
                        msg_send![storage, itemNumberInTextList: list, atIndex: index];
                    ordinal.max(1)
                } else {
                    1
                };
                previous = list;
                if range.location + range.length >= first && range.location <= last {
                    let rect: NSRect = msg_send![editor, firstRectForCharacterRange: NSRange::new(index, usize::from(index < length)), actualRange: std::ptr::null_mut::<NSRange>()];
                    let base: NSRect = msg_send![window, convertRectFromScreen: rect];
                    let local: NSRect = msg_send![editor, convertRect: base, fromView: std::ptr::null::<AnyObject>()];
                    let marker: *mut NSString = msg_send![list, markerForItemNumber: number];
                    let _: () = msg_send![marker, drawAtPoint: NSPoint::new((local.origin.x - 26.).max(2.), local.origin.y), withAttributes: attributes];
                }
            } else {
                previous = std::ptr::null_mut();
                number = 0;
            }
            let next = range.location.saturating_add(range.length);
            if next <= index {
                break;
            }
            index = next;
        }
        let _: () = msg_send![attributes, release];
    }
}
fn clipboard_editor_class() -> &'static objc2::runtime::AnyClass {
    use objc2::runtime::{AnyClass, ClassBuilder, Sel};
    use std::sync::OnceLock;
    unsafe extern "C" fn paste(editor: *mut AnyObject, _selector: Sel, _sender: *mut AnyObject) {
        // Never unwind through AppKit's Objective-C dispatch boundary.
        let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| unsafe {
            let board: *mut AnyObject = msg_send![class!(NSPasteboard), generalPasteboard];
            if !board.is_null() {
                let _ = paste_into(&*editor, &*board);
            }
        }));
    }
    unsafe extern "C" fn draw(editor: *mut AnyObject, _selector: Sel, rect: NSRect) {
        let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| unsafe {
            let _: () = msg_send![class!(NSGraphicsContext), saveGraphicsState];
            let _: () = msg_send![super(&*editor, class!(NSTextView)), drawRect: rect];
            let _: () = msg_send![class!(NSGraphicsContext), restoreGraphicsState];
            draw_list_markers(&*editor);
        }));
    }
    unsafe extern "C" fn become_responder(
        editor: *mut AnyObject,
        _selector: Sel,
    ) -> objc2::runtime::Bool {
        // SAFETY: AppKit calls responder methods on the main thread.
        unsafe {
            let accepted: objc2::runtime::Bool =
                msg_send![super(&*editor, class!(NSTextView)), becomeFirstResponder];
            if accepted.as_bool()
                && let Some(main) = MainThreadMarker::new()
            {
                super::macos::native_edit_shortcuts(main, true);
            }
            accepted
        }
    }
    unsafe extern "C" fn resign(editor: *mut AnyObject, _selector: Sel) -> objc2::runtime::Bool {
        // SAFETY: AppKit calls responder methods on the main thread.
        unsafe {
            let accepted: objc2::runtime::Bool =
                msg_send![super(&*editor, class!(NSTextView)), resignFirstResponder];
            if accepted.as_bool()
                && let Some(main) = MainThreadMarker::new()
            {
                super::macos::native_edit_shortcuts(main, false);
            }
            accepted
        }
    }
    static CLASS: OnceLock<&'static AnyClass> = OnceLock::new();
    CLASS.get_or_init(|| {
        let mut builder = ClassBuilder::new(c"DreamListClipboardTextView", class!(NSTextView))
            .expect("unique editor class");
        // SAFETY: these overrides match NSTextView action method signatures.
        unsafe {
            builder.add_method(
                sel!(becomeFirstResponder),
                become_responder
                    as unsafe extern "C" fn(*mut AnyObject, Sel) -> objc2::runtime::Bool,
            );
            builder.add_method(
                sel!(resignFirstResponder),
                resign as unsafe extern "C" fn(*mut AnyObject, Sel) -> objc2::runtime::Bool,
            );
            builder.add_method(
                sel!(drawRect:),
                draw as unsafe extern "C" fn(*mut AnyObject, Sel, NSRect),
            );
            builder.add_method(
                sel!(paste:),
                paste as unsafe extern "C" fn(*mut AnyObject, Sel, *mut AnyObject),
            );
            builder.add_method(
                sel!(pasteAsRichText:),
                paste as unsafe extern "C" fn(*mut AnyObject, Sel, *mut AnyObject),
            );
        }
        builder.register()
    })
}

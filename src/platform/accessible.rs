//! AppKit accessibility proxies for the painted iced controls.
use iced::futures::channel::mpsc::{UnboundedReceiver, UnboundedSender, unbounded};
use objc2::{
    DefinedClass, MainThreadMarker, MainThreadOnly, class, define_class, msg_send, rc::Retained,
    runtime::AnyObject,
};
use objc2_app_kit::NSAccessibilityElement;
use objc2_foundation::{NSArray, NSPoint, NSRect, NSSize, NSString};
use std::{
    cell::RefCell,
    collections::HashMap,
    sync::{Mutex, OnceLock},
};

#[derive(Debug, Clone, PartialEq)]
pub struct Node {
    pub id: String,
    pub label: String,
    pub bounds: iced::Rectangle,
    pub enabled: bool,
}

static EVENTS: OnceLock<Mutex<Option<UnboundedSender<String>>>> = OnceLock::new();
pub fn stream() -> UnboundedReceiver<String> {
    let (sender, receiver) = unbounded();
    if let Ok(mut slot) = EVENTS.get_or_init(Default::default).lock() {
        *slot = Some(sender);
    }
    receiver
}

struct ButtonState {
    id: String,
    enabled: bool,
}
define_class!(
    // SAFETY: accessibility requests are delivered on AppKit's main thread.
    #[unsafe(super = NSAccessibilityElement)]
    #[thread_kind = MainThreadOnly]
    #[ivars = RefCell<ButtonState>]
    struct DreamListAXButton;
    impl DreamListAXButton {
        #[unsafe(method(accessibilityPerformPress))]
        fn press(&self) -> bool {
            let state = self.ivars().borrow();
            state.enabled && EVENTS.get().and_then(|slot| slot.lock().ok())
                .and_then(|slot| slot.as_ref().map(|sender| sender.unbounded_send(state.id.clone()).is_ok()))
                .unwrap_or(false)
        }
    }
);

struct Tree {
    group: Retained<AnyObject>,
    nodes: HashMap<String, Retained<DreamListAXButton>>,
    layout: Vec<Node>,
}
thread_local! { static TREE: RefCell<Option<Tree>> = const { RefCell::new(None) }; }

pub fn sync(parent: &AnyObject, layout: Vec<Node>) {
    let main = MainThreadMarker::new().expect("window thread");
    TREE.with(|slot| {
        let mut slot = slot.borrow_mut();
        // SAFETY: native views and proxy elements are created and updated on the window thread.
        unsafe {
            let tree = slot.get_or_insert_with(|| {
                let group: Retained<AnyObject> = msg_send![class!(NSView), new];
                let role = NSString::from_str("AXGroup");
                let label = NSString::from_str("DreamList");
                let _: () = msg_send![&*group, setAccessibilityElement: true];
                let _: () = msg_send![&*group, setAccessibilityRole: &*role];
                let _: () = msg_send![&*group, setAccessibilityLabel: &*label];
                let _: () = msg_send![parent, addSubview: &*group];
                Tree {
                    group,
                    nodes: HashMap::new(),
                    layout: Vec::new(),
                }
            });
            if tree.layout == layout {
                return;
            }
            let flipped: bool = msg_send![parent, isFlipped];
            let bounds: NSRect = msg_send![parent, bounds];
            let role = NSString::from_str("AXButton");
            let mut nodes = HashMap::with_capacity(layout.len());
            let mut ordered = Vec::with_capacity(layout.len());
            for node in &layout {
                let button = tree.nodes.remove(&node.id).unwrap_or_else(|| {
                    let button =
                        DreamListAXButton::alloc(main).set_ivars(RefCell::new(ButtonState {
                            id: node.id.clone(),
                            enabled: node.enabled,
                        }));
                    let button: Retained<DreamListAXButton> = msg_send![super(button), init];
                    let _: () = msg_send![&*button, setAccessibilityElement: true];
                    let _: () = msg_send![&*button, setAccessibilityRole: &*role];
                    let _: () = msg_send![&*button, setAccessibilityParent: &*tree.group];
                    button
                });
                button.ivars().borrow_mut().enabled = node.enabled;
                let label = NSString::from_str(&node.label);
                let rect = node.bounds;
                let y = if flipped {
                    f64::from(rect.y)
                } else {
                    bounds.size.height - f64::from(rect.y + rect.height)
                };
                let frame = NSRect::new(
                    NSPoint::new(f64::from(rect.x), y),
                    NSSize::new(f64::from(rect.width), f64::from(rect.height)),
                );
                let _: () = msg_send![&*button, setAccessibilityLabel: &*label];
                let _: () = msg_send![&*button, setAccessibilityEnabled: node.enabled];
                button.setAccessibilityFrameInParentSpace(frame);
                ordered.push(button.clone());
                nodes.insert(node.id.clone(), button);
            }
            let children = NSArray::from_retained_slice(&ordered);
            let _: () = msg_send![&*tree.group, setAccessibilityChildren: &*children];
            tree.nodes = nodes;
            tree.layout = layout;
        }
    });
}

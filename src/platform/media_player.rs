//! One main-thread-owned AVPlayerView; closing a gallery stops playback and releases the item.
use objc2::{MainThreadMarker, class, msg_send, rc::Retained, runtime::AnyObject};
use objc2_foundation::{NSPoint, NSRect, NSSize};
use std::{
    cell::RefCell,
    path::{Path, PathBuf},
};
#[link(name = "AVKit", kind = "framework")]
unsafe extern "C" {}
struct Player {
    view: Retained<AnyObject>,
    player: Retained<AnyObject>,
    path: PathBuf,
    generation: u64,
    _main: MainThreadMarker,
}
impl Drop for Player {
    fn drop(&mut self) {
        // SAFETY: this owner is !Send, and all retained objects are main-thread AppKit objects.
        unsafe {
            let _: () = msg_send![&*self.player, pause];
            let _: () = msg_send![&*self.player, cancelPendingPrerolls];
            let item: *mut AnyObject = msg_send![&*self.player, currentItem];
            if !item.is_null() {
                let asset: *mut AnyObject = msg_send![item, asset];
                if !asset.is_null() {
                    let _: () = msg_send![asset, cancelLoading];
                }
            }
            let _: () = msg_send![&*self.player, replaceCurrentItemWithPlayerItem: std::ptr::null::<AnyObject>()];
            let _: () = msg_send![&*self.view, setPlayer: std::ptr::null::<AnyObject>()];
            let _: () = msg_send![&*self.view, removeFromSuperview];
        }
    }
}
thread_local! { static PLAYER: RefCell<Option<Player>> = const { RefCell::new(None) }; }
pub fn close() {
    PLAYER.with(|player| {
        player.borrow_mut().take();
    });
}
pub fn active() -> bool {
    PLAYER.with(|player| player.borrow().is_some())
}
pub fn sync(
    parent: &AnyObject,
    generation: u64,
    path: &Path,
    rect: iced::Rectangle,
) -> Result<(), String> {
    let main = MainThreadMarker::new().ok_or("Плеер требует главный поток")?;
    // SAFETY: the parent is borrowed from iced's live NSView on the window thread.
    unsafe {
        let flipped: bool = msg_send![parent, isFlipped];
        let bounds: NSRect = msg_send![parent, bounds];
        let y = if flipped {
            rect.y as f64
        } else {
            bounds.size.height - (rect.y + rect.height) as f64
        };
        let frame = NSRect::new(
            NSPoint::new(rect.x as f64, y),
            NSSize::new(rect.width as f64, rect.height as f64),
        );
        PLAYER.with(|slot| {
            let mut slot = slot.borrow_mut();
            if slot
                .as_ref()
                .is_none_or(|player| player.generation != generation || player.path != path)
            {
                slot.take();
                let view: *mut AnyObject = msg_send![class!(AVPlayerView), alloc];
                let view: *mut AnyObject = msg_send![view, initWithFrame: frame];
                let view = Retained::from_raw(view).ok_or("Не удалось открыть видеоплеер")?;
                let asset = super::media_probe::mp4_asset(path);
                let item: *mut AnyObject =
                    msg_send![class!(AVPlayerItem), playerItemWithAsset: asset];
                let player: *mut AnyObject = msg_send![class!(AVPlayer), alloc];
                let player: *mut AnyObject = msg_send![player, initWithPlayerItem: item];
                let player = Retained::from_raw(player).ok_or("Не удалось загрузить видео")?;
                let _: () = msg_send![&*view, setPlayer: &*player];
                let _: () = msg_send![&*view, setControlsStyle: 1isize];
                let _: () = msg_send![&*view, setShowsFullScreenToggleButton: false];
                let _: () = msg_send![parent, addSubview: &*view];
                *slot = Some(Player {
                    view,
                    player,
                    path: path.to_owned(),
                    generation,
                    _main: main,
                });
            }
            let view = &*slot.as_ref().expect("mounted player").view;
            let _: () = msg_send![view, setFrame: frame];
            Ok(())
        })
    }
}

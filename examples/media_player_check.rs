//! Main-thread AVKit ownership probe. Never opens a visible window or starts playback.
use objc2::{class, msg_send, runtime::AnyObject};
use objc2_foundation::{NSPoint, NSRect, NSSize};
fn main() {
    let path = std::path::PathBuf::from(std::env::args().nth(1).expect("MP4 fixture"));
    let root = tempfile::tempdir().unwrap();
    let mut job = dreamlist::app::import_staging::ImportJob::new(root.path(), 0, 1).unwrap();
    let prepared = job
        .copy_source(&path, &std::sync::atomic::AtomicBool::new(false), |_, _| {})
        .unwrap();
    let path = prepared.path.clone();
    unsafe {
        let pool: *mut AnyObject = msg_send![class!(NSAutoreleasePool), new];
        let _: *mut AnyObject = msg_send![class!(NSApplication), sharedApplication];
        let window: *mut AnyObject = msg_send![class!(NSWindow), alloc];
        let window: *mut AnyObject = msg_send![window, initWithContentRect: NSRect::new(NSPoint::new(0., 0.), NSSize::new(600., 400.)), styleMask: 3usize, backing: 2usize, defer: false];
        let parent: *mut AnyObject = msg_send![window, contentView];
        for generation in 0..50 {
            dreamlist::platform::media_player::sync(
                &*parent,
                generation,
                &path,
                iced::Rectangle::new(iced::Point::new(10., 20.), iced::Size::new(400., 300.)),
            )
            .unwrap();
            assert!(dreamlist::platform::media_player::active());
            let views: *mut AnyObject = msg_send![parent, subviews];
            let count: usize = msg_send![views, count];
            assert_eq!(count, 1);
            let view: *mut AnyObject = msg_send![views, objectAtIndex: 0usize];
            let player: *mut AnyObject = msg_send![view, player];
            let item: *mut AnyObject = msg_send![player, currentItem];
            let asset: *mut AnyObject = msg_send![item, asset];
            let playable: bool = msg_send![asset, isPlayable];
            assert!(playable, "staged MP4 without suffix is playable");
            let rate: f32 = msg_send![player, rate];
            assert_eq!(rate, 0., "no autoplay");
            dreamlist::platform::media_player::sync(
                &*parent,
                generation,
                &path,
                iced::Rectangle::new(iced::Point::new(0., 0.), iced::Size::new(200., 100.)),
            )
            .unwrap();
            let resized: *mut AnyObject = msg_send![views, objectAtIndex: 0usize];
            assert_eq!(view, resized, "resize reuses the player");
            dreamlist::platform::media_player::close();
            dreamlist::platform::media_player::close();
            assert!(!dreamlist::platform::media_player::active());
            let remaining: *mut AnyObject = msg_send![parent, subviews];
            let count: usize = msg_send![remaining, count];
            assert_eq!(count, 0, "close detaches the native view");
        }
        let _: () = msg_send![window, release];
        let _: () = msg_send![pool, drain];
    }
    println!("50 mount/resize/close cycles: single paused player, reuse, idempotent detach passed");
}

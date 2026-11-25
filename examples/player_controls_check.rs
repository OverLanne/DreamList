//! Muted AVKit transport check on a hidden window; does not test clicks or audible output.
use objc2::{Encode, Encoding, RefEncode, class, msg_send, runtime::AnyObject};
use objc2_foundation::{NSPoint, NSRect, NSSize};
use std::time::{Duration, Instant};
#[repr(C)]
#[derive(Clone, Copy)]
struct Time {
    value: i64,
    scale: i32,
    flags: u32,
    epoch: i64,
}
unsafe impl Encode for Time {
    const ENCODING: Encoding = Encoding::Struct(
        "?",
        &[
            <i64 as Encode>::ENCODING,
            <i32 as Encode>::ENCODING,
            <u32 as Encode>::ENCODING,
            <i64 as Encode>::ENCODING,
        ],
    );
}
unsafe impl RefEncode for Time {
    const ENCODING_REF: Encoding = Encoding::Pointer(&Self::ENCODING);
}
impl Time {
    fn seconds(self) -> f64 {
        assert!(self.flags & 1 != 0 && self.scale > 0);
        self.value as f64 / self.scale as f64
    }
}
fn wait_until(mut condition: impl FnMut() -> bool, seconds: f64) {
    let deadline = Instant::now() + Duration::from_secs_f64(seconds);
    while !condition() {
        assert!(Instant::now() < deadline, "native transport timeout");
        unsafe {
            let run_loop: *mut AnyObject = msg_send![class!(NSRunLoop), currentRunLoop];
            let date: *mut AnyObject =
                msg_send![class!(NSDate), dateWithTimeIntervalSinceNow: 0.02f64];
            let _: () = msg_send![run_loop, runUntilDate: date];
        }
    }
}
fn main() {
    let path = std::path::PathBuf::from(std::env::args().nth(1).expect("generated H.264/AAC MP4"));
    let root = tempfile::tempdir().unwrap();
    let mut job = dreamlist::app::import_staging::ImportJob::new(root.path(), 0, 1).unwrap();
    let path = job
        .copy_source(&path, &std::sync::atomic::AtomicBool::new(false), |_, _| {})
        .unwrap()
        .path
        .clone();
    unsafe {
        let pool: *mut AnyObject = msg_send![class!(NSAutoreleasePool), new];
        let _: *mut AnyObject = msg_send![class!(NSApplication), sharedApplication];
        let window: *mut AnyObject = msg_send![class!(NSWindow), alloc];
        let window: *mut AnyObject = msg_send![window, initWithContentRect: NSRect::new(NSPoint::new(0.,0.),NSSize::new(640.,400.)), styleMask: 3usize, backing: 2usize, defer: false];
        let parent: *mut AnyObject = msg_send![window, contentView];
        dreamlist::platform::media_player::sync(
            &*parent,
            1,
            &path,
            iced::Rectangle::with_size(iced::Size::new(640., 400.)),
        )
        .unwrap();
        let views: *mut AnyObject = msg_send![parent, subviews];
        let view: *mut AnyObject = msg_send![views, objectAtIndex: 0usize];
        let player: *mut AnyObject = msg_send![view, player];
        let _: () = msg_send![player, setMuted: true];
        let _: () = msg_send![player, setVolume: 0.37f32];
        let item: *mut AnyObject = msg_send![player, currentItem];
        wait_until(
            || {
                let status: isize = msg_send![item, status];
                assert_ne!(status, 2, "player item failed");
                status == 1
            },
            10.,
        );
        let duration: Time = msg_send![item, duration];
        assert!((2.9..=3.2).contains(&duration.seconds()));
        let volume: f32 = msg_send![player, volume];
        assert!((volume - 0.37).abs() < 0.001);
        let _: () = msg_send![player, play];
        wait_until(
            || {
                let time: Time = msg_send![player, currentTime];
                time.seconds() >= 0.15
            },
            5.,
        );
        let _: () = msg_send![player, pause];
        let before: Time = msg_send![player, currentTime];
        let start = Instant::now();
        wait_until(|| start.elapsed() >= Duration::from_millis(100), 1.);
        let after: Time = msg_send![player, currentTime];
        assert!((after.seconds() - before.seconds()).abs() < 0.05);
        let target = Time {
            value: 900,
            scale: 600,
            flags: 1,
            epoch: 0,
        };
        let zero = Time { value: 0, ..target };
        let _: () =
            msg_send![player, seekToTime: target, toleranceBefore: zero, toleranceAfter: zero];
        wait_until(
            || {
                let time: Time = msg_send![player, currentTime];
                (time.seconds() - 1.5).abs() < 0.05
            },
            5.,
        );
        let end = Time {
            value: 1680,
            ..target
        };
        let _: () = msg_send![player, seekToTime: end, toleranceBefore: zero, toleranceAfter: zero];
        wait_until(
            || {
                let time: Time = msg_send![player, currentTime];
                time.seconds() >= 2.75
            },
            5.,
        );
        let _: () = msg_send![player, play];
        wait_until(
            || {
                let time: Time = msg_send![player, currentTime];
                let rate: f32 = msg_send![player, rate];
                time.seconds() >= 2.95 && rate == 0.
            },
            5.,
        );
        dreamlist::platform::media_player::close();
        assert!(!dreamlist::platform::media_player::active());
        let _: () = msg_send![window, release];
        let _: () = msg_send![pool, drain];
    }
    println!(
        "PASS muted native transport: readiness, duration, play/pause clock, exact seek, volume property, end stop and close"
    );
}

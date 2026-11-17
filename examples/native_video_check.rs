//! Checks audio decoding/timestamps and native view ownership without a visible window.
#[cfg(target_os = "macos")]
mod check {
    use objc2::{MainThreadMarker, class, msg_send, runtime::AnyObject};
    use objc2_foundation::{NSPoint, NSRect, NSSize, NSString};
    use std::ffi::c_void;
    #[repr(C)]
    struct SampleBuffer {
        _opaque: [u8; 0],
    }
    // SAFETY: matches CoreMedia's opaqueCMSampleBuffer pointer encoding.
    unsafe impl objc2::RefEncode for SampleBuffer {
        const ENCODING_REF: objc2::Encoding =
            objc2::Encoding::Pointer(&objc2::Encoding::Struct("opaqueCMSampleBuffer", &[]));
    }
    #[repr(C)]
    #[derive(Clone, Copy)]
    struct Time {
        value: i64,
        scale: i32,
        flags: u32,
        epoch: i64,
    }
    impl Time {
        fn seconds(self) -> f64 {
            assert!(
                self.flags & 1 != 0 && self.scale > 0,
                "invalid time: value={}, scale={}, flags={}",
                self.value,
                self.scale,
                self.flags
            );
            self.value as f64 / self.scale as f64
        }
    }
    #[link(name = "AppKit", kind = "framework")]
    unsafe extern "C" {}
    #[link(name = "AVKit", kind = "framework")]
    unsafe extern "C" {}
    #[link(name = "AVFoundation", kind = "framework")]
    unsafe extern "C" {}
    #[link(name = "CoreFoundation", kind = "framework")]
    unsafe extern "C" {
        fn CFRelease(object: *const c_void);
    }
    #[link(name = "CoreMedia", kind = "framework")]
    unsafe extern "C" {
        fn CMSampleBufferGetPresentationTimeStamp(sample: *const c_void) -> Time;
        fn CMSampleBufferGetNumSamples(sample: *const c_void) -> isize;
        fn CMSampleBufferGetDuration(sample: *const c_void) -> Time;
        fn CMSampleBufferGetDataBuffer(sample: *const c_void) -> *const c_void;
        fn CMBlockBufferGetDataLength(buffer: *const c_void) -> usize;
        fn CMBlockBufferCopyDataBytes(
            buffer: *const c_void,
            offset: usize,
            length: usize,
            destination: *mut c_void,
        ) -> i32;
    }
    pub fn run() {
        let _main = MainThreadMarker::new().expect("main thread");
        let path = std::env::args()
            .nth(1)
            .expect("Pass generated H.264/AAC fixture path");
        assert!(std::path::Path::new(&path).is_file());
        // SAFETY: all AppKit messages execute on the main thread. Ownership is
        // balanced per iteration; CoreMedia copy results are released explicitly.
        unsafe {
            let pool: *mut AnyObject = msg_send![class!(NSAutoreleasePool), new];
            let _: *mut AnyObject = msg_send![class!(NSApplication), sharedApplication];
            let name = NSString::from_str(&path);
            let url: *mut AnyObject = msg_send![class!(NSURL),fileURLWithPath:&*name];
            let asset: *mut AnyObject = msg_send![class!(AVURLAsset),URLAssetWithURL:url, options:std::ptr::null::<AnyObject>()];
            let mut endpoints = vec![];
            for kind in ["soun", "vide"] {
                let kind_string = NSString::from_str(kind);
                let tracks: *mut AnyObject = msg_send![asset,tracksWithMediaType:&*kind_string];
                let count: usize = msg_send![tracks, count];
                assert_eq!(count, 1);
                let track: *mut AnyObject = msg_send![tracks,objectAtIndex:0usize];
                let reader: *mut AnyObject = msg_send![class!(AVAssetReader), alloc];
                let mut error: *mut AnyObject = std::ptr::null_mut();
                let reader: *mut AnyObject = msg_send![reader,initWithAsset:asset,error:&mut error];
                assert!(!reader.is_null() && error.is_null());
                let settings: *mut AnyObject = if kind == "soun" {
                    let key = NSString::from_str("AVFormatIDKey");
                    let value: *mut AnyObject =
                        msg_send![class!(NSNumber),numberWithUnsignedInt:0x6c70636du32];
                    msg_send![class!(NSDictionary),dictionaryWithObject:value,forKey:&*key]
                } else {
                    std::ptr::null_mut()
                };
                let output: *mut AnyObject = msg_send![class!(AVAssetReaderTrackOutput), alloc];
                let output: *mut AnyObject =
                    msg_send![output,initWithTrack:track,outputSettings:settings];
                let _: () = msg_send![reader,addOutput:output];
                let started: bool = msg_send![reader, startReading];
                assert!(started);
                let mut first = f64::INFINITY;
                let mut end: f64 = 0.;
                let mut samples = 0;
                let mut audio_nonzero = false;
                loop {
                    let sample: *const SampleBuffer = msg_send![output, copyNextSampleBuffer];
                    let sample = sample.cast::<c_void>();
                    if sample.is_null() {
                        break;
                    }
                    if CMSampleBufferGetNumSamples(sample) == 0 {
                        CFRelease(sample);
                        continue;
                    }
                    let start = CMSampleBufferGetPresentationTimeStamp(sample).seconds();
                    let duration = CMSampleBufferGetDuration(sample);
                    first = first.min(start);
                    end = end.max(
                        start
                            + if duration.flags & 1 != 0 && duration.scale > 0 {
                                duration.seconds()
                            } else {
                                0.
                            },
                    );
                    if kind == "soun" {
                        let data = CMSampleBufferGetDataBuffer(sample);
                        assert!(!data.is_null());
                        let length = CMBlockBufferGetDataLength(data);
                        let mut bytes = vec![0u8; length];
                        assert_eq!(
                            CMBlockBufferCopyDataBytes(data, 0, length, bytes.as_mut_ptr().cast()),
                            0
                        );
                        audio_nonzero |= bytes.iter().any(|b| *b != 0);
                    }
                    samples += 1;
                    CFRelease(sample);
                }
                let status: isize = msg_send![reader, status];
                assert_eq!(status, 2, "reader must complete");
                assert!(samples > 0);
                if kind == "soun" {
                    assert!(audio_nonzero, "PCM must contain audible signal");
                }
                endpoints.push((first, end));
                let _: () = msg_send![output, release];
                let _: () = msg_send![reader, release];
            }
            assert!((endpoints[0].0 - endpoints[1].0).abs() < 0.05);
            assert!((endpoints[0].1 - endpoints[1].1).abs() < 0.1);
            let weak: *mut AnyObject = msg_send![class!(NSHashTable), weakObjectsHashTable];
            let _: *mut AnyObject = msg_send![weak, retain];
            for _ in 0..50 {
                let iteration: *mut AnyObject = msg_send![class!(NSAutoreleasePool), new];
                let parent: *mut AnyObject = msg_send![class!(NSView), new];
                let view: *mut AnyObject = msg_send![class!(AVPlayerView), alloc];
                let view: *mut AnyObject = msg_send![view,initWithFrame:NSRect::new(NSPoint::new(0.,0.),NSSize::new(320.,240.))];
                let player: *mut AnyObject = msg_send![class!(AVPlayer),playerWithURL:url];
                let _: () = msg_send![view,setPlayer:player];
                let _: () = msg_send![parent,addSubview:view];
                let _: () = msg_send![weak,addObject:view];
                let _: () = msg_send![view, release];
                let _: () = msg_send![player, pause];
                let _: () = msg_send![view,setPlayer:std::ptr::null::<AnyObject>()];
                let _: () = msg_send![view, removeFromSuperview];
                let _: () = msg_send![parent, release];
                let _: () = msg_send![iteration, drain];
                let alive: *mut AnyObject = msg_send![weak, allObjects];
                let count: usize = msg_send![alive, count];
                assert_eq!(count, 0, "player view must be released");
            }
            let _: () = msg_send![weak, release];
            let _: () = msg_send![pool, drain];
        }
        println!(
            "PASS: decoded nonzero PCM, aligned A/V timestamps, 50 player-view teardown cycles"
        );
    }
}
fn main() {
    #[cfg(target_os = "macos")]
    check::run();
}

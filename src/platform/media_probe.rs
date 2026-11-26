//! AVFoundation metadata and poster decoding on the import worker.
use objc2::{Encode, Encoding, RefEncode, class, msg_send, rc::Retained, runtime::AnyObject};
use objc2_foundation::NSString;
use std::{ffi::c_void, path::Path};
#[link(name = "AVFoundation", kind = "framework")]
unsafe extern "C" {
    static AVURLAssetOutOfBandMIMETypeKey: *const NSString;
}
#[link(name = "CoreFoundation", kind = "framework")]
unsafe extern "C" {
    fn CFRelease(value: *const c_void);
}
#[link(name = "AppKit", kind = "framework")]
unsafe extern "C" {}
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
#[repr(C)]
struct CGImage {
    _opaque: [u8; 0],
}
unsafe impl RefEncode for CGImage {
    const ENCODING_REF: Encoding = Encoding::Pointer(&Encoding::Struct("CGImage", &[]));
}
#[repr(C)]
#[derive(Clone, Copy)]
struct Affine {
    a: f64,
    b: f64,
    c: f64,
    d: f64,
    tx: f64,
    ty: f64,
}
unsafe impl Encode for Affine {
    const ENCODING: Encoding =
        Encoding::Struct("CGAffineTransform", &[<f64 as Encode>::ENCODING; 6]);
}
struct ImageOwner(*const CGImage);
impl Drop for ImageOwner {
    fn drop(&mut self) {
        unsafe {
            CFRelease(self.0.cast());
        }
    }
}
pub struct VideoInfo {
    pub width: u32,
    pub height: u32,
    pub duration_ms: u64,
    pub poster: Option<Vec<u8>>,
}
/// Content has already passed the MP4 signature check; staging names have no suffix.
/// Caller supplies an autorelease pool and retains the asset if it escapes that pool.
pub(super) unsafe fn mp4_asset(path: &Path) -> *mut AnyObject {
    unsafe {
        let name = NSString::from_str(&path.to_string_lossy());
        let url: *mut AnyObject = msg_send![class!(NSURL), fileURLWithPath: &*name];
        let options: *mut AnyObject = msg_send![class!(NSDictionary), dictionaryWithObject: &*NSString::from_str("video/mp4"), forKey: AVURLAssetOutOfBandMIMETypeKey];
        msg_send![class!(AVURLAsset), URLAssetWithURL: url, options: options]
    }
}
pub fn video(path: &Path) -> Result<VideoInfo, String> {
    inspect(path, true)
}

pub fn validate_video(path: &Path) -> Result<(), String> {
    inspect(path, false).map(|_| ())
}

fn inspect(path: &Path, with_poster: bool) -> Result<VideoInfo, String> {
    // SAFETY: worker owns its autorelease pool; AVFoundation decoding is off the UI thread.
    unsafe {
        let pool: *mut AnyObject = msg_send![class!(NSAutoreleasePool), new];
        let result = (|| -> Result<VideoInfo, String> {
            let asset = mp4_asset(path);
            let playable: bool = msg_send![asset, isPlayable];
            let tracks: *mut AnyObject =
                msg_send![asset, tracksWithMediaType: &*NSString::from_str("vide")];
            let count: usize = msg_send![tracks, count];
            if !playable || count == 0 {
                return Err("Видео не содержит воспроизводимую видеодорожку".into());
            }
            let duration: Time = msg_send![asset, duration];
            if duration.flags & 1 == 0 || duration.scale <= 0 || duration.value <= 0 {
                return Err("Не удалось определить длительность видео".into());
            }
            let duration_ms =
                (duration.value as f64 * 1000. / duration.scale as f64).round() as u64;
            if duration_ms == 0 {
                return Err("Пустое видео".into());
            }
            let track: *mut AnyObject = msg_send![tracks, objectAtIndex: 0usize];
            let natural: objc2_foundation::NSSize = msg_send![track, naturalSize];
            let transform: Affine = msg_send![track, preferredTransform];
            let width =
                (transform.a.abs() * natural.width + transform.c.abs() * natural.height).round();
            let height =
                (transform.b.abs() * natural.width + transform.d.abs() * natural.height).round();
            if !width.is_finite()
                || !height.is_finite()
                || width <= 0.
                || height <= 0.
                || width > u32::MAX as f64
                || height > u32::MAX as f64
            {
                return Err("Некорректные размеры видео".into());
            }
            let (width, height) = (width as u32, height as u32);
            if width == 0 || height == 0 {
                return Err("Некорректные размеры видео".into());
            }
            let poster = if with_poster {
                video_poster(asset)
            } else {
                None
            };
            Ok(VideoInfo {
                width,
                height,
                duration_ms,
                poster,
            })
        })();
        let _: () = msg_send![pool, drain];
        result
    }
}

unsafe fn video_poster(asset: *mut AnyObject) -> Option<Vec<u8>> {
    unsafe {
        let generator: *mut AnyObject =
            msg_send![class!(AVAssetImageGenerator), assetImageGeneratorWithAsset: asset];
        let _: () = msg_send![generator, setAppliesPreferredTrackTransform: true];
        let _: () = msg_send![generator, setMaximumSize: objc2_foundation::NSSize::new(512., 512.)];
        let mut error: *mut AnyObject = std::ptr::null_mut();
        let image: *const CGImage = msg_send![generator, copyCGImageAtTime: Time { value: 0, scale: 600, flags: 1, epoch: 0 }, actualTime: std::ptr::null_mut::<Time>(), error: &mut error];
        if image.is_null() {
            None
        } else {
            let image = ImageOwner(image);
            let bitmap: *mut AnyObject = msg_send![class!(NSBitmapImageRep), alloc];
            let bitmap: *mut AnyObject = msg_send![bitmap, initWithCGImage: image.0];
            if let Some(bitmap) = Retained::from_raw(bitmap) {
                let properties: *mut AnyObject = msg_send![class!(NSDictionary), dictionary];
                let data: *mut AnyObject =
                    msg_send![&*bitmap, representationUsingType: 4usize, properties: properties];
                if data.is_null() {
                    None
                } else {
                    let length: usize = msg_send![data, length];
                    let bytes: *const c_void = msg_send![data, bytes];
                    Some(std::slice::from_raw_parts(bytes.cast::<u8>(), length).to_vec())
                }
            } else {
                None
            }
        }
    }
}

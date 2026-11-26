//! Validate by content and decode on the worker, never trust the filename extension.
use crate::{
    app::import_staging::PreparedFile,
    domain::{
        ids::MediaId,
        model::{Media, MediaKind},
    },
};
use image::{ImageDecoder, ImageFormat, ImageReader};
use std::{fs::File, io::Read};
pub struct DecodedMedia {
    pub media: Media,
    pub poster: Option<Vec<u8>>,
}

pub(super) fn photo_thumbnail(image: image::DynamicImage) -> image::DynamicImage {
    if image.width() > 512 || image.height() > 512 {
        image.thumbnail(512, 512)
    } else {
        image
    }
}

pub(crate) fn encode_poster(image: image::DynamicImage) -> Result<Vec<u8>, String> {
    crate::storage::media_assets::encode_webp(&photo_thumbnail(image), 83.)
}

pub(crate) fn video_poster(poster: &[u8]) -> Result<Vec<u8>, String> {
    let image = image::load_from_memory_with_format(poster, ImageFormat::Png)
        .map_err(|error| error.to_string())?;
    encode_poster(image)
}

pub fn decode(file: &PreparedFile) -> Result<DecodedMedia, String> {
    let reader = ImageReader::open(&file.path)
        .map_err(|e| e.to_string())?
        .with_guessed_format()
        .map_err(|e| e.to_string())?;
    let id = MediaId::new();
    let (kind, extension, width, height, duration_ms, poster) =
        if let Some(format) = reader.format() {
            let extension = match format {
                ImageFormat::Jpeg => "jpg",
                ImageFormat::Png => "png",
                ImageFormat::WebP => "webp",
                _ => return Err("Поддерживаются JPEG, PNG, WebP и MP4".into()),
            };
            let mut decoder = reader
                .into_decoder()
                .map_err(|e| format!("Изображение повреждено: {e}"))?;
            let orientation = decoder.orientation().map_err(|e| e.to_string())?;
            let mut image = image::DynamicImage::from_decoder(decoder)
                .map_err(|e| format!("Не удалось декодировать фото: {e}"))?;
            image.apply_orientation(orientation);
            let (width, height) = (image.width(), image.height());
            (
                MediaKind::Photo,
                extension,
                width,
                height,
                None,
                Some(encode_poster(image)?),
            )
        } else {
            let mut header = [0u8; 12];
            File::open(&file.path)
                .and_then(|mut f| f.read_exact(&mut header))
                .map_err(|_| "Неизвестный или повреждённый файл")?;
            let brand = &header[8..12];
            if &header[4..8] != b"ftyp"
                || !(brand.starts_with(b"iso")
                    || [b"mp41".as_slice(), b"mp42", b"avc1", b"M4V "].contains(&brand))
            {
                return Err("Поддерживаются JPEG, PNG, WebP и MP4".into());
            }
            let video = crate::platform::media_probe::video(&file.path)?;
            (
                MediaKind::Video,
                "mp4",
                video.width,
                video.height,
                Some(video.duration_ms),
                video
                    .poster
                    .as_deref()
                    .and_then(|poster| video_poster(poster).ok()),
            )
        };
    let media = Media {
        id,
        path: format!("media/{id}.{extension}"),
        original_name: file.original_name.clone(),
        kind,
        width,
        height,
        duration_ms,
    };
    media.validate()?;
    Ok(DecodedMedia { media, poster })
}

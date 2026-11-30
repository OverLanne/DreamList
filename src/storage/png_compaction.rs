//! Recompress compatible note PNGs without changing file paths, pixels, or PNG metadata.
use super::transaction::Result;
use std::time::Duration;

pub(super) const MAX_FILE_BYTES: u64 = 64 * 1024 * 1024;
const MAX_PIXEL_BYTES: usize = 128 * 1024 * 1024;

pub(super) fn optimize(original: &[u8], preset: u8) -> Result<Option<Vec<u8>>> {
    let meta = metadata(original)?;
    if meta.iter().any(|chunk| {
        let kind = &chunk[..4];
        matches!(kind, b"acTL" | b"fcTL" | b"fdAT" | b"iDOT" | b"dSIG")
            || (kind[3].is_ascii_uppercase()
                && !matches!(
                    kind,
                    b"IHDR"
                        | b"IEND"
                        | b"PLTE"
                        | b"iCCP"
                        | b"sRGB"
                        | b"gAMA"
                        | b"cHRM"
                        | b"sBIT"
                        | b"tRNS"
                        | b"bKGD"
                        | b"hIST"
                        | b"cICP"
                        | b"mDCV"
                        | b"cLLI"
                ))
    }) {
        return Ok(None);
    }
    let options = oxipng::Options {
        interlace: None,
        bit_depth_reduction: false,
        color_type_reduction: false,
        palette_reduction: false,
        grayscale_reduction: false,
        timeout: Some(Duration::from_secs(3)),
        max_decompressed_size: Some(MAX_PIXEL_BYTES),
        ..oxipng::Options::from_preset(preset)
    };
    let encoded = oxipng::optimize_from_memory(original, &options)?;
    if encoded.len() >= original.len() || metadata(&encoded)? != meta {
        return Ok(None);
    }
    let decode = |bytes| -> Result<image::DynamicImage> {
        let mut reader =
            image::ImageReader::with_format(std::io::Cursor::new(bytes), image::ImageFormat::Png);
        let mut limits = image::Limits::default();
        limits.max_alloc = Some(MAX_PIXEL_BYTES as u64);
        reader.limits(limits);
        Ok(reader.decode()?)
    };
    if decode(original)? != decode(&encoded)? {
        return Err("Не совпадают пиксели после сжатия PNG.".into());
    }
    Ok(Some(encoded))
}

/// Compare every non-IDAT chunk byte for byte, including private metadata and checksums.
fn metadata(mut bytes: &[u8]) -> Result<Vec<&[u8]>> {
    bytes = bytes
        .strip_prefix(b"\x89PNG\r\n\x1a\n")
        .ok_or("Неверная сигнатура PNG.")?;
    let mut chunks = Vec::new();
    loop {
        let length =
            u32::from_be_bytes(bytes.get(..4).ok_or("Усечённый PNG.")?.try_into()?) as usize;
        let (chunk, rest) = bytes
            .split_at_checked(length.checked_add(12).ok_or("Повреждённый PNG.")?)
            .ok_or("Усечённый PNG.")?;
        let kind = &chunk[4..8];
        if kind != b"IDAT" {
            chunks.push(&chunk[4..]);
        }
        if kind == b"IEND" {
            if !rest.is_empty() {
                return Err("Данные после конца PNG не будут изменены.".into());
            }
            return Ok(chunks);
        }
        bytes = rest;
    }
}

/// Standard WebP metadata carries EXIF, ICC and XMP. Retain PNG-specific annotations
/// (e.g. physical resolution and rendering intent) in an ignorable RIFF chunk.
pub(super) fn lossless_webp(original: &[u8]) -> Result<Option<Vec<u8>>> {
    use image::ImageDecoder;
    if original.len() < 32 * 1024 {
        return Ok(None);
    }
    let chunks = metadata(original)?;
    let mut png_fields = Vec::new();
    let Some(header) = chunks
        .first()
        .filter(|chunk| chunk.len() == 21 && &chunk[..4] == b"IHDR")
    else {
        return Ok(None);
    };
    let width = u32::from_be_bytes(header[4..8].try_into()?);
    let height = u32::from_be_bytes(header[8..12].try_into()?);
    if width > 16383
        || height > 16383
        || u64::from(width) * u64::from(height) * 4 > MAX_PIXEL_BYTES as u64
    {
        return Ok(None);
    }
    for chunk in &chunks {
        match &chunk[..4] {
            b"IHDR" if chunk.len() == 21 && chunk[12] == 8 && matches!(chunk[13], 2 | 6) => {}
            b"IEND" | b"eXIf" | b"iCCP" => {}
            b"iTXt" if chunk[4..].starts_with(b"XML:com.adobe.xmp\0") => {
                png_fields.extend_from_slice(&((chunk.len() - 8) as u32).to_be_bytes());
                png_fields.extend_from_slice(chunk);
            }
            b"sRGB" | b"pHYs" => {
                png_fields.extend_from_slice(&((chunk.len() - 8) as u32).to_be_bytes());
                png_fields.extend_from_slice(chunk);
            }
            _ => return Ok(None),
        }
    }
    fn decoder(bytes: &[u8], format: image::ImageFormat) -> Result<impl ImageDecoder + '_> {
        let mut reader = image::ImageReader::with_format(std::io::Cursor::new(bytes), format);
        let mut limits = image::Limits::default();
        limits.max_alloc = Some(MAX_PIXEL_BYTES as u64);
        limits.max_image_width = Some(16383);
        limits.max_image_height = Some(16383);
        reader.limits(limits);
        Ok(reader.into_decoder()?)
    }
    let mut input = decoder(original, image::ImageFormat::Png)?;
    let icc = input.icc_profile()?;
    let exif = input.exif_metadata()?;
    let xmp = input.xmp_metadata()?;
    for (tag, present) in [
        (b"iCCP", icc.is_some()),
        (b"eXIf", exif.is_some()),
        (b"iTXt", xmp.is_some()),
    ] {
        if chunks.iter().filter(|c| &c[..4] == tag).count() != usize::from(present) {
            return Ok(None);
        }
    }
    let pixels = image::DynamicImage::from_decoder(input)?.into_rgba8();
    let (w, h) = pixels.dimensions();
    let mut config = webp::WebPConfig::new().map_err(|_| "Ошибка настройки WebP")?;
    config.lossless = 1;
    config.exact = 1;
    config.method = 1;
    // For lossless encoding, this controls search effort rather than pixel quality.
    config.quality = 30.;
    let encoded = webp::Encoder::from_rgba(&pixels, w, h)
        .encode_advanced(&config)
        .map_err(|e| format!("WebP: {e:?}"))?;
    if encoded.get(12..16) != Some(b"VP8L") || encoded.len() >= original.len() {
        return Ok(None);
    }
    fn append(dst: &mut Vec<u8>, tag: &[u8; 4], data: &[u8]) {
        dst.extend_from_slice(tag);
        dst.extend_from_slice(&(data.len() as u32).to_le_bytes());
        dst.extend_from_slice(data);
        if data.len() % 2 == 1 {
            dst.push(0);
        }
    }
    let mut out = b"RIFF\0\0\0\0WEBP".to_vec();
    let mut header = [0u8; 10];
    header[0] = (u8::from(icc.is_some()) << 5)
        | (u8::from(pixels.pixels().any(|p| p[3] != 255)) << 4)
        | (u8::from(exif.is_some()) << 3)
        | (u8::from(xmp.is_some()) << 2);
    header[4..7].copy_from_slice(&(w - 1).to_le_bytes()[..3]);
    header[7..10].copy_from_slice(&(h - 1).to_le_bytes()[..3]);
    append(&mut out, b"VP8X", &header);
    if let Some(data) = &icc {
        append(&mut out, b"ICCP", data);
    }
    out.extend_from_slice(&encoded[12..]);
    if let Some(data) = &exif {
        append(&mut out, b"EXIF", data);
    }
    if let Some(data) = &xmp {
        append(&mut out, b"XMP ", data);
    }
    if !png_fields.is_empty() {
        append(&mut out, b"PNGM", &png_fields);
    }
    let size = (out.len() - 8) as u32;
    out[4..8].copy_from_slice(&size.to_le_bytes());
    if out.len() >= original.len() {
        return Ok(None);
    }
    let mut check = decoder(&out, image::ImageFormat::WebP)?;
    if check.dimensions() != (w, h)
        || check.icc_profile()? != icc
        || check.exif_metadata()? != exif
        || check.xmp_metadata()? != xmp
        || image::DynamicImage::from_decoder(check)?.into_rgba8() != pixels
    {
        return Ok(None);
    }
    Ok(Some(out))
}

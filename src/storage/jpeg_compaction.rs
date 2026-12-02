//! Rewrite entropy coding only. Preserve application markers, comments and pixel data.
use super::transaction::Result;

// Include markers between progressive scans. Appended data and MPF offsets make a
// file unsuitable for rewriting (e.g. motion photos and multi-picture files).
fn annotations(bytes: &[u8]) -> Option<Vec<&[u8]>> {
    let mut rest = bytes.strip_prefix(b"\xff\xd8")?;
    let mut result = Vec::new();
    let mut scan = false;
    loop {
        if scan {
            let index = rest.iter().position(|&b| b == 0xff)?;
            rest = &rest[index..];
        }
        rest = rest.strip_prefix(&[0xff])?;
        while rest.first() == Some(&0xff) {
            rest = &rest[1..];
        }
        let (&marker, tail) = rest.split_first()?;
        rest = tail;
        match marker {
            0 | 0xd0..=0xd7 if scan => continue,
            0xd9 => return rest.is_empty().then_some(result),
            0 | 1 | 0xd0..=0xd8 => return None,
            _ => {}
        }
        let len = u16::from_be_bytes(rest.get(..2)?.try_into().ok()?) as usize;
        if len < 2 {
            return None;
        }
        let (segment, tail) = rest.split_at_checked(len)?;
        if (0xe0..=0xef).contains(&marker) || marker == 0xfe {
            if segment[2..].starts_with(b"MPF\0") {
                return None;
            }
            // Include the marker type, its length and its complete payload.
            let end = bytes.len() - tail.len();
            result.push(&bytes[end - len - 1..end]);
        }
        scan = marker == 0xda;
        rest = tail;
    }
}

pub(super) fn is_single_image(bytes: &[u8]) -> bool {
    annotations(bytes).is_some()
}

pub(super) fn optimize(bytes: &[u8]) -> Result<Option<Vec<u8>>> {
    let Some(metadata) = annotations(bytes) else {
        return Ok(None);
    };
    let header = turbojpeg::read_header(bytes)?;
    if header.width.saturating_mul(header.height) > 32 * 1024 * 1024 {
        return Ok(None);
    }
    let mut transform = turbojpeg::Transform::default();
    transform.optimize = true;
    let encoded = turbojpeg::transform(&transform, bytes)?;
    if encoded.len() >= bytes.len() || annotations(&encoded).as_ref() != Some(&metadata) {
        return Ok(None);
    }
    let decode = |data: &[u8]| image::load_from_memory_with_format(data, image::ImageFormat::Jpeg);
    if decode(bytes)? != decode(&encoded)? {
        return Ok(None);
    }
    Ok(Some(encoded.to_vec()))
}

//! The pictures of a snapshot, small enough to keep many of them.

use std::io::Cursor;

use image::codecs::jpeg::JpegEncoder;
use image::imageops::FilterType;
use image::{DynamicImage, ImageFormat, ImageReader, Limits, Rgba, RgbaImage};

/// The most that one picture takes on the disk.
pub const LARGEST: usize = 150 * 1024;
/// The longer side of one that has to become smaller.
const LONGEST_SIDE: u32 = 1280;
/// What decoding may take in memory for a moment.
const MOST_MEMORY: u64 = 96 * 1024 * 1024;

/// The picture as it is kept, with its type. One that is small enough stays as it came: the same
/// logo on a hundred pages is one file.
pub fn to_keep(bytes: &[u8]) -> Option<(&'static str, Vec<u8>)> {
    let mime = kind_of(bytes)?;
    if bytes.len() <= LARGEST {
        return Some((mime, bytes.to_vec()));
    }
    let picture = decoded(bytes)?;
    let longest = picture.width().max(picture.height());
    let mut side = longest.min(LONGEST_SIDE);
    let flat = without_holes(picture);
    for quality in [80, 72, 64, 56, 50, 45] {
        let small = if side < longest { flat.resize(side, side, FilterType::Triangle) } else { flat.clone() };
        let mut out = Vec::new();
        small.to_rgb8().write_with_encoder(JpegEncoder::new_with_quality(Cursor::new(&mut out), quality)).ok()?;
        if out.len() <= LARGEST {
            return Some(("image/jpeg", out));
        }
        side = side * 4 / 5;
    }
    None
}

fn decoded(bytes: &[u8]) -> Option<DynamicImage> {
    let mut reader = ImageReader::new(Cursor::new(bytes)).with_guessed_format().ok()?;
    let mut limits = Limits::default();
    limits.max_alloc = Some(MOST_MEMORY);
    limits.max_image_width = Some(12_000);
    limits.max_image_height = Some(12_000);
    reader.limits(limits);
    reader.decode().ok()
}

/// White behind what can be seen through: JPEG has no such places.
fn without_holes(picture: DynamicImage) -> DynamicImage {
    if !picture.color().has_alpha() {
        return picture;
    }
    let mut white = RgbaImage::from_pixel(picture.width(), picture.height(), Rgba([255; 4]));
    image::imageops::overlay(&mut white, &picture.to_rgba8(), 0, 0);
    DynamicImage::ImageRgba8(white)
}

/// The type, by what the file is and not by what a server said.
pub fn kind_of(bytes: &[u8]) -> Option<&'static str> {
    if let Ok(format) = image::guess_format(bytes) {
        return match format {
            ImageFormat::Png => Some("image/png"),
            ImageFormat::Jpeg => Some("image/jpeg"),
            ImageFormat::Gif => Some("image/gif"),
            ImageFormat::WebP => Some("image/webp"),
            ImageFormat::Ico => Some("image/x-icon"),
            // Kept as it came when it is small. It can't be made smaller here.
            ImageFormat::Avif => Some("image/avif"),
            _ => None,
        };
    }
    let start = String::from_utf8_lossy(bytes.get(..bytes.len().min(1024))?).to_ascii_lowercase();
    let start = start.trim_start_matches('\u{feff}').trim_start();
    (start.starts_with('<') && start.contains("<svg")).then_some("image/svg+xml")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn png(side: u32, noise: bool) -> Vec<u8> {
        let mut seed = 7u32;
        let picture = RgbaImage::from_fn(side, side, |_, _| {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            if noise { Rgba([(seed >> 24) as u8, (seed >> 16) as u8, (seed >> 8) as u8, 255]) } else { Rgba([9, 9, 9, 0]) }
        });
        let mut out = Vec::new();
        picture.write_to(&mut Cursor::new(&mut out), ImageFormat::Png).unwrap();
        out
    }

    #[test]
    fn small_pictures_stay_and_large_ones_shrink() {
        let small = png(20, true);
        assert_eq!(to_keep(&small), Some(("image/png", small.clone())));
        let large = png(700, true);
        assert!(large.len() > LARGEST);
        let (mime, kept) = to_keep(&large).unwrap();
        assert_eq!(mime, "image/jpeg");
        assert!(kept.len() <= LARGEST, "{}", kept.len());
    }

    #[test]
    fn a_picture_is_known_by_its_content() {
        assert_eq!(kind_of(b"<?xml version='1.0'?><!-- x --><svg xmlns='x'/>"), Some("image/svg+xml"));
        assert_eq!(kind_of(b"\0\0\0\x20ftypavif\0\0"), Some("image/avif"));
        assert_eq!(kind_of(b"<html><script>"), None);
        assert_eq!(kind_of(b""), None);
        assert_eq!(to_keep(b"nothing"), None);
        assert_eq!(kind_of(&[0x89]), None);
    }
}

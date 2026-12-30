//! Every image is untrusted: what is kept is written again from its pixels.

use std::io::Cursor;

use image::codecs::jpeg::JpegEncoder;
use image::{DynamicImage, ImageDecoder, ImageFormat, ImageReader, Limits};

/// What is received from the network or read from a store's cache.
pub const MAX_BYTES: usize = 10 * 1024 * 1024;
/// The player's own file: a photo can be larger.
pub const MAX_PLAYER_BYTES: usize = 20 * 1024 * 1024;
const MAX_SIDE: u32 = 8192;
const MAX_PIXELS: u64 = 32_000_000;
const MAX_MEMORY: u64 = 256 * 1024 * 1024;
const JPEG_QUALITY: u8 = 90;
/// No encoded image is longer. The largest accepted one, 32 million pixels with
/// transparency, is 128 MB of raw pixels, and PNG adds well under 1 % to what it
/// cannot compress: a quarter more is left as margin. JPEG stays far below.
pub const MAX_ENCODED: usize = MAX_PIXELS as usize * 5;

/// An image ready to be kept.
pub struct Clean {
    pub bytes: Vec<u8>,
    pub extension: &'static str,
    pub width: u32,
    pub height: u32,
}

/// `None` unless `bytes` is a whole JPEG, PNG or WebP of a reasonable size.
/// The format comes from the content, never from a name.
pub fn clean(bytes: &[u8], limit: usize) -> Option<Clean> {
    if bytes.len() > limit {
        return None;
    }
    let format = image::guess_format(bytes).ok()?;
    let whole = match format {
        ImageFormat::Jpeg => jpeg_ends(bytes),
        ImageFormat::WebP => riff_ends(bytes),
        ImageFormat::Png => true,
        _ => return None,
    };
    if !whole {
        return None;
    }
    let mut reader = ImageReader::with_format(Cursor::new(bytes), format);
    let mut limits = Limits::default();
    limits.max_image_width = Some(MAX_SIDE);
    limits.max_image_height = Some(MAX_SIDE);
    limits.max_alloc = Some(MAX_MEMORY);
    reader.limits(limits);
    let mut decoder = reader.into_decoder().ok()?;
    // Told by the header, before any pixel is decoded.
    let (width, height) = decoder.dimensions();
    if width == 0
        || height == 0
        || width.max(height) > MAX_SIDE
        || u64::from(width) * u64::from(height) > MAX_PIXELS
    {
        return None;
    }
    let orientation = decoder.orientation().ok()?;
    let mut picture = DynamicImage::from_decoder(decoder).ok()?;
    picture.apply_orientation(orientation);
    encode(picture)
}

fn encode(picture: DynamicImage) -> Option<Clean> {
    let (width, height) = (picture.width(), picture.height());
    let mut bytes = Vec::new();
    let extension = if picture.color().has_alpha() {
        let picture = DynamicImage::ImageRgba8(picture.into_rgba8());
        picture
            .write_to(&mut Cursor::new(&mut bytes), ImageFormat::Png)
            .ok()?;
        "png"
    } else {
        JpegEncoder::new_with_quality(&mut bytes, JPEG_QUALITY)
            .encode_image(&picture.into_rgb8())
            .ok()?;
        "jpg"
    };
    // What could not be read again is not kept.
    if bytes.len() > MAX_ENCODED {
        return None;
    }
    Some(Clean {
        bytes,
        extension,
        width,
        height,
    })
}

/// A cut JPEG still decodes, with grey where the end is missing: ask for its
/// end marker after the start of the pixels.
fn jpeg_ends(bytes: &[u8]) -> bool {
    let mut at = 2;
    while let Some([0xff, marker]) = bytes.get(at..at + 2) {
        match marker {
            0xff => at += 1,
            0xda => return bytes[at..].windows(2).any(|pair| pair == [0xff, 0xd9]),
            0x01 | 0xd0..=0xd8 => at += 2,
            _ => {
                let Some([high, low]) = bytes.get(at + 2..at + 4) else {
                    return false;
                };
                at += 2 + usize::from(u16::from_be_bytes([*high, *low]));
            }
        }
    }
    false
}

/// The file is at least as long as its header says.
fn riff_ends(bytes: &[u8]) -> bool {
    bytes
        .get(4..8)
        .and_then(|size| size.try_into().ok())
        .is_some_and(|size| u32::from_le_bytes(size) as usize + 8 <= bytes.len())
}

#[cfg(test)]
pub(crate) mod tests {
    use image::{Rgb, RgbImage, Rgba, RgbaImage};

    use super::*;

    fn written(picture: DynamicImage, format: ImageFormat) -> Vec<u8> {
        let mut bytes = Vec::new();
        picture
            .write_to(&mut Cursor::new(&mut bytes), format)
            .unwrap();
        bytes
    }

    /// An image made here: no game image is in the repository.
    pub(crate) fn picture(width: u32, height: u32, format: ImageFormat) -> Vec<u8> {
        let pixels = RgbImage::from_fn(width, height, |x, y| Rgb([x as u8, y as u8, 90]));
        written(DynamicImage::ImageRgb8(pixels), format)
    }

    fn cleaned(bytes: &[u8]) -> Option<(&'static str, u32, u32)> {
        clean(bytes, MAX_BYTES).map(|clean| (clean.extension, clean.width, clean.height))
    }

    #[test]
    fn the_three_formats_are_accepted_by_content() {
        for format in [ImageFormat::Jpeg, ImageFormat::Png, ImageFormat::WebP] {
            let bytes = picture(60, 90, format);
            assert_eq!(cleaned(&bytes), Some(("jpg", 60, 90)), "{format:?}");
        }
        let see_through = RgbaImage::from_pixel(4, 6, Rgba([1, 2, 3, 4]));
        let bytes = written(DynamicImage::ImageRgba8(see_through), ImageFormat::Png);
        assert_eq!(cleaned(&bytes), Some(("png", 4, 6)));
    }

    #[test]
    fn anything_else_is_refused() {
        for bytes in [&b""[..], b"<html></html>", b"GIF89a\x01\0\x01\0", b"BM123"] {
            assert_eq!(cleaned(bytes), None);
        }
        for format in [ImageFormat::Jpeg, ImageFormat::Png, ImageFormat::WebP] {
            let bytes = picture(60, 90, format);
            for length in [bytes.len() / 2, bytes.len() - 20, 12] {
                assert_eq!(cleaned(&bytes[..length]), None, "{format:?} {length}");
            }
            let mut damaged = bytes.clone();
            damaged[8..].fill(0);
            assert_eq!(cleaned(&damaged), None, "{format:?}");
        }
        let bytes = picture(60, 90, ImageFormat::Png);
        assert!(clean(&bytes, bytes.len() - 1).is_none());
    }

    #[test]
    fn huge_dimensions_are_refused() {
        assert_eq!(cleaned(&picture(8193, 1, ImageFormat::Png)), None);
        assert_eq!(cleaned(&picture(1, 8193, ImageFormat::Jpeg)), None);
        // One pixel row too many, in grey so that it is quick to make.
        let grey = DynamicImage::new_luma8(8192, 3907);
        assert_eq!(cleaned(&written(grey, ImageFormat::Png)), None);
        assert!(cleaned(&picture(8192, 2, ImageFormat::Png)).is_some());
    }

    #[test]
    fn metadata_is_dropped_after_the_rotation_is_applied() {
        let plain = picture(60, 90, ImageFormat::Jpeg);
        // Exif with one entry: orientation 6, a quarter turn.
        let exif: &[u8] =
            b"Exif\0\0MM\0*\0\0\0\x08\0\x01\x01\x12\0\x03\0\0\0\x01\0\x06\0\0\0\0\0\0";
        let mut marked = vec![0xff, 0xd8, 0xff, 0xe1];
        marked.extend((exif.len() as u16 + 2).to_be_bytes());
        marked.extend(exif);
        marked.extend(&plain[2..]);
        let clean = clean(&marked, MAX_BYTES).unwrap();
        assert_eq!((clean.width, clean.height), (90, 60));
        assert!(!clean.bytes.windows(4).any(|part| part == b"Exif"));
    }
}

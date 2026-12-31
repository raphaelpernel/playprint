//! Every image is untrusted: what is kept is written again from its pixels.

use std::io::Cursor;

use image::codecs::jpeg::JpegEncoder;
use image::imageops::FilterType;
use image::{DynamicImage, ImageDecoder, ImageFormat, ImageReader, Limits};

/// What is received from the network or read from a store's cache.
pub const MAX_BYTES: usize = 10 * 1024 * 1024;
/// The player's own file: a photo can be larger.
pub const MAX_PLAYER_BYTES: usize = 20 * 1024 * 1024;
const MAX_SIDE: u32 = 8192;
const MAX_PIXELS: u64 = 32_000_000;
const MAX_MEMORY: u64 = 256 * 1024 * 1024;
const JPEG_QUALITY: u8 = 90;
/// What a kept cover and a kept wide image fit inside, width then height.
pub const COVER_BOX: (u32, u32) = (1200, 1800);
pub const WIDE_BOX: (u32, u32) = (2560, 1440);
/// No encoded image is longer. The largest one kept, a wide image with
/// transparency, is 14.7 MB of raw pixels, and PNG adds well under 1 % to what
/// it cannot compress: a quarter more is left as margin. JPEG stays far below.
pub const MAX_ENCODED: usize = WIDE_BOX.0 as usize * WIDE_BOX.1 as usize * 5;

/// An image ready to be kept.
pub struct Clean {
    pub bytes: Vec<u8>,
    pub extension: &'static str,
    pub width: u32,
    pub height: u32,
}

/// `None` unless `bytes` is a whole JPEG, PNG or WebP of a reasonable size.
/// The format comes from the content, never from a name. A larger image is
/// reduced to fit inside `fit`, a smaller one keeps its size.
pub fn clean(bytes: &[u8], limit: usize, fit: (u32, u32)) -> Option<Clean> {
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
    encode(reduced(picture, fit))
}

/// Same checks, for an image that was already kept once: it stays byte for
/// byte, so that no number of backups wears it out.
///
/// A PNG written again from its pixels is the same file. A JPEG is not, so its
/// own bytes are kept, but only if they can be ours: everything before the
/// pixels is exactly what is written here for an image of this size, and
/// nothing hides between the pixels nor after them. Otherwise it is an image
/// like any other, written again.
pub fn clean_again(bytes: &[u8], limit: usize, fit: (u32, u32)) -> Option<Clean> {
    let mut clean = clean(bytes, limit, fit)?;
    if clean.extension == "jpg"
        && let (Some(own), Some(theirs)) = (jpeg_pixels(&clean.bytes), jpeg_pixels(bytes))
        && clean.bytes[..own] == bytes[..theirs]
        && only_pixels(&bytes[theirs..])
    {
        clean.bytes = bytes.to_vec();
    }
    Some(clean)
}

/// The pixels, then the end marker at the very end.
fn only_pixels(bytes: &[u8]) -> bool {
    let Some(pixels) = bytes.strip_suffix(&[0xff, 0xd9]) else {
        return false;
    };
    let mut pixels = pixels.iter();
    // `ff` starts a marker, unless a zero follows.
    while let Some(byte) = pixels.next() {
        if *byte == 0xff && pixels.next() != Some(&0) {
            return false;
        }
    }
    true
}

fn reduced(picture: DynamicImage, (width, height): (u32, u32)) -> DynamicImage {
    if picture.width() <= width && picture.height() <= height {
        return picture;
    }
    let resize = |picture: DynamicImage| picture.resize(width, height, FilterType::Lanczos3);
    if !picture.color().has_alpha() {
        return resize(DynamicImage::ImageRgb8(picture.into_rgb8()));
    }
    // Weighed by their opacity, so that the colour of what cannot be seen does
    // not bleed into the edges.
    let mut pixels = picture.into_rgba8();
    for pixel in pixels.pixels_mut() {
        let alpha = u32::from(pixel[3]);
        for channel in &mut pixel.0[..3] {
            *channel = ((u32::from(*channel) * alpha + 127) / 255) as u8;
        }
    }
    let mut pixels = resize(DynamicImage::ImageRgba8(pixels)).into_rgba8();
    for pixel in pixels.pixels_mut() {
        let alpha = u32::from(pixel[3]);
        for channel in &mut pixel.0[..3] {
            let whole = (u32::from(*channel) * 255 + alpha / 2).checked_div(alpha);
            *channel = whole.unwrap_or(0).min(255) as u8;
        }
    }
    DynamicImage::ImageRgba8(pixels)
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
    jpeg_pixels(bytes)
        .is_some_and(|start| bytes[start..].windows(2).any(|pair| pair == [0xff, 0xd9]))
}

/// Where the pixels start, after the segment that announces them.
fn jpeg_pixels(bytes: &[u8]) -> Option<usize> {
    let mut at = 2;
    while let Some([0xff, marker]) = bytes.get(at..at + 2) {
        match marker {
            0xff => at += 1,
            0x01 | 0xd0..=0xd8 => at += 2,
            _ => {
                let size = bytes.get(at + 2..at + 4)?;
                at += 2 + usize::from(u16::from_be_bytes([size[0], size[1]]));
                if *marker == 0xda {
                    return (at <= bytes.len()).then_some(at);
                }
            }
        }
    }
    None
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
        clean(bytes, MAX_BYTES, COVER_BOX).map(|clean| (clean.extension, clean.width, clean.height))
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
        assert!(clean(&bytes, bytes.len() - 1, COVER_BOX).is_none());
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

    /// The same JPEG, marked as to be shown with a quarter turn.
    fn turned(plain: &[u8]) -> Vec<u8> {
        // Exif with one entry: orientation 6, a quarter turn.
        let exif: &[u8] =
            b"Exif\0\0MM\0*\0\0\0\x08\0\x01\x01\x12\0\x03\0\0\0\x01\0\x06\0\0\0\0\0\0";
        let mut marked = vec![0xff, 0xd8, 0xff, 0xe1];
        marked.extend((exif.len() as u16 + 2).to_be_bytes());
        marked.extend(exif);
        marked.extend(&plain[2..]);
        marked
    }

    #[test]
    fn metadata_is_dropped_after_the_rotation_is_applied() {
        let plain = picture(60, 90, ImageFormat::Jpeg);
        let marked = turned(&plain);
        let clean = clean(&marked, MAX_BYTES, COVER_BOX).unwrap();
        assert_eq!((clean.width, clean.height), (90, 60));
        assert!(!clean.bytes.windows(4).any(|part| part == b"Exif"));
    }

    #[test]
    fn an_image_already_kept_stays_byte_for_byte_and_nothing_else_does() {
        // Noise: written again, a JPEG of it would change each time.
        let noise = RgbImage::from_fn(61, 90, |x, y| {
            Rgb([(x * 97 + y * 31) as u8, (x * y * 13) as u8, (y * 171) as u8])
        });
        let noise = written(DynamicImage::ImageRgb8(noise), ImageFormat::Png);
        let see_through = RgbaImage::from_fn(40, 60, |x, y| Rgba([x as u8, y as u8, 9, 100]));
        let see_through = written(DynamicImage::ImageRgba8(see_through), ImageFormat::Png);
        let again = |bytes: &[u8]| clean_again(bytes, MAX_BYTES, COVER_BOX).map(|kept| kept.bytes);
        let kept = clean(&noise, MAX_BYTES, COVER_BOX).unwrap().bytes;
        assert_ne!(clean(&kept, MAX_BYTES, COVER_BOX).unwrap().bytes, kept);
        assert_eq!(again(&kept).as_ref(), Some(&kept));
        let png = clean(&see_through, MAX_BYTES, COVER_BOX).unwrap().bytes;
        assert_eq!(again(&png), Some(png));

        // Something hidden at the end, in a header, or between the pixels.
        let header = turned(&kept);
        let after = [&kept[..], b"<script>"].concat();
        let ended = [&after[..], &[0xff, 0xd9]].concat();
        let mut marked = kept.clone();
        let end = marked.len() - 2;
        marked.splice(end..end, [0xff, 0xfe, 0, 6, b'h', b'i', b'd', b'e']);
        for hostile in [header, after, ended, marked] {
            // Refused, or written again without it.
            if let Some(bytes) = again(&hostile) {
                assert_ne!(bytes, hostile);
                assert_eq!(again(&bytes), Some(bytes.clone()));
                for hidden in [&b"Exif"[..], b"<script>", b"hide"] {
                    assert!(!bytes.windows(hidden.len()).any(|part| part == hidden));
                }
            }
        }
        // Its pixels cut: refused, like any other image.
        assert_eq!(again(&kept[..kept.len() / 2]), None);
        // Larger than what is kept: reduced.
        let large = clean(&noise, MAX_BYTES, COVER_BOX).unwrap().bytes;
        let small = clean_again(&large, MAX_BYTES, (30, 45)).unwrap();
        assert!(small.width <= 30 && small.bytes != large);
    }

    fn sizes(bytes: &[u8], fit: (u32, u32)) -> (&'static str, u32, u32) {
        let clean = clean(bytes, MAX_BYTES, fit).unwrap();
        // The file says the same as what is reported.
        let written = image::load_from_memory(&clean.bytes).unwrap();
        assert_eq!(
            (written.width(), written.height()),
            (clean.width, clean.height)
        );
        (clean.extension, clean.width, clean.height)
    }

    #[test]
    fn a_large_image_is_reduced_with_its_proportions() {
        // The real sizes once, then small boxes: the rule is the same.
        assert_eq!((COVER_BOX, WIDE_BOX), ((1200, 1800), (2560, 1440)));
        let bytes = picture(1500, 2250, ImageFormat::Png);
        assert_eq!(sizes(&bytes, COVER_BOX), ("jpg", 1200, 1800));
        for (size, fit, kept) in [
            ((300, 200), (120, 180), (120, 80)),
            ((384, 124), (256, 144), (256, 83)),
            ((600, 20), (120, 180), (120, 4)),
            ((20, 600), (120, 180), (6, 180)),
            ((819, 1), (256, 144), (256, 1)),
        ] {
            let bytes = picture(size.0, size.1, ImageFormat::Png);
            assert_eq!(sizes(&bytes, fit), ("jpg", kept.0, kept.1), "{size:?}");
        }
    }

    #[test]
    fn a_small_enough_image_keeps_its_size() {
        for size in [(60, 90), (120, 180), (120, 1), (1, 180)] {
            let bytes = picture(size.0, size.1, ImageFormat::Png);
            assert_eq!(sizes(&bytes, (120, 180)), ("jpg", size.0, size.1));
        }
    }

    #[test]
    fn transparency_is_kept_without_the_hidden_colour() {
        // Opaque red on the right of fully transparent green.
        let halves = RgbaImage::from_fn(241, 360, |x, _| {
            Rgba(if x < 121 {
                [0, 255, 0, 0]
            } else {
                [255, 0, 0, 255]
            })
        });
        let bytes = written(DynamicImage::ImageRgba8(halves), ImageFormat::Png);
        let clean = clean(&bytes, MAX_BYTES, (120, 180)).unwrap();
        assert_eq!(clean.extension, "png");
        let kept = image::load_from_memory(&clean.bytes).unwrap().into_rgba8();
        assert_eq!(kept.width(), 120);
        assert_eq!(kept.get_pixel(0, 0)[3], 0);
        assert_eq!(kept.get_pixel(119, 0).0, [255, 0, 0, 255]);
        let edge = kept.pixels().filter(|pixel| (1..255).contains(&pixel[3]));
        let mut seen = 0;
        for pixel in edge {
            seen += 1;
            if pixel[3] > 16 {
                assert!(pixel[0] > 240 && pixel[1] < 16, "{pixel:?}");
            }
        }
        assert!(seen > 0);
    }

    #[test]
    fn a_rotated_photo_is_turned_before_it_is_reduced() {
        let photo = picture(360, 240, ImageFormat::Jpeg);
        // Exif with one entry: orientation 6, a quarter turn.
        let clean = clean(&turned(&photo), MAX_BYTES, (120, 180)).unwrap();
        assert_eq!((clean.width, clean.height), (120, 180));
        assert!(!clean.bytes.windows(4).any(|part| part == b"Exif"));
    }
}

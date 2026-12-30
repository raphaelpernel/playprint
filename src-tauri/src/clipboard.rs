//! Puts a PNG made by the page in the clipboard, as a real image.

use std::borrow::Cow;

use arboard::{Clipboard, ImageData};
use image::{ImageFormat, RgbaImage};

const WIDTH: u32 = 1600;
const HEIGHT: u32 = 900;

pub fn copy_png(png: &[u8]) -> Result<(), String> {
    let image = decode(png)?;
    let busy = |error| format!("Le presse-papiers n'est pas disponible ({error}).");
    Clipboard::new()
        .map_err(busy)?
        .set_image(ImageData {
            width: image.width() as usize,
            height: image.height() as usize,
            bytes: Cow::Owned(image.into_raw()),
        })
        .map_err(busy)
}

fn decode(png: &[u8]) -> Result<RgbaImage, String> {
    let image = image::load_from_memory_with_format(png, ImageFormat::Png)
        .map_err(|error| format!("L'image n'a pas pu être créée ({error})."))?
        .into_rgba8();
    if image.dimensions() == (WIDTH, HEIGHT) {
        Ok(image)
    } else {
        Err("L'image n'a pas la taille attendue.".into())
    }
}

#[cfg(test)]
mod tests {
    use std::io::Cursor;

    use super::*;

    fn png(width: u32, height: u32) -> Vec<u8> {
        let mut bytes = Cursor::new(Vec::new());
        RgbaImage::new(width, height)
            .write_to(&mut bytes, ImageFormat::Png)
            .unwrap();
        bytes.into_inner()
    }

    #[test]
    fn only_the_expected_image_is_accepted() {
        assert!(decode(&png(WIDTH, HEIGHT)).is_ok());
        assert!(decode(&png(10, 10)).is_err());
        assert!(decode(b"not a png").is_err());
    }

    // Windows keeps one clipboard per window station. The test moves to another
    // one, so that it never replaces what the developer copied. That station can
    // outlive the test: its clipboard is emptied before and after.
    #[cfg(windows)]
    #[test]
    fn the_image_is_copied_at_its_full_size() {
        use windows::Win32::System::StationsAndDesktops::{
            CreateWindowStationW, GetProcessWindowStation, SetProcessWindowStation,
        };
        use windows::core::PCWSTR;

        const ALL_ACCESS: u32 = 0x37F;
        unsafe {
            let own = GetProcessWindowStation().unwrap();
            let private = CreateWindowStationW(PCWSTR::null(), 0, ALL_ACCESS, None).unwrap();
            SetProcessWindowStation(private).unwrap();
            Clipboard::new().unwrap().clear().unwrap();

            let mut drawn = RgbaImage::from_pixel(WIDTH, HEIGHT, image::Rgba([43, 95, 138, 255]));
            drawn.put_pixel(3, 2, image::Rgba([250, 10, 20, 255]));
            let mut bytes = Cursor::new(Vec::new());
            drawn.write_to(&mut bytes, ImageFormat::Png).unwrap();
            copy_png(&bytes.into_inner()).unwrap();
            let read = Clipboard::new().unwrap().get_image().unwrap();
            Clipboard::new().unwrap().clear().unwrap();

            SetProcessWindowStation(own).unwrap();
            assert_eq!((read.width, read.height), (1600, 900));
            assert!(read.bytes.as_ref() == drawn.as_raw().as_slice());
        }
    }
}

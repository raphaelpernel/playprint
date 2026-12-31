//! Puts a PNG made by the page in the clipboard, as a real image.

use std::borrow::Cow;
use std::time::Duration;

use arboard::{Clipboard, Error, ImageData};
use image::{ImageFormat, RgbaImage};

const WIDTH: u32 = 1600;
const HEIGHT: u32 = 900;

/// Another program may keep the clipboard for a moment: one second in all.
const TRIES: u32 = 11;
const BETWEEN_TRIES: Duration = Duration::from_millis(100);

const BUSY: &str = "Une autre application utilise le presse-papiers. Réessaie dans un instant, ou enregistre l'image.";

/// Where the image goes. A test never gives the real one.
pub trait Board {
    fn put(&mut self, image: &RgbaImage) -> Result<(), Refused>;
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refused {
    Busy,
    Other(String),
}

/// The clipboard of the player.
pub struct Windows;

impl Board for Windows {
    fn put(&mut self, image: &RgbaImage) -> Result<(), Refused> {
        let refused = |error| match error {
            Error::ClipboardOccupied => Refused::Busy,
            error => Refused::Other(error.to_string()),
        };
        Clipboard::new()
            .map_err(refused)?
            .set_image(ImageData {
                width: image.width() as usize,
                height: image.height() as usize,
                bytes: Cow::Borrowed(image.as_raw()),
            })
            .map_err(refused)
    }
}

/// False if the image is no longer wanted: the clipboard is then untouched.
pub fn copy(
    png: &[u8],
    board: &mut impl Board,
    is_wanted: impl Fn() -> bool,
    wait: impl Fn(Duration),
) -> Result<bool, String> {
    let image = decode(png)?;
    for turn in 1..=TRIES {
        if !is_wanted() {
            return Ok(false);
        }
        match board.put(&image) {
            Ok(()) => return Ok(true),
            Err(Refused::Busy) if turn < TRIES => wait(BETWEEN_TRIES),
            Err(Refused::Busy) => break,
            Err(Refused::Other(error)) => {
                return Err(format!(
                    "Windows n'a pas pris l'image dans le presse-papiers ({error}). Tu peux l'enregistrer."
                ));
            }
        }
    }
    Err(BUSY.into())
}

pub fn decode(png: &[u8]) -> Result<RgbaImage, String> {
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
pub mod tests {
    use std::cell::Cell;
    use std::io::Cursor;

    use super::*;

    pub fn png(width: u32, height: u32) -> Vec<u8> {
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

    /// Answers what it is told, in order, then takes everything.
    struct Told(Vec<Refused>, usize);

    impl Board for Told {
        fn put(&mut self, _: &RgbaImage) -> Result<(), Refused> {
            self.1 += 1;
            match self.0.pop() {
                Some(refused) => Err(refused),
                None => Ok(()),
            }
        }
    }

    #[test]
    fn a_busy_clipboard_is_tried_again_then_said() {
        let card = png(WIDTH, HEIGHT);
        let waited = Cell::new(Duration::ZERO);
        let wait = |time| waited.set(waited.get() + time);
        let mut freed = Told(vec![Refused::Busy; 3], 0);
        assert_eq!(copy(&card, &mut freed, || true, wait), Ok(true));
        assert_eq!(freed.1, 4);

        waited.set(Duration::ZERO);
        let mut held = Told(vec![Refused::Busy; 100], 0);
        assert_eq!(copy(&card, &mut held, || true, wait), Err(BUSY.into()));
        assert_eq!(waited.get(), Duration::from_secs(1));

        let mut broken = Told(vec![Refused::Other("5".into()); 2], 0);
        let error = copy(&card, &mut broken, || true, wait).unwrap_err();
        assert!(error.contains("(5)") && error.contains("enregistrer"));
        assert_eq!(broken.1, 1);
    }

    #[test]
    fn an_image_dropped_meanwhile_never_reaches_the_clipboard() {
        let card = png(WIDTH, HEIGHT);
        let mut board = Told(Vec::new(), 0);
        assert_eq!(copy(&card, &mut board, || false, |_| ()), Ok(false));
        assert_eq!(board.1, 0);
        // A game is hidden while another program holds the clipboard.
        let wanted = Cell::new(true);
        let mut board = Told(vec![Refused::Busy], 0);
        let hide = |_| wanted.set(false);
        assert_eq!(copy(&card, &mut board, || wanted.get(), hide), Ok(false));
        assert_eq!(board.1, 1);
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
            let copied = copy(&bytes.into_inner(), &mut Windows, || true, |_| ());
            assert_eq!(copied, Ok(true));
            let read = Clipboard::new().unwrap().get_image().unwrap();
            Clipboard::new().unwrap().clear().unwrap();

            SetProcessWindowStation(own).unwrap();
            assert_eq!((read.width, read.height), (1600, 900));
            assert!(read.bytes.as_ref() == drawn.as_raw().as_slice());
        }
    }
}

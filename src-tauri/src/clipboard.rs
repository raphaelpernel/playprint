//! Puts a PNG made by the page in the clipboard, as a real image.
//!
//! A game may be hidden while this waits for the clipboard. So everything that can
//! be slow or fail is ready before it is opened, and the question is asked again
//! once it is ours, just before each format goes in.

use std::time::Duration;

use image::{ImageFormat, RgbaImage};
use serde::Serialize;

const WIDTH: u32 = 1600;
const HEIGHT: u32 = 900;

/// Another program may keep the clipboard for a moment: one second in all.
const TRIES: u32 = 11;
const BETWEEN_TRIES: Duration = Duration::from_millis(100);

const BUSY: &str = "Une autre application utilise le presse-papiers. Réessaie dans un instant, ou enregistre l'image.";

/// The two ways to give an image: with its transparency for the browsers and the
/// chats, and the one that every program of Windows knows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    Png,
    Bitmap,
}

/// Where the image goes. A test never gives the real one.
pub trait Board {
    /// A format ready to be given, which only leaves with `give`.
    type Ready;
    fn prepare(&mut self, format: Format, bytes: &[u8]) -> Result<Self::Ready, String>;
    /// False when another program has it.
    fn open(&mut self) -> bool;
    /// These three only while it is open.
    fn empty(&mut self) -> Result<(), String>;
    fn give(&mut self, format: Format, ready: Self::Ready) -> Result<(), String>;
    fn close(&mut self);
}

/// What the clipboard holds in the end. An error means nothing of the image.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Copied {
    Whole,
    /// One format is there, the other was refused or no longer wanted: some
    /// programs will not see it.
    Partly,
    /// No longer wanted: nothing of it was given.
    Dropped,
}

struct Opened<'a, B: Board>(&'a mut B);

impl<B: Board> Drop for Opened<'_, B> {
    fn drop(&mut self) {
        self.0.close();
    }
}

pub fn copy<B: Board>(
    png: &[u8],
    board: &mut B,
    is_wanted: impl Fn() -> bool,
    wait: impl Fn(Duration),
) -> Result<Copied, String> {
    let refused = |error| {
        format!(
            "Windows n'a pas pris l'image dans le presse-papiers ({error}). Tu peux l'enregistrer."
        )
    };
    let bitmap = bitmap(&decode(png)?);
    // Many programs take the first format they know: the best one comes first.
    let mut formats = Vec::new();
    for (format, bytes) in [(Format::Png, png), (Format::Bitmap, &bitmap)] {
        formats.push((format, board.prepare(format, bytes).map_err(refused)?));
    }
    for turn in 1..=TRIES {
        if !is_wanted() {
            return Ok(Copied::Dropped);
        }
        if board.open() {
            return give(Opened(board), formats, is_wanted).map_err(refused);
        }
        if turn < TRIES {
            wait(BETWEEN_TRIES);
        }
    }
    Err(BUSY.into())
}

fn give<B: Board>(
    opened: Opened<'_, B>,
    formats: Vec<(Format, B::Ready)>,
    is_wanted: impl Fn() -> bool,
) -> Result<Copied, String> {
    if !is_wanted() {
        return Ok(Copied::Dropped);
    }
    opened.0.empty()?;
    let all = formats.len();
    let mut given = 0;
    let mut refused = String::new();
    for (format, ready) in formats {
        // Emptying waits for the program that filled it, and a format takes time.
        if !is_wanted() {
            return Ok(match given {
                0 => Copied::Dropped,
                _ => Copied::Partly,
            });
        }
        match opened.0.give(format, ready) {
            Ok(()) => given += 1,
            Err(error) => refused = error,
        }
    }
    match given {
        0 => Err(refused),
        some if some == all => Ok(Copied::Whole),
        _ => Ok(Copied::Partly),
    }
}

/// `CF_DIBV5`: a header, then the rows from the last one, blue first.
fn bitmap(image: &RgbaImage) -> Vec<u8> {
    const HEADER: u32 = 124;
    const ONE_PLANE_OF_32_BITS: u32 = 1 | 32 << 16;
    const WITH_MASKS: u32 = 3;
    const SRGB: u32 = 0x7352_4742;
    const FOR_PICTURES: u32 = 4;

    let mut header = [0; HEADER as usize / 4];
    header[..6].copy_from_slice(&[
        HEADER,
        image.width(),
        image.height(),
        ONE_PLANE_OF_32_BITS,
        WITH_MASKS,
        4 * image.width() * image.height(),
    ]);
    header[10..15].copy_from_slice(&[0x00FF_0000, 0xFF00, 0xFF, 0xFF00_0000, SRGB]);
    header[27] = FOR_PICTURES;
    let mut bytes: Vec<u8> = header.into_iter().flat_map(u32::to_le_bytes).collect();
    bytes.reserve(image.as_raw().len());
    for row in image.rows().rev() {
        for &image::Rgba([red, green, blue, alpha]) in row {
            bytes.extend([blue, green, red, alpha]);
        }
    }
    bytes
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

/// The clipboard of the player.
#[cfg(windows)]
pub struct Windows;

#[cfg(windows)]
mod real {
    use windows::Win32::Foundation::{GlobalFree, HANDLE, HGLOBAL};
    use windows::Win32::System::DataExchange::{
        CloseClipboard, EmptyClipboard, OpenClipboard, RegisterClipboardFormatW, SetClipboardData,
    };
    use windows::Win32::System::Memory::{GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalUnlock};
    use windows::core::{Error, w};

    use super::{Board, Format, Windows};

    const CF_DIBV5: u32 = 17;

    /// Ours until the clipboard takes it.
    pub struct Memory {
        place: HGLOBAL,
        kind: u32,
    }

    impl Drop for Memory {
        fn drop(&mut self) {
            // SAFETY: the clipboard did not take it, nobody else knows it.
            let _ = unsafe { GlobalFree(Some(self.place)) };
        }
    }

    impl Board for Windows {
        type Ready = Memory;

        fn prepare(&mut self, format: Format, bytes: &[u8]) -> Result<Memory, String> {
            let said = |error: Error| error.to_string();
            let kind = match format {
                // SAFETY: the name is a constant that ends with a zero.
                Format::Png => unsafe { RegisterClipboardFormatW(w!("PNG")) },
                Format::Bitmap => CF_DIBV5,
            };
            if kind == 0 {
                return Err(said(Error::from_thread()));
            }
            // SAFETY: the memory has the size of `bytes`, is locked while it is
            // written, and `Memory` gives it back.
            unsafe {
                let place = GlobalAlloc(GMEM_MOVEABLE, bytes.len()).map_err(said)?;
                let memory = Memory { place, kind };
                let start = GlobalLock(place).cast::<u8>();
                if start.is_null() {
                    return Err(said(Error::from_thread()));
                }
                start.copy_from_nonoverlapping(bytes.as_ptr(), bytes.len());
                // Answers an error once nothing locks it any more, as here.
                let _ = GlobalUnlock(place);
                Ok(memory)
            }
        }

        fn open(&mut self) -> bool {
            // SAFETY: no window is needed for data that is given at once.
            unsafe { OpenClipboard(None) }.is_ok()
        }

        fn empty(&mut self) -> Result<(), String> {
            // SAFETY: only called while it is open.
            unsafe { EmptyClipboard() }.map_err(|error| error.to_string())
        }

        fn give(&mut self, _: Format, ready: Memory) -> Result<(), String> {
            // SAFETY: only called while it is open. Once taken, the memory belongs
            // to Windows: `ready` must not free it.
            unsafe { SetClipboardData(ready.kind, Some(HANDLE(ready.place.0))) }
                .map_err(|error| error.to_string())?;
            std::mem::forget(ready);
            Ok(())
        }

        fn close(&mut self) {
            // SAFETY: only called after `open` said yes.
            let _ = unsafe { CloseClipboard() };
        }
    }
}

#[cfg(test)]
pub mod tests {
    use std::cell::Cell;
    use std::io::Cursor;
    use std::rc::Rc;
    #[cfg(windows)]
    use std::sync::{Mutex, PoisonError};

    use arboard::Clipboard;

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

    #[test]
    fn a_bitmap_starts_with_its_last_row_and_blue() {
        let mut image = RgbaImage::new(2, 2);
        image.put_pixel(0, 1, image::Rgba([1, 2, 3, 4]));
        let bytes = bitmap(&image);
        assert_eq!(bytes.len(), 124 + 16);
        assert_eq!(bytes[124..128], [3, 2, 1, 4]);
        assert!(bytes[128..].iter().all(|&byte| byte == 0));
    }

    /// Remembers what it was asked, and does what the test wants.
    #[derive(Default)]
    struct Told {
        /// How many times another program has it.
        busy: usize,
        refuses: Vec<Format>,
        /// Runs when it is opened, and when it is emptied.
        on_open: Option<Box<dyn Fn()>>,
        on_empty: Option<Box<dyn Fn()>>,
        /// Runs during each format, taken or not.
        on_give: Option<Box<dyn Fn()>>,
        done: Vec<String>,
    }

    impl Told {
        fn holds(&self) -> usize {
            self.done
                .iter()
                .filter(|one| one.starts_with("give"))
                .count()
        }
    }

    impl Board for Told {
        type Ready = usize;
        fn prepare(&mut self, format: Format, bytes: &[u8]) -> Result<usize, String> {
            self.done.push(format!("prepare {format:?}"));
            Ok(bytes.len())
        }
        fn open(&mut self) -> bool {
            self.done.push("open".into());
            if self.busy > 0 {
                self.busy -= 1;
                return false;
            }
            self.on_open.iter().for_each(|act| act());
            true
        }
        fn empty(&mut self) -> Result<(), String> {
            self.done.push("empty".into());
            self.on_empty.iter().for_each(|act| act());
            Ok(())
        }
        fn give(&mut self, format: Format, _: usize) -> Result<(), String> {
            self.on_give.iter().for_each(|act| act());
            if self.refuses.contains(&format) {
                return Err("5".into());
            }
            self.done.push(format!("give {format:?}"));
            Ok(())
        }
        fn close(&mut self) {
            self.done.push("close".into());
        }
    }

    #[test]
    fn everything_is_ready_before_the_clipboard_is_opened() {
        let mut board = Told::default();
        let copied = copy(&png(WIDTH, HEIGHT), &mut board, || true, |_| ());
        assert_eq!(copied, Ok(Copied::Whole));
        let order = [
            "prepare Png",
            "prepare Bitmap",
            "open",
            "empty",
            "give Png",
            "give Bitmap",
            "close",
        ];
        assert_eq!(board.done, order);
    }

    #[test]
    fn a_busy_clipboard_is_tried_again_then_said() {
        let card = png(WIDTH, HEIGHT);
        let waited = Cell::new(Duration::ZERO);
        let wait = |time| waited.set(waited.get() + time);
        let mut freed = Told {
            busy: 3,
            ..Told::default()
        };
        assert_eq!(copy(&card, &mut freed, || true, wait), Ok(Copied::Whole));
        assert_eq!(waited.get(), Duration::from_millis(300));

        waited.set(Duration::ZERO);
        let mut held = Told {
            busy: 100,
            ..Told::default()
        };
        assert_eq!(copy(&card, &mut held, || true, wait), Err(BUSY.into()));
        assert_eq!(waited.get(), Duration::from_secs(1));
        // What another program has is not ours to close.
        assert!(!held.done.contains(&"close".to_owned()));
    }

    #[test]
    fn a_format_that_is_refused_does_not_hide_the_one_that_went_in() {
        let card = png(WIDTH, HEIGHT);
        let with = |refuses: &[Format]| {
            let mut board = Told {
                refuses: refuses.to_vec(),
                ..Told::default()
            };
            let copied = copy(&card, &mut board, || true, |_| ());
            assert_eq!(board.done.last().unwrap(), "close");
            (copied, board.holds())
        };
        assert_eq!(with(&[Format::Bitmap]), (Ok(Copied::Partly), 1));
        assert_eq!(with(&[Format::Png]), (Ok(Copied::Partly), 1));
        let (none, held) = with(&[Format::Png, Format::Bitmap]);
        let error = none.unwrap_err();
        assert!(error.contains("(5)") && error.contains("enregistrer"));
        assert_eq!(held, 0);
    }

    #[test]
    fn an_image_dropped_meanwhile_never_reaches_the_clipboard() {
        let card = png(WIDTH, HEIGHT);
        let mut board = Told::default();
        let copied = copy(&card, &mut board, || false, |_| ());
        assert_eq!(copied, Ok(Copied::Dropped));
        assert!(!board.done.contains(&"open".to_owned()));

        // A game is hidden while another program has it, while Windows gives it,
        // and while that program lets its own content go.
        for moment in ["wait", "open", "empty"] {
            let wanted = Rc::new(Cell::new(true));
            let hide = |at: &str| -> Option<Box<dyn Fn()>> {
                let wanted = Rc::clone(&wanted);
                (at == moment).then(|| Box::new(move || wanted.set(false)) as Box<dyn Fn()>)
            };
            let mut board = Told {
                busy: 1,
                on_open: hide("open"),
                on_empty: hide("empty"),
                ..Told::default()
            };
            let wait = |_| hide("wait").iter().for_each(|act| act());
            let copied = copy(&card, &mut board, || wanted.get(), wait);
            assert_eq!(copied, Ok(Copied::Dropped), "{moment}");
            assert_eq!(board.holds(), 0, "{moment}");
            let emptied = board.done.contains(&"empty".to_owned());
            assert_eq!(emptied, moment == "empty");
        }
    }

    #[test]
    fn a_format_never_follows_a_change() {
        let card = png(WIDTH, HEIGHT);
        for (refuses, copied, held) in [
            (vec![], Copied::Partly, 1),
            (vec![Format::Png], Copied::Dropped, 0),
        ] {
            let wanted = Rc::new(Cell::new(true));
            let hide = Rc::clone(&wanted);
            let mut board = Told {
                refuses,
                on_give: Some(Box::new(move || hide.set(false))),
                ..Told::default()
            };
            let said = copy(&card, &mut board, || wanted.get(), |_| ());
            assert_eq!((said, board.holds()), (Ok(copied), held));
        }
    }

    // Windows keeps one clipboard per window station. The test moves to another
    // one, so that it never replaces what the developer copied.
    #[cfg(windows)]
    static STATION: Mutex<()> = Mutex::new(());

    #[cfg(windows)]
    struct Private {
        own: windows::Win32::System::StationsAndDesktops::HWINSTA,
        station: windows::Win32::System::StationsAndDesktops::HWINSTA,
        entered: bool,
    }

    #[cfg(windows)]
    impl Private {
        fn enter() -> Self {
            use windows::Win32::System::StationsAndDesktops::{
                CreateWindowStationW, GetProcessWindowStation, SetProcessWindowStation,
            };
            use windows::core::PCWSTR;

            const ALL_ACCESS: u32 = 0x37F;
            // SAFETY: the station of the process is not ours to close, the new one is
            // closed by `drop`, whatever happens next.
            unsafe {
                let own = GetProcessWindowStation().unwrap();
                let station = CreateWindowStationW(PCWSTR::null(), 0, ALL_ACCESS, None).unwrap();
                let mut private = Self {
                    own,
                    station,
                    entered: false,
                };
                SetProcessWindowStation(station).unwrap();
                private.entered = true;
                private
            }
        }
    }

    #[cfg(windows)]
    impl Drop for Private {
        fn drop(&mut self) {
            use windows::Win32::System::StationsAndDesktops::{
                CloseWindowStation, SetProcessWindowStation,
            };
            if self.entered {
                // It can outlive the test. Never when not entered: it would be the
                // clipboard of the developer.
                let _ = Clipboard::new().and_then(|mut board| board.clear());
            }
            // SAFETY: both stations are still open, and only this closes the new one.
            unsafe {
                let back = SetProcessWindowStation(self.own);
                let closed = CloseWindowStation(self.station);
                if !std::thread::panicking() {
                    back.unwrap();
                    closed.unwrap();
                }
            }
        }
    }

    #[cfg(windows)]
    #[test]
    fn the_image_is_copied_at_its_full_size() {
        use windows::Win32::System::DataExchange::IsClipboardFormatAvailable;

        let _turn = STATION.lock().unwrap_or_else(PoisonError::into_inner);
        let _private = Private::enter();
        Clipboard::new().unwrap().clear().unwrap();

        let mut drawn = RgbaImage::from_pixel(WIDTH, HEIGHT, image::Rgba([43, 95, 138, 255]));
        drawn.put_pixel(3, 2, image::Rgba([250, 10, 20, 255]));
        let mut bytes = Cursor::new(Vec::new());
        drawn.write_to(&mut bytes, ImageFormat::Png).unwrap();
        let copied = copy(&bytes.into_inner(), &mut Windows, || true, |_| ());
        assert_eq!(copied, Ok(Copied::Whole));
        // SAFETY: it only asks.
        assert!(unsafe { IsClipboardFormatAvailable(17) }.is_ok());
        let read = Clipboard::new().unwrap().get_image().unwrap();
        assert_eq!((read.width, read.height), (1600, 900));
        assert!(read.bytes.as_ref() == drawn.as_raw().as_slice());
    }

    #[cfg(windows)]
    #[test]
    fn the_private_station_is_left_even_after_a_failure() {
        use windows::Win32::System::StationsAndDesktops::GetProcessWindowStation;

        // The other test of the clipboard changes the station of the process too.
        let _turn = STATION.lock().unwrap_or_else(PoisonError::into_inner);
        // SAFETY: it only asks.
        let own = || unsafe { GetProcessWindowStation() }.unwrap();
        let before = own();
        let failed = std::panic::catch_unwind(|| {
            let _private = Private::enter();
            assert_ne!(own(), before);
            panic!("on purpose");
        });
        assert!(failed.is_err());
        assert_eq!(own(), before);
    }
}

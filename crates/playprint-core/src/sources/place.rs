//! Whether a folder named by a store file may be opened at all.
//!
//! An unreachable server can hold a reader for a long time, so nothing is ever
//! asked of a network location. Only the spelling of the path, Windows' own
//! table of drives, and links read one by one from the drive tell which it is.

use std::path::{Component, Path, PathBuf};

const MAX_LINKS: usize = 16;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Place {
    Local,
    /// On another machine, or a device: never opened.
    Network,
    /// Its drive is absent, or it is not a full path: nothing can be said.
    Unknown,
}

impl Place {
    pub fn of(path: &Path) -> Self {
        follow(path, 0)
    }
}

enum Root {
    Drive(char),
    /// `\\?\Volume{...}`: a local disk without its letter.
    Volume,
    Network,
    None,
}

/// `path` has backslashes only.
fn root(path: &str) -> Root {
    let plain = path.strip_prefix(r"\\?\").unwrap_or(path);
    let mut chars = plain.chars();
    if let (Some(letter), Some(':'), Some('\\')) = (chars.next(), chars.next(), chars.next())
        && letter.is_ascii_alphabetic()
    {
        return Root::Drive(letter);
    }
    if !path.starts_with(r"\\") {
        return Root::None;
    }
    let volume = plain.len() < path.len() && plain.to_lowercase().starts_with("volume{");
    if volume { Root::Volume } else { Root::Network }
}

fn follow(path: &Path, links: usize) -> Place {
    if links > MAX_LINKS {
        return Place::Unknown;
    }
    let path = path.to_string_lossy().replace('/', "\\");
    match root(&path) {
        Root::Network => return Place::Network,
        Root::None => return Place::Unknown,
        Root::Volume => {}
        Root::Drive(letter) => match drive(letter, links) {
            Place::Local => {}
            other => return other,
        },
    }
    // Resolves `..` by spelling only. A reserved name becomes a device.
    let Ok(path) = std::path::absolute(path) else {
        return Place::Unknown;
    };
    if matches!(root(&path.to_string_lossy()), Root::Network | Root::None) {
        return Place::Network;
    }

    let mut parts = path.components();
    let mut at = PathBuf::new();
    while let Some(part) = parts.next() {
        let parent = at.clone();
        at.push(part);
        if !matches!(part, Component::Normal(_)) {
            continue;
        }
        // About the entry itself: a link is not followed here.
        let Ok(entry) = at.symlink_metadata() else {
            return Place::Local;
        };
        if entry.is_symlink() {
            return match at.read_link() {
                Ok(target) => follow(&parent.join(target).join(parts.as_path()), links + 1),
                Err(_) => Place::Unknown,
            };
        }
    }
    Place::Local
}

fn drive(letter: char, links: usize) -> Place {
    let Some(target) = system::device(letter) else {
        return Place::Unknown;
    };
    // A letter given to a folder by `subst`, maybe on the network.
    if let Some(folder) = target.strip_prefix(r"\??\") {
        return follow(Path::new(&format!(r"\\?\{folder}")), links + 1);
    }
    let device = target.to_lowercase();
    let shared = [
        r"\device\mup",
        r"\device\lanmanredirector",
        r"\device\webdavredirector",
    ];
    // `\Device\<redirector>\;X:...` is how a network drive is declared.
    if device.contains(r"\;") || shared.iter().any(|name| device.starts_with(name)) {
        return Place::Network;
    }
    if system::is_remote(letter) {
        return Place::Network;
    }
    // A local drive can keep its letter without a disk in it.
    if Path::new(&format!(r"{letter}:\")).exists() {
        Place::Local
    } else {
        Place::Unknown
    }
}

#[cfg(windows)]
mod system {
    use windows::Win32::Storage::FileSystem::{GetDriveTypeW, QueryDosDeviceW};
    use windows::core::{HSTRING, PCWSTR};

    const DRIVE_REMOTE: u32 = 4;

    /// What stands behind a drive letter. Reads a table, never the drive.
    pub fn device(letter: char) -> Option<String> {
        #[cfg(test)]
        if let Some(target) = super::tests::invented(letter) {
            return Some(target);
        }
        let mut buffer = [0u16; 1024];
        let name = HSTRING::from(format!("{letter}:"));
        // SAFETY: `name` ends with a zero and lives until the call returns.
        let length = unsafe { QueryDosDeviceW(PCWSTR(name.as_ptr()), Some(&mut buffer)) };
        if length == 0 {
            return None;
        }
        let end = buffer.iter().position(|unit| *unit == 0)?;
        Some(String::from_utf16_lossy(&buffer[..end]))
    }

    pub fn is_remote(letter: char) -> bool {
        let root = HSTRING::from(format!(r"{letter}:\"));
        // SAFETY: `root` ends with a zero and lives until the call returns.
        unsafe { GetDriveTypeW(PCWSTR(root.as_ptr())) == DRIVE_REMOTE }
    }
}

#[cfg(not(windows))]
mod system {
    pub fn device(_: char) -> Option<String> {
        None
    }
    pub fn is_remote(_: char) -> bool {
        false
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use std::cell::RefCell;

    use tempfile::TempDir;

    use super::*;
    use crate::sources::tests::free_drive;

    thread_local! {
        static INVENTED: RefCell<Vec<(char, String)>> = const { RefCell::new(Vec::new()) };
    }

    pub(super) fn invented(letter: char) -> Option<String> {
        INVENTED.with_borrow(|drives| {
            let drive = drives.iter().find(|(own, _)| *own == letter);
            drive.map(|(_, target)| target.clone())
        })
    }

    /// Gives a letter this PC does not use to a device, for this test only.
    /// Windows is not told. Returns the root, such as `Z:\`.
    pub(crate) fn invent_drive(target: &str) -> String {
        let root = free_drive();
        let letter = root.chars().next().unwrap();
        INVENTED.with_borrow_mut(|drives| {
            drives.retain(|(own, _)| *own != letter);
            drives.push((letter, target.into()));
        });
        root
    }

    pub(crate) fn network_drive() -> String {
        invent_drive(r"\Device\LanmanRedirector\;Z:0000000000012345\nas\jeux")
    }

    /// Every way to write a folder that must never be opened. The two device
    /// forms lead to `local`, which exists: they would be found if opened.
    pub(crate) fn refused(local: &Path) -> Vec<String> {
        let local = local.to_string_lossy();
        let mut all: Vec<String> = [
            r"\\nas\jeux\Etoile",
            r"\\nas\jeux",
            r"\\nas",
            "//nas/jeux/Etoile",
            r"\/nas\jeux/Etoile",
            r"\\?\UNC\nas\jeux\Etoile",
            r"\\?\unc\nas\jeux\Etoile",
            "//?/UNC/nas/jeux/Etoile",
            r"\\.\UNC\nas\jeux\Etoile",
            r"\\?\GLOBALROOT\Device\Mup\nas\jeux\Etoile",
        ]
        .map(String::from)
        .into();
        all.push(format!(r"\\.\{local}"));
        all.push(format!("//./{}", local.replace('\\', "/")));
        all.push(format!("{}Etoile", network_drive()));
        all
    }

    /// Makes a folder that leads to `target`, an NT path such as
    /// `\??\UNC\nas\jeux`. Windows' own command wants the target to exist.
    pub(crate) fn junction(link: &Path, target: &str) {
        use std::os::windows::{fs::OpenOptionsExt, io::AsRawHandle};
        use windows::Win32::Foundation::HANDLE;
        use windows::Win32::System::IO::DeviceIoControl;
        use windows::Win32::System::Ioctl::FSCTL_SET_REPARSE_POINT;

        const MOUNT_POINT: u32 = 0xA000_0003;
        const OPEN_FOLDER_ITSELF: u32 = 0x0220_0000;

        let target: Vec<u16> = target.encode_utf16().collect();
        let length = target.len() as u16 * 2;
        // Target, then an empty name to show. Each ends with a zero.
        let header = [length + 12, 0, 0, length, length + 2, 0];
        let units = header.into_iter().chain(target).chain([0, 0]);
        let mut data = MOUNT_POINT.to_le_bytes().to_vec();
        data.extend(units.flat_map(u16::to_le_bytes));

        std::fs::create_dir_all(link).unwrap();
        let folder = std::fs::OpenOptions::new()
            .write(true)
            .custom_flags(OPEN_FOLDER_ITSELF)
            .open(link)
            .unwrap();
        // SAFETY: `data` and the open folder outlive the call.
        unsafe {
            DeviceIoControl(
                HANDLE(folder.as_raw_handle()),
                FSCTL_SET_REPARSE_POINT,
                Some(data.as_ptr().cast()),
                data.len() as u32,
                None,
                0,
                None,
                None,
            )
        }
        .unwrap();
    }

    #[test]
    fn every_network_spelling_is_refused() {
        let folder = TempDir::new().unwrap();
        for path in refused(folder.path()) {
            assert_eq!(Place::of(Path::new(&path)), Place::Network, "{path}");
        }
    }

    #[test]
    fn local_folders_are_accepted_whether_or_not_they_exist() {
        let folder = TempDir::new().unwrap();
        let own = folder.path().to_string_lossy().into_owned();
        for path in [
            own.clone(),
            own.replace('\\', "/"),
            format!(r"\\?\{own}"),
            format!("//?/{}", own.replace('\\', "/")),
            format!(r"{own}\absent\deeper"),
            format!(r"{own}\a\..\b"),
        ] {
            assert_eq!(Place::of(Path::new(&path)), Place::Local, "{path}");
        }
    }

    #[test]
    fn an_absent_drive_or_an_incomplete_path_says_nothing() {
        for path in [
            &format!("{}Games", free_drive()),
            "",
            "Games",
            r"\Games",
            r"C:Games",
            r"\??\UNC\nas\jeux",
        ] {
            assert_eq!(Place::of(Path::new(path)), Place::Unknown, "{path}");
        }
    }

    #[test]
    fn what_stands_behind_a_letter_decides() {
        let folder = TempDir::new().unwrap();
        let own = folder.path().display();
        for (target, expected) in [
            (r"\Device\LanmanRedirector\;Z:01\nas\jeux", Place::Network),
            (r"\Device\WebDavRedirector\;Z:01\nas\dav", Place::Network),
            (r"\Device\Mup\nas\jeux", Place::Network),
            (r"\Device\VBoxMiniRdr\;Z:\vboxsvr\jeux", Place::Network),
            // `subst Z: \\nas\jeux`, then `subst Z: <local folder>`.
            (r"\??\UNC\nas\jeux", Place::Network),
            (&format!(r"\??\{own}"), Place::Local),
        ] {
            let root = invent_drive(target);
            let path = format!("{root}Game");
            assert_eq!(Place::of(Path::new(&path)), expected, "{target}");
        }
        // A letter that leads to itself.
        let root = invent_drive(&format!(r"\??\{}", free_drive()));
        assert_eq!(Place::of(Path::new(&root)), Place::Unknown);
    }

    #[test]
    fn a_link_is_judged_by_where_it_leads() {
        let folder = TempDir::new().unwrap();
        let real = folder.path().join("real");
        std::fs::create_dir_all(real.join("Game")).unwrap();
        let near = folder.path().join("near");
        junction(&near, &format!(r"\??\{}", real.display()));
        assert_eq!(Place::of(&near.join("Game")), Place::Local);
        assert!(near.join("Game").is_dir());
        let mapped = format!(r"\??\{}Jeux", network_drive());
        for (index, target) in [r"\??\UNC\nas\jeux", &mapped].into_iter().enumerate() {
            let far = folder.path().join(format!("far {index}"));
            junction(&far, target);
            assert_eq!(Place::of(&far), Place::Network, "{target}");
            assert_eq!(Place::of(&far.join("Game")), Place::Network, "{target}");
        }
        let turning = folder.path().join("turning");
        junction(&turning, &format!(r"\??\{}", turning.display()));
        assert_eq!(Place::of(&turning), Place::Unknown);
    }
}

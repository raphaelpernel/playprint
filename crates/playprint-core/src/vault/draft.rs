//! An image that is being saved, beside the file it becomes. What it holds may no
//! longer be wanted at any moment: nobody else can open it, and Windows deletes it
//! by itself if Playprint is killed.

use std::ffi::OsString;
use std::fs::{self, File, OpenOptions};
use std::io::{self, ErrorKind, Write};
use std::path::{Path, PathBuf};

use super::{ASIDE_NAMES, gone, is_taken};

pub(super) struct Draft {
    path: PathBuf,
    file: File,
}

impl Draft {
    /// Empty, under a name that nobody had.
    pub fn beside(target: &Path) -> io::Result<Self> {
        for number in 0..ASIDE_NAMES {
            let mut path = target.as_os_str().to_owned();
            path.push(format!(".{}-{number}.tmp", std::process::id()));
            let path = PathBuf::from(path);
            match alone().open(&path) {
                Ok(file) => {
                    // A disk that cannot do it still has `remove`.
                    let _ = windows::delete_at_the_end(&file, true);
                    return Ok(Self { path, file });
                }
                Err(error) if error.kind() == ErrorKind::NotFound || !is_taken(&path) => {
                    return Err(error);
                }
                Err(_) => {}
            }
        }
        Err(ErrorKind::AlreadyExists.into())
    }

    pub fn write(&mut self, image: &[u8]) -> io::Result<()> {
        self.file.write_all(image)
    }

    pub fn sync(&self) -> io::Result<()> {
        self.file.sync_all()
    }

    /// Gives it its name without ever closing it: nobody can read it before. Without
    /// `replace`, a file that is there wins, even one that has just come.
    pub fn place(&self, target: &Path, replace: bool) -> io::Result<()> {
        windows::delete_at_the_end(&self.file, false)?;
        windows::rename(&self.file, &self.path, target, replace)
    }

    /// `patiently` tries again what another program holds. Fails with its name.
    pub fn remove(
        self,
        patiently: impl FnOnce(&dyn Fn() -> io::Result<()>) -> io::Result<()>,
    ) -> Result<(), OsString> {
        let Self { path, file } = self;
        let _ = windows::delete_at_the_end(&file, true);
        drop(file);
        patiently(&|| gone(fs::remove_file(&path)))
            .map_err(|_| path.file_name().unwrap_or_default().to_owned())
    }
}

#[cfg(windows)]
fn alone() -> OpenOptions {
    use std::os::windows::fs::OpenOptionsExt;

    /// To write it, to wait for the disk, and to rename or delete it.
    const RIGHTS: u32 = 0x4000_0000 | 0x0001_0000;
    let mut options = OpenOptions::new();
    options
        .write(true)
        .create_new(true)
        .access_mode(RIGHTS)
        .share_mode(0);
    options
}

#[cfg(not(windows))]
fn alone() -> OpenOptions {
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    options
}

#[cfg(windows)]
mod windows {
    use std::ffi::c_void;
    use std::fs::File;
    use std::io;
    use std::mem::offset_of;
    use std::os::windows::{ffi::OsStrExt, io::AsRawHandle};
    use std::path::Path;

    use windows::Win32::Foundation::HANDLE;
    use windows::Win32::Storage::FileSystem::{
        FILE_DISPOSITION_INFO, FILE_INFO_BY_HANDLE_CLASS, FILE_RENAME_INFO, FileDispositionInfo,
        FileRenameInfo, SetFileInformationByHandle,
    };

    fn set(
        file: &File,
        class: FILE_INFO_BY_HANDLE_CLASS,
        data: &[u64],
        size: usize,
    ) -> io::Result<()> {
        assert!(size <= size_of_val(data));
        // SAFETY: `data` is aligned for both structures, holds `size` bytes, and
        // outlives the call, as the open file does.
        unsafe {
            SetFileInformationByHandle(
                HANDLE(file.as_raw_handle()),
                class,
                data.as_ptr().cast::<c_void>(),
                size as u32,
            )
        }
        .map_err(|error| io::Error::from_raw_os_error(error.code().0 & 0xFFFF))
    }

    /// Once closed, however Playprint ends. A power cut can still leave it.
    pub fn delete_at_the_end(file: &File, delete: bool) -> io::Result<()> {
        // Its only field is one byte.
        let data = [u64::from(delete)];
        set(
            file,
            FileDispositionInfo,
            &data,
            size_of::<FILE_DISPOSITION_INFO>(),
        )
    }

    pub fn rename(file: &File, _: &Path, target: &Path, replace: bool) -> io::Result<()> {
        let name: Vec<u8> = target
            .as_os_str()
            .encode_wide()
            .flat_map(u16::to_ne_bytes)
            .collect();
        let at = offset_of!(FILE_RENAME_INFO, FileName);
        // With the zero that ends the name, and never less than the structure.
        let size = (at + name.len() + 2).max(size_of::<FILE_RENAME_INFO>());
        let mut bytes = vec![0; size.next_multiple_of(8)];
        bytes[0] = u8::from(replace);
        let length = offset_of!(FILE_RENAME_INFO, FileNameLength);
        bytes[length..length + 4].copy_from_slice(&(name.len() as u32).to_ne_bytes());
        bytes[at..at + name.len()].copy_from_slice(&name);
        let data: Vec<u64> = bytes
            .as_chunks::<8>()
            .0
            .iter()
            .map(|part| u64::from_ne_bytes(*part))
            .collect();
        set(file, FileRenameInfo, &data, size)
    }
}

#[cfg(not(windows))]
mod windows {
    use std::fs::{self, File};
    use std::io;
    use std::path::Path;

    pub fn delete_at_the_end(_: &File, _: bool) -> io::Result<()> {
        Ok(())
    }

    pub fn rename(_: &File, from: &Path, target: &Path, replace: bool) -> io::Result<()> {
        if !replace && target.symlink_metadata().is_ok() {
            return Err(io::ErrorKind::AlreadyExists.into());
        }
        fs::rename(from, target)
    }
}

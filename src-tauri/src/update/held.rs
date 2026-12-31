//! The setup, between the moment it is written and the moment it runs.
//!
//! The file is kept open against writing and deletion, read again through that
//! same handle, and started from there: what runs is what was verified. A program
//! that runs as the player could still replace Playprint itself.

use std::fs::{File, OpenOptions};
use std::io::{self, Read, Write};
use std::os::windows::fs::OpenOptionsExt;
use std::path::PathBuf;
use std::process::{Child, Command};

use tempfile::TempDir;
use windows::Win32::Storage::FileSystem::FILE_SHARE_READ;

pub struct Held {
    // Closed before its folder is deleted.
    file: File,
    path: PathBuf,
    _folder: TempDir,
}

impl Held {
    pub fn write(name: &str, bytes: &[u8]) -> io::Result<Self> {
        let folder = tempfile::Builder::new().prefix("playprint-").tempdir()?;
        let path = folder.path().join(name);
        let mut new = File::create_new(&path)?;
        new.write_all(bytes)?;
        new.sync_all()?;
        drop(new);
        // Windows refuses to run a file that is open for writing: it is opened
        // again, and whatever happened in between is seen by `read`.
        let file = OpenOptions::new()
            .read(true)
            .share_mode(FILE_SHARE_READ.0)
            .open(&path)?;
        Ok(Self {
            file,
            path,
            _folder: folder,
        })
    }

    /// What will run.
    pub fn read(&self) -> io::Result<Vec<u8>> {
        let mut bytes = Vec::new();
        (&self.file).read_to_end(&mut bytes)?;
        Ok(bytes)
    }

    pub fn start(&self, arguments: &[&str]) -> io::Result<Child> {
        Command::new(&self.path).args(arguments).spawn()
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;

    /// A program of Windows that shows nothing.
    fn harmless() -> Vec<u8> {
        let system = std::env::var("SystemRoot").unwrap();
        fs::read(format!(r"{system}\System32\cmd.exe")).unwrap()
    }

    #[test]
    fn what_is_held_cannot_be_changed_and_still_runs() {
        let program = harmless();
        let held = Held::write("essai.exe", &program).unwrap();
        assert!(held.read().unwrap() == program);
        let folder = held.path.parent().unwrap().to_path_buf();
        assert!(fs::write(&held.path, "autre").is_err());
        assert!(OpenOptions::new().append(true).open(&held.path).is_err());
        assert!(fs::remove_file(&held.path).is_err());
        assert!(fs::rename(&held.path, folder.join("autre.exe")).is_err());
        let elsewhere = folder.with_extension("autre");
        assert!(fs::rename(&folder, elsewhere).is_err());

        let mut child = held.start(&["/d", "/c", "exit 7"]).unwrap();
        assert_eq!(child.wait().unwrap().code(), Some(7));
        assert!(fs::read(&held.path).unwrap() == program);
        // Not started, or refused: nothing is left.
        drop(held);
        assert!(!folder.exists());
    }

    #[test]
    fn what_is_not_a_program_does_not_start() {
        let held = Held::write("essai.exe", b"rien").unwrap();
        assert!(held.start(&[]).is_err());
    }
}

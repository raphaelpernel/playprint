//! The setup, between the moment it is written and the moment it runs.
//!
//! The file is kept open against writing and deletion, read again through that
//! same handle, and started from there: what runs is what was verified. A program
//! that runs as the player could still replace Playprint itself.
//!
//! Starting is not enough to leave the player to it: the setup says that it is
//! under way through an event of Windows, whose name it is given
//! (`installer/hooks.nsh`). Without that sign it is ended, and Playprint stays.

use std::fs::{File, OpenOptions};
use std::io::{self, Read, Write};
use std::os::windows::fs::OpenOptionsExt;
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::path::PathBuf;
use std::process::{Child, Command};
use std::time::Duration;

use tempfile::TempDir;
use windows::Win32::Foundation::{HANDLE, WAIT_OBJECT_0, WAIT_TIMEOUT};
use windows::Win32::Storage::FileSystem::FILE_SHARE_READ;
use windows::Win32::System::Threading::{CreateEventW, WaitForMultipleObjects};
use windows::core::HSTRING;

pub struct Held {
    // Closed before its folder is deleted.
    file: File,
    path: PathBuf,
    _folder: TempDir,
}

/// What became of a program that was started.
#[derive(Debug)]
pub enum Start {
    /// It gave the sign, and still runs.
    UnderWay(Child),
    /// It ended by itself, with this code.
    Ended(Option<i32>),
    /// It never gave the sign, and was ended.
    Silent,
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

    /// Comes back with the sign, the end of the program, or its end by force
    /// once `patience` is over. `arguments` gets the name of the event to set.
    pub fn start(
        &self,
        patience: Duration,
        arguments: impl FnOnce(&str) -> Vec<String>,
    ) -> io::Result<Start> {
        // Chosen at random with the folder: nobody else has it.
        let name = self.path.parent().and_then(|folder| folder.file_name());
        let name = name.unwrap_or_default().to_string_lossy();
        // SAFETY: the name outlives the call, and the handle is only owned here.
        let sign = unsafe {
            let sign = CreateEventW(None, true, false, &HSTRING::from(&*name))?;
            OwnedHandle::from_raw_handle(sign.0)
        };
        let mut child = Command::new(&self.path).args(arguments(&name)).spawn()?;
        let both = [sign.as_raw_handle(), child.as_raw_handle()].map(HANDLE);
        let patience = u32::try_from(patience.as_millis()).unwrap_or(u32::MAX - 1);
        // SAFETY: both handles stay open until the end of the call.
        let first = unsafe { WaitForMultipleObjects(&both, false, patience) };
        // Also after the sign: it may have given it and died.
        if first != WAIT_TIMEOUT
            && let Some(status) = child.try_wait()?
        {
            return Ok(Start::Ended(status.code()));
        }
        if first == WAIT_OBJECT_0 {
            return Ok(Start::UnderWay(child));
        }
        // Too late, or Windows does not say: never two programs at work.
        child.kill()?;
        child.wait()?;
        Ok(Start::Silent)
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::time::Instant;

    use super::*;

    const LONG: Duration = Duration::from_secs(20);

    /// A program of Windows that shows nothing.
    fn harmless(name: &str) -> Vec<u8> {
        let system = std::env::var("SystemRoot").unwrap();
        fs::read(format!(r"{system}\System32\{name}")).unwrap()
    }

    fn told(arguments: &[&str]) -> Vec<String> {
        arguments.iter().map(ToString::to_string).collect()
    }

    #[test]
    fn what_is_held_cannot_be_changed_and_still_runs() {
        let program = harmless("cmd.exe");
        let held = Held::write("essai.exe", &program).unwrap();
        assert!(held.read().unwrap() == program);
        let folder = held.path.parent().unwrap().to_path_buf();
        assert!(fs::write(&held.path, "autre").is_err());
        assert!(OpenOptions::new().append(true).open(&held.path).is_err());
        assert!(fs::remove_file(&held.path).is_err());
        assert!(fs::rename(&held.path, folder.join("autre.exe")).is_err());
        let elsewhere = folder.with_extension("autre");
        assert!(fs::rename(&folder, elsewhere).is_err());

        let start = held.start(LONG, |_| told(&["/d", "/c", "exit 7"]));
        assert!(matches!(start.unwrap(), Start::Ended(Some(7))));
        assert!(fs::read(&held.path).unwrap() == program);
        // Not started, or refused: nothing is left.
        drop(held);
        assert!(!folder.exists());
    }

    #[test]
    fn what_is_not_a_program_does_not_start() {
        let held = Held::write("essai.exe", b"rien").unwrap();
        assert!(held.start(LONG, |_| Vec::new()).is_err());
    }

    #[test]
    fn a_program_that_never_answers_is_ended() {
        let held = Held::write("essai.exe", &harmless("PING.EXE")).unwrap();
        let folder = held.path.parent().unwrap().to_path_buf();
        let since = Instant::now();
        let patience = Duration::from_millis(600);
        let start = held.start(patience, |_| told(&["-n", "60", "127.0.0.1"]));
        assert!(matches!(start.unwrap(), Start::Silent));
        assert!(since.elapsed() >= patience && since.elapsed() < LONG / 2);
        // Windows keeps the file of a program that runs.
        drop(held);
        assert!(!folder.exists());
    }

    /// Gives the sign as the setup does, then stays for a moment.
    fn signs(name: &str, then: &str) -> Vec<String> {
        let set = format!("[Threading.EventWaitHandle]::OpenExisting('{name}').Set();{then}");
        let shell = ["/d", "/c", "powershell", "-NoProfile", "-Command"];
        [told(&shell), vec![set]].concat()
    }

    #[test]
    fn a_program_that_answers_is_let_go() {
        let held = Held::write("essai.exe", &harmless("cmd.exe")).unwrap();
        let start = held.start(LONG, |name| signs(name, "Start-Sleep(3)"));
        let Start::UnderWay(mut child) = start.unwrap() else {
            panic!("not under way");
        };
        assert!(child.try_wait().unwrap().is_none(), "it goes on alone");
        assert!(child.wait().unwrap().success());
    }

    #[test]
    fn two_starts_never_share_their_sign() {
        let one = Held::write("essai.exe", b"").unwrap();
        let two = Held::write("essai.exe", b"").unwrap();
        assert_ne!(one.path.parent(), two.path.parent());
    }
}

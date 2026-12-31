//! The setup, from the moment it is written to the moment it is let go.
//!
//! The file is kept open against writing and deletion, read again through that
//! same handle, and started from there: what runs is what was verified. A program
//! that runs as the player could still replace Playprint itself.
//!
//! Then the two sides agree, with two events that have no name and that only the
//! setup is given (`Signals`): there is nothing to find, to take or to imitate.
//!
//! - `ready`: the setup did all that can refuse, and wrote nothing.
//! - `decision`: a token that Windows gives once. Playprint takes it to authorize
//!   the setup (`Running::authorize`), the setup takes it to give up
//!   (`installer/hooks.nsh`). Whoever comes second knows it: the two sides can
//!   never decide differently.
//!
//! The setup writes nothing before Playprint has ended. Until it is authorized, it
//! ends with all that it started (`Drop`).

use std::fs::{File, OpenOptions};
use std::io::{self, Read, Write};
use std::os::windows::fs::OpenOptionsExt;
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::path::{Path, PathBuf};
use std::thread;
use std::time::{Duration, Instant};

use tempfile::TempDir;
use windows::Win32::Foundation::{
    HANDLE, HANDLE_FLAG_INHERIT, HANDLE_FLAGS, SetHandleInformation, WAIT_OBJECT_0,
};
use windows::Win32::Storage::FileSystem::FILE_SHARE_READ;
use windows::Win32::System::JobObjects::{
    AssignProcessToJobObject, CreateJobObjectW, JOBOBJECT_BASIC_ACCOUNTING_INFORMATION,
    JobObjectBasicAccountingInformation, QueryInformationJobObject, TerminateJobObject,
};
use windows::Win32::System::Threading::{
    CREATE_NO_WINDOW, CREATE_SUSPENDED, CreateEventW, CreateProcessW,
    DeleteProcThreadAttributeList, EXTENDED_STARTUPINFO_PRESENT, GetCurrentProcess,
    GetCurrentProcessId, GetExitCodeProcess, InitializeProcThreadAttributeList,
    LPPROC_THREAD_ATTRIBUTE_LIST, OpenProcess, PROC_THREAD_ATTRIBUTE_HANDLE_LIST,
    PROCESS_INFORMATION, PROCESS_SYNCHRONIZE, ResumeThread, STARTUPINFOEXW, STARTUPINFOW, SetEvent,
    TerminateProcess, UpdateProcThreadAttribute, WaitForMultipleObjects, WaitForSingleObject,
};
use windows::core::{HSTRING, PCWSTR, PWSTR};

/// For what was ended by force to be gone.
const END_PATIENCE: Duration = Duration::from_secs(10);
/// How long nothing may have been observed when the setup is authorized.
const HELD_LIMIT: Duration = Duration::from_secs(2);
/// From the authorization to the end of this Playprint. Far less than CLOSING_MS in
/// `installer/hooks.nsh`, after which the setup gives up.
const END_LIMIT: Duration = Duration::from_secs(5);

pub struct Held {
    // Closed before its folder is deleted.
    file: File,
    path: PathBuf,
    _folder: TempDir,
}

/// What the setup is given, as the numbers that Windows knows them by in it.
pub struct Signals {
    pub ready: usize,
    pub decision: usize,
    /// This Playprint, only to see it end.
    pub ending: usize,
}

/// A program at work, that waits to be authorized.
pub struct Running {
    /// It, and all that it starts.
    job: OwnedHandle,
    process: OwnedHandle,
    ready: OwnedHandle,
    decision: OwnedHandle,
    is_authorized: bool,
    // Windows keeps the file of a program that runs: dropped after `drop`.
    _held: Held,
}

/// Why a program is not left to go on.
#[derive(Debug, PartialEq, Eq)]
pub enum Stop {
    /// It ended by itself, with this code.
    Ended(u32),
    /// It did not answer in time, or gave up.
    Silent,
    /// Playprint itself was too slow.
    Late,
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

    /// Starts it, with what `arguments` makes of its signals. `ending` is the
    /// program whose end the setup waits for.
    pub fn start(
        self,
        ending: &OwnedHandle,
        arguments: impl FnOnce(&Signals) -> String,
    ) -> io::Result<Running> {
        let (ready, decision) = (event(false)?, event(true)?);
        let given = [handle(&ready), handle(&decision), handle(ending)];
        let [ready_number, decision_number, ending_number] =
            given.map(|handle| handle.0.expose_provenance());
        let arguments = arguments(&Signals {
            ready: ready_number,
            decision: decision_number,
            ending: ending_number,
        });
        // SAFETY: no attribute and no name, and the handle is only owned here.
        let job = unsafe { OwnedHandle::from_raw_handle(CreateJobObjectW(None, None)?.0) };
        let line = format!("\"{}\" {arguments}", self.path.display());
        let (process, thread) = suspended(&self.path, &line, &given)?;
        // SAFETY: both handles are open.
        if let Err(error) = unsafe { AssignProcessToJobObject(handle(&job), handle(&process)) } {
            // SAFETY: the same. It did not run yet, and never will.
            unsafe { TerminateProcess(handle(&process), 1)? };
            return Err(error.into());
        }
        let running = Running {
            job,
            process,
            ready,
            decision,
            is_authorized: false,
            _held: self,
        };
        // SAFETY: the thread is open, and suspended since it was made.
        if unsafe { ResumeThread(handle(&thread)) } == u32::MAX {
            return Err(io::Error::last_os_error());
        }
        Ok(running)
    }
}

impl Running {
    /// Waits for it to be ready. Nothing is decided yet.
    pub fn wait_until_ready(&self, patience: Duration) -> Result<(), Stop> {
        let both = [handle(&self.ready), handle(&self.process)];
        // SAFETY: both handles stay open until the end of the call.
        let first = unsafe { WaitForMultipleObjects(&both, false, millis(patience)) };
        // It may have been ready, and died.
        match self.ended() {
            Some(code) => Err(Stop::Ended(code)),
            None if first == WAIT_OBJECT_0 => Ok(()),
            None => Err(Stop::Silent),
        }
    }

    /// The only point of decision: once this is `Ok`, this Playprint has to end at
    /// once, and the setup goes on. Else the setup changes nothing.
    ///
    /// Nothing is observed since `held`: too long ago, a game may have been missed,
    /// and nothing is authorized. `last` is done once the decision is taken. If this
    /// Playprint wakes up too late after that, the setup may be about to give up or
    /// may have done so: it stays open, and the caller ends the setup.
    pub fn authorize(&mut self, held: Instant, last: impl FnOnce()) -> Result<(), Stop> {
        if held.elapsed() > HELD_LIMIT {
            return Err(Stop::Late);
        }
        // Before the decision: the setup waits for our end from there at least.
        let since = Instant::now();
        let is_taken = take(&self.decision);
        last();
        // Dead, it wrote nothing: it was still waiting for our end.
        if let Some(code) = self.ended() {
            return Err(Stop::Ended(code));
        }
        if !is_taken {
            return Err(Stop::Silent);
        }
        if since.elapsed() > END_LIMIT {
            // Given back at once, for the player may close Playprint before `end`,
            // which does it again and says if it fails.
            // SAFETY: the event is open.
            let _ = unsafe { SetEvent(handle(&self.decision)) };
            return Err(Stop::Late);
        }
        self.is_authorized = true;
        Ok(())
    }

    fn ended(&self) -> Option<u32> {
        let process = handle(&self.process);
        // SAFETY: the process is open, and `code` lives through the call.
        unsafe {
            if WaitForSingleObject(process, 0) != WAIT_OBJECT_0 {
                return None;
            }
            let mut code = 0;
            let read = GetExitCodeProcess(process, &raw mut code);
            Some(read.map_or(1, |()| code))
        }
    }

    /// Ends it and all that it started, in a bounded time, or says that Windows
    /// could not.
    pub fn end(&mut self) -> io::Result<()> {
        // Given back if it was taken: a setup that would survive this must not go
        // on once this Playprint is closed.
        // SAFETY: both handles are open.
        let ended = unsafe {
            SetEvent(handle(&self.decision)).and_then(|()| TerminateJobObject(handle(&self.job), 1))
        };
        let limit = Instant::now() + END_PATIENCE;
        while count_of(&self.job)? > 0 {
            if Instant::now() > limit {
                ended?;
                return Err(io::ErrorKind::TimedOut.into());
            }
            thread::sleep(Duration::from_millis(10));
        }
        // Its file is only free once Windows is done with it.
        // SAFETY: the process is open.
        unsafe { WaitForSingleObject(handle(&self.process), millis(END_PATIENCE)) };
        Ok(())
    }
}

impl Drop for Running {
    fn drop(&mut self) {
        if !self.is_authorized
            && let Err(error) = self.end()
        {
            eprintln!("The setup could not be ended ({error})");
        }
    }
}

/// How many of its programs still run.
fn count_of(job: &OwnedHandle) -> io::Result<u32> {
    let mut all = JOBOBJECT_BASIC_ACCOUNTING_INFORMATION::default();
    // SAFETY: `all` is what this question fills, with its size.
    unsafe {
        QueryInformationJobObject(
            Some(handle(job)),
            JobObjectBasicAccountingInformation,
            (&raw mut all).cast(),
            size_of_val(&all) as u32,
            None,
        )?;
    }
    Ok(all.ActiveProcesses)
}

/// This Playprint, for the setup to see it end.
pub fn own_process() -> io::Result<OwnedHandle> {
    // SAFETY: the handle is only owned here.
    unsafe {
        let own = OpenProcess(PROCESS_SYNCHRONIZE, false, GetCurrentProcessId())?;
        Ok(OwnedHandle::from_raw_handle(own.0))
    }
}

/// Everything is saved. An ordinary exit first waits for what other threads may be
/// holding, and could never come.
pub fn end_now() -> ! {
    // SAFETY: this is the end of this process.
    unsafe {
        let _ = TerminateProcess(GetCurrentProcess(), 0);
    }
    std::process::exit(0)
}

/// Without a name: nothing can be there before, and nobody else can open it.
/// `is_token`: set, for the first who takes it.
fn event(is_token: bool) -> io::Result<OwnedHandle> {
    // SAFETY: the handle is only owned here.
    unsafe {
        let event = CreateEventW(None, !is_token, is_token, None)?;
        Ok(OwnedHandle::from_raw_handle(event.0))
    }
}

/// Windows answers yes once, whoever asks, and in whatever order.
fn take(decision: &OwnedHandle) -> bool {
    // SAFETY: the handle is open.
    unsafe { WaitForSingleObject(handle(decision), 0) == WAIT_OBJECT_0 }
}

fn handle(owned: &OwnedHandle) -> HANDLE {
    HANDLE(owned.as_raw_handle())
}

fn millis(patience: Duration) -> u32 {
    // The last value would mean "for ever".
    u32::try_from(patience.as_millis()).unwrap_or(u32::MAX - 1)
}

/// The program and its first thread, that does not run yet. It gets the handles of
/// `given` and no other one of this process.
fn suspended(path: &Path, line: &str, given: &[HANDLE]) -> io::Result<(OwnedHandle, OwnedHandle)> {
    let mut size = 0;
    // SAFETY: only asks for the size, which it says by an error.
    let _ = unsafe { InitializeProcThreadAttributeList(None, 1, None, &raw mut size) };
    let mut room = vec![0_usize; size.div_ceil(size_of::<usize>())];
    let list = LPPROC_THREAD_ATTRIBUTE_LIST(room.as_mut_ptr().cast());
    let inherit = |flags: HANDLE_FLAGS| {
        // SAFETY: the handles of `given` are open.
        let set =
            |own: &HANDLE| unsafe { SetHandleInformation(*own, HANDLE_FLAG_INHERIT.0, flags) };
        given.iter().try_for_each(set)
    };
    let (path, mut line) = (HSTRING::from(path), wide(line));
    let mut made = PROCESS_INFORMATION::default();
    // SAFETY: `room` has the size that Windows asked for. It, `given`, the path and
    // the line live until the list is deleted. The two handles are only owned here.
    unsafe {
        InitializeProcThreadAttributeList(Some(list), 1, None, &raw mut size)?;
        let started = UpdateProcThreadAttribute(
            list,
            0,
            PROC_THREAD_ATTRIBUTE_HANDLE_LIST as usize,
            Some(given.as_ptr().cast()),
            size_of_val(given),
            None,
            None,
        )
        .and_then(|()| inherit(HANDLE_FLAG_INHERIT))
        .and_then(|()| {
            let start = STARTUPINFOEXW {
                StartupInfo: STARTUPINFOW {
                    cb: size_of::<STARTUPINFOEXW>() as u32,
                    ..Default::default()
                },
                lpAttributeList: list,
            };
            CreateProcessW(
                PCWSTR(path.as_ptr()),
                Some(PWSTR(line.as_mut_ptr())),
                None,
                None,
                true,
                // No console: only the tests start a program that has one.
                CREATE_SUSPENDED | EXTENDED_STARTUPINFO_PRESENT | CREATE_NO_WINDOW,
                None,
                None,
                &raw const start.StartupInfo,
                &raw mut made,
            )
        });
        // No other program that Playprint starts from now on may have them.
        let kept = inherit(HANDLE_FLAGS(0));
        DeleteProcThreadAttributeList(list);
        started?;
        let made = (
            OwnedHandle::from_raw_handle(made.hProcess.0),
            OwnedHandle::from_raw_handle(made.hThread.0),
        );
        if let Err(error) = kept {
            TerminateProcess(handle(&made.0), 1)?;
            return Err(error.into());
        }
        Ok(made)
    }
}

fn wide(line: &str) -> Vec<u16> {
    line.encode_utf16().chain([0]).collect()
}

#[cfg(test)]
mod tests;

//! Foreground observation on real Windows.
//!
//! Only four facts are read: which process owns the foreground window, its
//! executable path, whether it still runs, and whether the session is locked.
//! No window title is read here, see `open_windows`. The files of the other
//! programs are only read by `programs`, when the player installs an update.

use windows::Win32::Foundation::{
    CloseHandle, ERROR_ACCESS_DENIED, FILETIME, HANDLE, STILL_ACTIVE,
};
use windows::Win32::System::ProcessStatus::EnumProcesses;
use windows::Win32::System::RemoteDesktop::{
    WTS_CURRENT_SESSION, WTSFreeMemory, WTSINFOEXW, WTSQuerySessionInformationW, WTSSessionInfoEx,
};
use windows::Win32::System::Threading::{
    GetExitCodeProcess, GetProcessTimes, OpenProcess, PROCESS_NAME_WIN32,
    PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW,
};
use windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId};
use windows::core::PWSTR;

use crate::observe::{Foreground, Observer, ProcessId};

#[derive(Default)]
pub struct WindowsObserver;

impl Observer for WindowsObserver {
    fn foreground(&mut self) -> Foreground {
        // SAFETY: no arguments; a null window is handled below.
        let window = unsafe { GetForegroundWindow() };
        if window.is_invalid() {
            return Foreground::None;
        }
        let mut pid = 0;
        // SAFETY: `pid` outlives the call. A window destroyed meanwhile gives 0.
        unsafe { GetWindowThreadProcessId(window, Some(&mut pid)) };
        if pid == 0 {
            return Foreground::None;
        }
        identify(pid)
    }

    fn is_running(&mut self, id: ProcessId) -> bool {
        // Any failure means it can no longer be proven to be the same process.
        Process::open(id.pid)
            .is_ok_and(|process| process.is_active() && process.created() == Ok(id.created))
    }

    fn session_locked(&mut self) -> Option<bool> {
        locked_from(session_flags()?)
    }

    fn programs(&mut self) -> Option<Vec<String>> {
        let paths = process_ids()?
            .into_iter()
            .filter_map(|pid| match identify(pid) {
                Foreground::Process { path, .. } => Some(path),
                _ => None,
            });
        Some(paths.collect())
    }
}

/// `None` if Windows refuses: an empty list would mean that nothing runs.
fn process_ids() -> Option<Vec<u32>> {
    let mut ids = vec![0u32; 1_024];
    loop {
        let size = size_of_val(&*ids) as u32;
        let mut written = 0;
        // SAFETY: `size` is the size of `ids`, and both outlive the call.
        if unsafe { EnumProcesses(ids.as_mut_ptr(), size, &mut written) }.is_err() {
            return None;
        }
        if written < size {
            ids.truncate(written as usize / size_of::<u32>());
            // This program at least is running.
            return Some(ids).filter(|ids| !ids.is_empty());
        }
        // Full: there may be more of them.
        ids.resize(ids.len() * 2, 0);
    }
}

/// `WTS_SESSIONSTATE_LOCK` and `WTS_SESSIONSTATE_UNLOCK`; anything else means
/// that Windows does not know.
fn locked_from(flags: i32) -> Option<bool> {
    match flags {
        0 => Some(true),
        1 => Some(false),
        _ => None,
    }
}

/// Windows answers with more about the session, such as the account name. Only
/// the flags are read, and the answer is freed at once.
fn session_flags() -> Option<i32> {
    let mut answer = PWSTR::null();
    let mut size = 0;
    // SAFETY: both pointers outlive the call.
    unsafe {
        WTSQuerySessionInformationW(
            None,
            WTS_CURRENT_SESSION,
            WTSSessionInfoEx,
            &mut answer,
            &mut size,
        )
    }
    .ok()?;
    let info = answer.0.cast::<WTSINFOEXW>();
    // SAFETY: read only if Windows returned a whole structure, of level 1.
    let flags = unsafe {
        (!info.is_null() && size as usize >= size_of::<WTSINFOEXW>() && (*info).Level == 1)
            .then(|| (*info).Data.WTSInfoExLevel1.SessionFlags)
    };
    // SAFETY: allocated by Windows for this call, and not used afterwards.
    unsafe { WTSFreeMemory(answer.0.cast()) };
    flags
}

pub(crate) fn identify(pid: u32) -> Foreground {
    let read = || -> windows::core::Result<Foreground> {
        let process = Process::open(pid)?;
        Ok(Foreground::Process {
            id: ProcessId {
                pid,
                created: process.created()?,
            },
            path: process.path()?,
        })
    };
    match read() {
        Ok(found) => found,
        Err(error) if error.code() == ERROR_ACCESS_DENIED.to_hresult() => Foreground::Denied,
        Err(_) => Foreground::None,
    }
}

/// A process handle with the smallest useful right, closed on drop.
struct Process(HANDLE);

impl Process {
    fn open(pid: u32) -> windows::core::Result<Self> {
        // SAFETY: plain values; the returned handle is owned by the guard.
        unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) }.map(Self)
    }

    fn created(&self) -> windows::core::Result<u64> {
        let mut created = FILETIME::default();
        let (mut exited, mut kernel, mut user) = Default::default();
        // SAFETY: the handle is open and every pointer outlives the call.
        unsafe { GetProcessTimes(self.0, &mut created, &mut exited, &mut kernel, &mut user) }?;
        Ok((u64::from(created.dwHighDateTime) << 32) | u64::from(created.dwLowDateTime))
    }

    fn is_active(&self) -> bool {
        let mut code = 0;
        // SAFETY: the handle is open and `code` outlives the call.
        unsafe { GetExitCodeProcess(self.0, &mut code) }.is_ok() && code == STILL_ACTIVE.0 as u32
    }

    fn path(&self) -> windows::core::Result<String> {
        // Longest path Windows accepts, so a deep install folder still matches.
        let mut buffer = vec![0u16; 32_768];
        let mut length = buffer.len() as u32;
        // SAFETY: `length` is the buffer's real capacity.
        unsafe {
            QueryFullProcessImageNameW(
                self.0,
                PROCESS_NAME_WIN32,
                PWSTR(buffer.as_mut_ptr()),
                &mut length,
            )
        }?;
        Ok(String::from_utf16_lossy(&buffer[..length as usize]))
    }
}

impl Drop for Process {
    fn drop(&mut self) {
        // SAFETY: the handle is owned by this guard and closed only here.
        let _ = unsafe { CloseHandle(self.0) };
    }
}

#[cfg(test)]
mod tests {
    use std::process::{Child, Command, Stdio};

    use super::*;
    use crate::path::{keys_for, normalize};

    fn child() -> Child {
        // Waits on its standard input, so it lives until it is killed.
        Command::new("cmd.exe")
            .arg("/k")
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .spawn()
            .unwrap()
    }

    fn id_of(pid: u32) -> ProcessId {
        match identify(pid) {
            Foreground::Process { id, .. } => id,
            _ => panic!("process {pid} should be readable"),
        }
    }

    #[test]
    fn reads_the_real_path_of_a_process() {
        let Foreground::Process { path, .. } = identify(std::process::id()) else {
            panic!("own process should be readable");
        };
        let expected = keys_for(&std::env::current_exe().unwrap()).unwrap();
        assert!(expected.contains(&normalize(&path)));
    }

    #[test]
    fn follows_the_life_of_a_process() {
        let mut child = child();
        let id = id_of(child.id());
        let mut observer = WindowsObserver;
        assert!(observer.is_running(id));
        let reused = ProcessId {
            created: id.created + 1,
            ..id
        };
        assert!(!observer.is_running(reused));
        child.kill().unwrap();
        child.wait().unwrap();
        assert!(!observer.is_running(id));
    }

    #[test]
    fn a_program_without_a_window_is_among_those_that_run() {
        let own = keys_for(&std::env::current_exe().unwrap()).unwrap();
        let programs = WindowsObserver.programs().unwrap();
        assert!(programs.iter().any(|path| own.contains(&normalize(path))));
    }

    #[test]
    fn windows_tells_whether_the_session_is_locked() {
        // Either answer is right: the tests may run while the PC is locked.
        assert!(WindowsObserver.session_locked().is_some());
        assert_eq!([0, 1, -1].map(locked_from), [Some(true), Some(false), None]);
    }

    #[test]
    fn a_protected_process_is_denied_and_a_missing_one_is_absent() {
        // 4 is the Windows kernel process: it has no readable path.
        assert!(!matches!(identify(4), Foreground::Process { .. }));
        assert!(matches!(identify(u32::MAX - 3), Foreground::None));
    }
}

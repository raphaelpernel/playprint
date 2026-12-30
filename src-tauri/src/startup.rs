//! "Ouvrir Playprint au démarrage de Windows", for the current user only.
//!
//! The entry is named after the product, so each identity has its own. What
//! Windows does with it is read again each time: the player can also turn it off
//! in Windows' own settings, and Playprint never overrides that.

use std::fmt;
use std::path::Path;

use serde::Serialize;

/// Said by Windows when it starts Playprint: it then stays out of sight.
pub const HIDDEN: &str = "--hidden";

/// Windows does not read a longer command.
const MAX_COMMAND: usize = 260;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum State {
    On,
    Off,
    /// The entry is there, and Windows was told not to follow it.
    Blocked,
}

/// Windows refused to read or write.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Refused;

impl fmt::Display for Refused {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        out.write_str("Windows n'a pas accepté ce changement. Réessaie dans un instant.")
    }
}

/// The list Windows follows when the player's session opens.
pub trait Entries: Send + Sync {
    fn command(&self, name: &str) -> Result<Option<String>, Refused>;
    /// Whether Windows' own settings turned this entry off.
    fn is_blocked(&self, name: &str) -> Result<bool, Refused>;
    fn write(&self, name: &str, command: &str) -> Result<(), Refused>;
    fn remove(&self, name: &str) -> Result<(), Refused>;
}

pub struct Startup {
    name: String,
    command: String,
    entries: Box<dyn Entries>,
}

impl Startup {
    pub fn new(name: &str, app: &Path, entries: Box<dyn Entries>) -> Self {
        Self {
            name: name.to_owned(),
            command: format!("\"{}\" {HIDDEN}", app.display()),
            entries,
        }
    }

    pub fn state(&self) -> Result<State, String> {
        self.read().map_err(|_| {
            "Windows n'a pas dit si Playprint s'ouvre au démarrage. Réessaie dans un instant."
                .into()
        })
    }

    fn read(&self) -> Result<State, Refused> {
        // An entry that starts another file does not open this Playprint.
        let ours = self
            .entries
            .command(&self.name)?
            .is_some_and(|command| command.eq_ignore_ascii_case(&self.command));
        Ok(if !ours {
            State::Off
        } else if self.entries.is_blocked(&self.name)? {
            State::Blocked
        } else {
            State::On
        })
    }

    /// Succeeds only if Windows now does what was asked.
    pub fn set(&self, on: bool) -> Result<(), String> {
        let refused = |error: Refused| error.to_string();
        if !on {
            self.entries.remove(&self.name).map_err(refused)?;
        } else if self.read() != Ok(State::Blocked) {
            if self.command.encode_utf16().count() > MAX_COMMAND {
                return Err("Playprint est installé dans un dossier au nom trop long pour que Windows l'ouvre au démarrage.".into());
            }
            // Written even if Windows then blocks it: that is what makes it
            // appear in Windows' settings, where the player can allow it.
            self.entries
                .write(&self.name, &self.command)
                .map_err(refused)?;
        }
        match (on, self.read().map_err(refused)?) {
            (true, State::On) | (false, State::Off) => Ok(()),
            (true, State::Blocked) => Err("Windows empêche Playprint de s'ouvrir au démarrage. Pour l'autoriser : Paramètres de Windows, Applications, Démarrage.".into()),
            _ => Err(refused(Refused)),
        }
    }

    /// Both or neither: `record` only runs once Windows accepted, and what
    /// Windows accepted is taken back if `record` fails.
    pub fn set_with(
        &self,
        on: bool,
        record: impl FnOnce() -> Result<(), String>,
    ) -> Result<(), String> {
        // Not wanted and not there, even unreadable: there is nothing to ask.
        let changes = (self.read() == Ok(State::On)) != on;
        if changes {
            self.set(on)?;
        }
        record().inspect_err(|_| {
            if changes {
                let _ = self.set(!on);
            }
        })
    }
}

/// Whether Windows started this one by itself.
pub fn is_hidden(mut arguments: impl Iterator<Item = String>) -> bool {
    arguments.any(|argument| argument == HIDDEN)
}

pub use registry::Registry;

mod registry {
    use windows::Win32::Foundation::{ERROR_FILE_NOT_FOUND, WIN32_ERROR};
    use windows::Win32::System::Registry::{
        HKEY, HKEY_CURRENT_USER, REG_SZ, REG_VALUE_TYPE, RRF_RT_REG_BINARY, RRF_RT_REG_SZ,
        RegDeleteKeyValueW, RegGetValueW, RegSetKeyValueW,
    };
    use windows::core::{HSTRING, PCWSTR, w};

    use super::{Entries, Refused};

    const RUN: PCWSTR = w!(r"Software\Microsoft\Windows\CurrentVersion\Run");
    const APPROVED: PCWSTR =
        w!(r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run");

    /// The current user's own list: no administrator rights.
    pub struct Registry(HKEY);

    // SAFETY: a registry key can be used from any thread.
    unsafe impl Send for Registry {}
    // SAFETY: the same.
    unsafe impl Sync for Registry {}

    impl Registry {
        pub fn of_this_user() -> Self {
            Self(HKEY_CURRENT_USER)
        }

        #[cfg(test)]
        pub fn under(root: HKEY) -> Self {
            Self(root)
        }

        /// The value and its type, or `None` when it does not exist.
        fn read(
            &self,
            key: PCWSTR,
            name: &str,
            kinds: windows::Win32::System::Registry::REG_ROUTINE_FLAGS,
        ) -> Result<Option<Vec<u8>>, Refused> {
            let mut bytes = vec![0u8; 2048];
            let mut size = bytes.len() as u32;
            // SAFETY: `size` is the buffer's real size, in bytes.
            let answer = unsafe {
                RegGetValueW(
                    self.0,
                    key,
                    &HSTRING::from(name),
                    kinds,
                    None,
                    Some(bytes.as_mut_ptr().cast()),
                    Some(&mut size),
                )
            };
            if is_absent(answer) {
                return Ok(None);
            }
            answer.ok().map_err(|_| Refused)?;
            bytes.truncate(size as usize);
            Ok(Some(bytes))
        }
    }

    fn is_absent(answer: WIN32_ERROR) -> bool {
        answer == ERROR_FILE_NOT_FOUND
    }

    impl Entries for Registry {
        fn command(&self, name: &str) -> Result<Option<String>, Refused> {
            let Some(bytes) = self.read(RUN, name, RRF_RT_REG_SZ)? else {
                return Ok(None);
            };
            let units: Vec<u16> = bytes
                .as_chunks::<2>()
                .0
                .iter()
                .map(|pair| u16::from_le_bytes(*pair))
                .take_while(|unit| *unit != 0)
                .collect();
            Ok(Some(String::from_utf16_lossy(&units)))
        }

        fn is_blocked(&self, name: &str) -> Result<bool, Refused> {
            // Windows writes an odd first byte for an entry that is turned off,
            // and nothing at all for one the player never touched.
            let approval = self.read(APPROVED, name, RRF_RT_REG_BINARY)?;
            Ok(approval.is_some_and(|bytes| bytes.first().is_some_and(|first| first & 1 == 1)))
        }

        fn write(&self, name: &str, command: &str) -> Result<(), Refused> {
            let text: Vec<u16> = command.encode_utf16().chain([0]).collect();
            let kind: REG_VALUE_TYPE = REG_SZ;
            // SAFETY: the size is the one of `text`, in bytes, with its zero.
            unsafe {
                RegSetKeyValueW(
                    self.0,
                    RUN,
                    &HSTRING::from(name),
                    kind.0,
                    Some(text.as_ptr().cast()),
                    size_of_val(text.as_slice()) as u32,
                )
            }
            .ok()
            .map_err(|_| Refused)
        }

        fn remove(&self, name: &str) -> Result<(), Refused> {
            // SAFETY: the texts end with a zero and outlive the call.
            let answer = unsafe { RegDeleteKeyValueW(self.0, RUN, &HSTRING::from(name)) };
            if is_absent(answer) {
                return Ok(());
            }
            answer.ok().map_err(|_| Refused)
        }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;
    use std::sync::{Arc, Mutex, MutexGuard};

    use super::*;

    /// A list that only exists here.
    #[derive(Default)]
    struct List {
        commands: HashMap<String, String>,
        blocked: Vec<String>,
        /// Windows answers no to every writing.
        refuses: bool,
        /// Windows says yes and does nothing, like some protections.
        forgets: bool,
        unreadable: bool,
    }

    #[derive(Clone, Default)]
    struct Invented(Arc<Mutex<List>>);

    impl Invented {
        fn list(&self) -> MutexGuard<'_, List> {
            self.0.lock().unwrap()
        }
    }

    impl Entries for Invented {
        fn command(&self, name: &str) -> Result<Option<String>, Refused> {
            let list = self.list();
            if list.unreadable {
                return Err(Refused);
            }
            Ok(list.commands.get(name).cloned())
        }
        fn is_blocked(&self, name: &str) -> Result<bool, Refused> {
            Ok(self.list().blocked.iter().any(|one| one == name))
        }
        fn write(&self, name: &str, command: &str) -> Result<(), Refused> {
            let mut list = self.list();
            if list.refuses {
                return Err(Refused);
            }
            if !list.forgets {
                list.commands.insert(name.into(), command.into());
            }
            Ok(())
        }
        fn remove(&self, name: &str) -> Result<(), Refused> {
            let mut list = self.list();
            if list.refuses {
                return Err(Refused);
            }
            list.commands.remove(name);
            Ok(())
        }
    }

    const APP: &str = r"C:\Apps\Playprint\playprint.exe";

    fn startup(name: &str, entries: &Invented) -> Startup {
        Startup::new(name, Path::new(APP), Box::new(entries.clone()))
    }

    #[test]
    fn it_is_off_until_chosen_and_starts_hidden() {
        let entries = Invented::default();
        let startup = startup("Playprint", &entries);
        assert_eq!(startup.state(), Ok(State::Off));
        assert!(entries.list().commands.is_empty(), "reading writes nothing");
        startup.set(true).unwrap();
        assert_eq!(startup.state(), Ok(State::On));
        let command = entries.list().commands["Playprint"].clone();
        assert_eq!(command, format!("\"{APP}\" --hidden"));
        let arguments = command.split(' ').map(str::to_owned);
        assert!(is_hidden(arguments));
        assert!(!is_hidden([APP.to_owned()].into_iter()));
        startup.set(false).unwrap();
        startup.set(false).unwrap();
        assert_eq!(startup.state(), Ok(State::Off));
        assert!(entries.list().commands.is_empty());
    }

    #[test]
    fn what_was_turned_off_in_windows_is_told_and_never_overridden() {
        let entries = Invented::default();
        let startup = startup("Playprint", &entries);
        startup.set(true).unwrap();
        entries.list().blocked.push("Playprint".into());
        assert_eq!(startup.state(), Ok(State::Blocked));
        let refused = startup.set(true).unwrap_err();
        assert!(refused.contains("Paramètres de Windows"), "{refused}");
        assert_eq!(startup.state(), Ok(State::Blocked));
        assert_eq!(entries.list().blocked, ["Playprint"]);

        // Its entry is gone too: it comes back to where Windows can show it.
        entries.list().commands.clear();
        assert_eq!(startup.state(), Ok(State::Off));
        assert!(startup.set(true).is_err());
        assert_eq!(startup.state(), Ok(State::Blocked));
        entries.list().blocked.clear();
        assert_eq!(startup.state(), Ok(State::On));
    }

    #[test]
    fn a_refusal_is_told_and_the_real_state_stays() {
        for (refuses, forgets) in [(true, false), (false, true)] {
            let entries = Invented::default();
            (entries.list().refuses, entries.list().forgets) = (refuses, forgets);
            let startup = startup("Playprint", &entries);
            assert!(startup.set(true).is_err());
            assert_eq!(startup.state(), Ok(State::Off));
        }
        let entries = Invented::default();
        let startup = startup("Playprint", &entries);
        startup.set(true).unwrap();
        entries.list().refuses = true;
        assert!(startup.set(false).is_err());
        assert_eq!(startup.state(), Ok(State::On));
        entries.list().unreadable = true;
        assert!(startup.state().is_err());
    }

    #[test]
    fn an_entry_for_another_file_is_not_this_playprint() {
        let entries = Invented::default();
        let old = r#""D:\Ancien\playprint.exe" --hidden"#;
        entries
            .list()
            .commands
            .insert("Playprint".into(), old.into());
        let startup = startup("Playprint", &entries);
        assert_eq!(startup.state(), Ok(State::Off));
        startup.set(true).unwrap();
        assert_eq!(startup.state(), Ok(State::On));
        assert_eq!(entries.list().commands.len(), 1);
        let long = format!(r"C:\{}\playprint.exe", "x".repeat(260));
        let far = Startup::new("Loin", Path::new(&long), Box::new(entries.clone()));
        assert!(far.set(true).unwrap_err().contains("trop long"));
        assert_eq!(entries.list().commands.len(), 1);
    }

    #[test]
    fn the_end_of_the_first_launch_is_recorded_whole_or_not_at_all() {
        let entries = Invented::default();
        let startup = startup("Playprint", &entries);
        // Not recorded: Windows' list is as before.
        let failed = startup.set_with(true, || Err("disque plein".into()));
        assert_eq!(failed, Err("disque plein".into()));
        assert_eq!(startup.state(), Ok(State::Off));
        // Refused by Windows: nothing is recorded.
        entries.list().refuses = true;
        assert!(startup.set_with(true, || panic!("recorded")).is_err());
        // Not wanted: it can be finished, whatever Windows says.
        startup.set_with(false, || Ok(())).unwrap();
        entries.list().unreadable = true;
        startup.set_with(false, || Ok(())).unwrap();
        (entries.list().refuses, entries.list().unreadable) = (false, false);
        startup.set_with(true, || Ok(())).unwrap();
        assert_eq!(startup.state(), Ok(State::On));
        startup.set_with(false, || Ok(())).unwrap();
        assert_eq!(startup.state(), Ok(State::Off));
    }

    #[test]
    fn each_identity_has_its_own_entry() {
        let names = [
            include_str!("../tauri.conf.json"),
            include_str!("../tauri.test.conf.json"),
            include_str!("../tauri.dev.conf.json"),
        ]
        .map(|file| {
            let config: serde_json::Value = serde_json::from_str(file).unwrap();
            config["productName"].as_str().unwrap().to_owned()
        });
        assert_eq!(names, ["Playprint", "Playprint Test", "Playprint Dev"]);
        let entries = Invented::default();
        let [real, test, dev] = names.each_ref().map(|name| startup(name, &entries));
        real.set(true).unwrap();
        for other in [&test, &dev] {
            assert_eq!(other.state(), Ok(State::Off));
            other.set(true).unwrap();
            other.set(false).unwrap();
        }
        assert_eq!(real.state(), Ok(State::On));
    }

    /// The real code, on a registry file of its own that Windows never reads:
    /// nothing of this PC's registry is opened.
    #[test]
    fn the_registry_keeps_what_it_is_told() {
        use windows::Win32::System::Registry::{
            HKEY, KEY_ALL_ACCESS, REG_BINARY, REG_PROCESS_APPKEY, RegCloseKey, RegLoadAppKeyW,
            RegSetKeyValueW,
        };
        use windows::core::{HSTRING, w};

        let folder = tempfile::tempdir().unwrap();
        let file = HSTRING::from(folder.path().join("private.hiv").as_os_str());
        let mut root = HKEY::default();
        // SAFETY: the file is new and only this test has it.
        unsafe { RegLoadAppKeyW(&file, &mut root, KEY_ALL_ACCESS.0, REG_PROCESS_APPKEY, None) }
            .ok()
            .unwrap();
        let approve = |first: u8| {
            let bytes = [first, 0, 0, 0, 1, 2, 3, 4, 5, 6, 7, 8];
            // SAFETY: the size is the one of `bytes`.
            unsafe {
                RegSetKeyValueW(
                    root,
                    w!(r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run"),
                    w!("Playprint Essai"),
                    REG_BINARY.0,
                    Some(bytes.as_ptr().cast()),
                    bytes.len() as u32,
                )
            }
            .ok()
            .unwrap();
        };
        let app = Path::new(r"C:\Été\Playprint Essai\playprint.exe");
        let entries = Box::new(Registry::under(root));
        let startup = Startup::new("Playprint Essai", app, entries);
        assert_eq!(startup.state(), Ok(State::Off));
        startup.set(false).unwrap();
        startup.set(true).unwrap();
        assert_eq!(startup.state(), Ok(State::On));
        let read = Registry::under(root).command("Playprint Essai").unwrap();
        assert_eq!(read, Some(format!("\"{}\" --hidden", app.display())));
        for (first, state) in [(3, State::Blocked), (2, State::On), (7, State::Blocked)] {
            approve(first);
            assert_eq!(startup.state(), Ok(state));
        }
        assert!(startup.set(true).is_err());
        startup.set(false).unwrap();
        assert_eq!(startup.state(), Ok(State::Off));
        drop(startup);
        // SAFETY: nothing uses the key any more.
        unsafe { RegCloseKey(root) }.ok().unwrap();
    }
}

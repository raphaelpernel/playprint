//! What this build may reach on the PC: the stores, the covers of the network and
//! the startup list of Windows. Everything for the real one and for development.
//!
//! The test identity only has invented stores, or none, and keeps its startup
//! entry to itself: however it is opened, nothing of this PC is read or changed.

use std::collections::HashMap;
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};

use tauri::AppHandle;

use crate::startup::{Entries, Refused};

/// A folder of invented stores, for the test identity only.
const STORES: &str = "PLAYPRINT_TEST_STORES";
/// `1`: a developer asks for the real stores and covers, in the test identity.
const REAL: &str = "PLAYPRINT_TEST_REAL";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Reach {
    ThisPc,
    Invented(PathBuf),
    Nothing,
}

pub fn of(app: &AppHandle) -> Reach {
    asked(&app.config().identifier, |name| std::env::var_os(name))
}

fn is_test(identifier: &str) -> bool {
    identifier.ends_with(".test")
}

fn asked(identifier: &str, variable: impl Fn(&str) -> Option<OsString>) -> Reach {
    if !is_test(identifier) {
        return Reach::ThisPc;
    }
    match variable(STORES).filter(|root| !root.is_empty()) {
        // A relative one would depend on where it is opened from.
        Some(root) if Path::new(&root).is_absolute() => Reach::Invented(root.into()),
        None if variable(REAL).is_some_and(|real| real == "1") => Reach::ThisPc,
        _ => Reach::Nothing,
    }
}

/// The list of Windows, never opened by the test identity.
pub fn entries(identifier: &str, windows: impl FnOnce() -> Box<dyn Entries>) -> Box<dyn Entries> {
    if is_test(identifier) {
        Box::new(Kept::default())
    } else {
        windows()
    }
}

/// A startup list that ends with the program.
#[derive(Default)]
struct Kept(Mutex<HashMap<String, String>>);

impl Entries for Kept {
    fn command(&self, name: &str) -> Result<Option<String>, Refused> {
        let list = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        Ok(list.get(name).cloned())
    }

    fn is_blocked(&self, _: &str) -> Result<bool, Refused> {
        Ok(false)
    }

    fn write(&self, name: &str, command: &str) -> Result<(), Refused> {
        let mut list = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        list.insert(name.to_owned(), command.to_owned());
        Ok(())
    }

    fn remove(&self, name: &str) -> Result<(), Refused> {
        let mut list = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        list.remove(name);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::startup::{Startup, State};

    const STORE: &str = r"C:\Essai\magasins";

    fn identifiers() -> [String; 3] {
        [
            include_str!("../tauri.conf.json"),
            include_str!("../tauri.dev.conf.json"),
            include_str!("../tauri.test.conf.json"),
        ]
        .map(|file| {
            let config: serde_json::Value = serde_json::from_str(file).unwrap();
            config["identifier"].as_str().unwrap().to_owned()
        })
    }

    fn reach(identifier: &str, given: &[(&str, &str)]) -> Reach {
        asked(identifier, |name| {
            let found = given.iter().find(|(one, _)| *one == name)?;
            Some(found.1.into())
        })
    }

    #[test]
    fn the_real_build_ignores_what_a_validation_asks() {
        let [real, development, _] = identifiers();
        for identifier in [real, development] {
            for given in [&[][..], &[(STORES, STORE)], &[(REAL, "1")], &[(REAL, "0")]] {
                assert_eq!(reach(&identifier, given), Reach::ThisPc, "{given:?}");
            }
        }
    }

    #[test]
    fn the_test_build_reaches_nothing_by_itself() {
        let [.., test] = identifiers();
        assert_eq!(reach(&test, &[]), Reach::Nothing);
        assert_eq!(reach(&test, &[(REAL, "0")]), Reach::Nothing);
        assert_eq!(reach(&test, &[(STORES, "")]), Reach::Nothing);
        assert_eq!(reach(&test, &[(REAL, "1")]), Reach::ThisPc);
        // Invented stores win, and wrong ones are not the real ones.
        let invented = Reach::Invented(STORE.into());
        assert_eq!(reach(&test, &[(STORES, STORE)]), invented);
        assert_eq!(reach(&test, &[(STORES, STORE), (REAL, "1")]), invented);
        let wrong = [(STORES, "magasins"), (REAL, "1")];
        assert_eq!(reach(&test, &wrong), Reach::Nothing);
    }

    /// None of these opens the registry, whatever `entries` does.
    #[test]
    fn only_the_test_build_keeps_its_startup_entry_to_itself() {
        let [real, development, test] = identifiers();
        let app = Path::new(r"C:\Essai\playprint-test.exe");
        for identifier in [real, development] {
            let mut asked = false;
            let _ = entries(&identifier, || {
                asked = true;
                Box::new(Kept::default())
            });
            assert!(asked, "{identifier}");
        }
        let open = || {
            let list = entries(&test, || panic!("the list of Windows"));
            Startup::new("Playprint Test", app, list)
        };
        let startup = open();
        assert_eq!(startup.state(), Ok(State::Off));
        startup.set(true).unwrap();
        assert_eq!(startup.state(), Ok(State::On));
        assert_eq!(open().state(), Ok(State::Off), "it ends with the program");
        startup.set(false).unwrap();
        assert_eq!(startup.state(), Ok(State::Off));
    }
}

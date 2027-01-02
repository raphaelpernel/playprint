//! Files the player points at. They can be anywhere, even on a drive that no
//! longer answers: nothing here may run while the tracker is held.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc;
use std::thread;
use std::time::Duration;

use crate::path::keys_for;
use crate::rules::launcher_of;
use crate::store::StoreError;
use crate::tracker::GameError;

/// A disk that wakes up answers sooner.
pub const PATIENCE: Duration = Duration::from_secs(6);
/// Threads left waiting for a drive that does not answer.
const MOST_STUCK: usize = 4;

/// An `.exe` that was really there, and the keys under which it counts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GameFile {
    pub(crate) path: PathBuf,
    pub(crate) keys: Vec<String>,
}

impl GameFile {
    /// Asks the disk, for as long as the disk takes.
    pub fn check(path: &Path) -> Result<Self, GameError> {
        if !path
            .extension()
            .is_some_and(|extension| extension.eq_ignore_ascii_case("exe"))
        {
            return Err(GameError::NotAnExe);
        }
        if !path.is_file() {
            return Err(GameError::Missing);
        }
        let keys = keys_for(path).map_err(StoreError::from)?;
        // Also behind a link: the key is what Windows would report.
        if let Some(launcher) = keys.iter().find_map(|key| launcher_of(key)) {
            return Err(GameError::Launcher(launcher));
        }
        Ok(Self {
            path: path.to_path_buf(),
            keys,
        })
    }
}

/// Work on files the player chose, each time on a thread of its own.
#[derive(Default)]
pub struct Checks(Arc<AtomicUsize>);

impl Checks {
    pub fn game_file(&self, path: &Path) -> Result<GameFile, GameError> {
        let path = path.to_path_buf();
        self.within(PATIENCE, move || GameFile::check(&path))
            .unwrap_or(Err(GameError::Unreachable))
    }

    /// `None` when `work` is not over in time, or when too many others never
    /// ended. A late answer goes nowhere.
    pub fn within<T: Send + 'static>(
        &self,
        patience: Duration,
        work: impl FnOnce() -> T + Send + 'static,
    ) -> Option<T> {
        let room = |running| (running < MOST_STUCK).then_some(running + 1);
        self.0
            .try_update(Ordering::AcqRel, Ordering::Acquire, room)
            .ok()?;
        let (answer, answers) = mpsc::channel();
        let running = Arc::clone(&self.0);
        thread::spawn(move || {
            let done = work();
            running.fetch_sub(1, Ordering::AcqRel);
            let _ = answer.send(done);
        });
        answers.recv_timeout(patience).ok()
    }
}

#[cfg(test)]
mod tests {
    use std::time::Instant;

    use super::*;

    #[test]
    fn a_drive_that_never_answers_is_given_up() {
        let checks = Checks::default();
        let (release, stuck) = mpsc::channel::<()>();
        let stuck = Arc::new(std::sync::Mutex::new(stuck));
        let short = Duration::from_millis(30);
        for _ in 0..MOST_STUCK {
            let stuck = Arc::clone(&stuck);
            let never = move || stuck.lock().unwrap().recv().is_ok();
            assert_eq!(checks.within(short, never), None);
        }
        // One more is refused at once, without another thread.
        let started = Instant::now();
        assert_eq!(checks.within(PATIENCE, || 1), None);
        assert!(started.elapsed() < Duration::from_secs(1));

        // The drives answer at last: files can be checked again.
        drop(release);
        let again = (0..500).find_map(|_| {
            thread::sleep(Duration::from_millis(10));
            checks.within(PATIENCE, || 1)
        });
        assert_eq!(again, Some(1));
    }

    #[test]
    fn a_file_is_checked_before_anything_else() {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("game.EXE");
        std::fs::write(&file, "").unwrap();
        let checks = Checks::default();
        assert_eq!(checks.game_file(&file).unwrap().path, file);
        let refused = |name: &str| checks.game_file(&folder.path().join(name)).unwrap_err();
        assert!(matches!(refused("other.exe"), GameError::Missing));
        assert!(matches!(refused("game.txt"), GameError::NotAnExe));
    }
}

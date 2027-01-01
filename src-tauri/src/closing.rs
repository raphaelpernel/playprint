//! How Playprint closes without losing hours in silence.
//!
//! The database may refuse the last changes: another program holds it, the disk is
//! full. The tracker then writes them beside it, for the next start (`waiting.rs` in
//! the core). What is left to do here is to wait a little for the database, and to
//! ask the player when neither worked.
//!
//! - "Quitter" (`quit`) tries for a moment, on a thread of its own, while the session
//!   goes on. It only asks when something would really be lost.
//! - The end of the Windows session, and a setup that closes Playprint, both come as
//!   the end of the app (`end`): nobody can be asked any more, and Windows does not
//!   wait for long.
//! - An update ends the process by itself, and is refused while something waits: see
//!   `Whole::replace_app`.

use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use playprint_core::tracker::{End, Tracker};
use serde::Serialize;
use tauri::{AppHandle, Manager};

use crate::covers;
use crate::tracking::Tracking;
use crate::window;

/// For "Quitter". Windows gives five seconds to what it ends, so the same is good
/// for both.
const PATIENCE: Duration = Duration::from_secs(3);
const BETWEEN_TRIES: Duration = Duration::from_millis(100);

#[derive(Default)]
pub struct Closing {
    /// "Quitter" was pressed and is being answered.
    is_trying: AtomicBool,
    /// The page asks the player what to do.
    is_asking: AtomicBool,
    /// Nothing is left to save, or the player gave it up.
    is_decided: AtomicBool,
}

/// What the page shows while the player chooses.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Question {
    /// What closing now would lose, read again each time: it grows with the session,
    /// and is zero once the database accepts everything.
    lost_ms: u64,
}

#[derive(Debug, PartialEq, Eq)]
enum Way {
    /// Nothing is lost, and the tracking has ended.
    Leave,
    /// The tracking goes on.
    Ask,
}

/// The player wants to close Playprint. Answers at once.
pub fn quit(app: &AppHandle) {
    if app
        .state::<Closing>()
        .is_trying
        .swap(true, Ordering::AcqRel)
    {
        return;
    }
    let app = app.clone();
    thread::spawn(move || {
        let closing = app.state::<Closing>();
        match leave(&app.state::<Tracking>(), PATIENCE) {
            Way::Leave => exit(&app),
            Way::Ask => {
                closing.is_asking.store(true, Ordering::Release);
                window::tell_closing(&app);
                window::show(&app);
            }
        }
        closing.is_trying.store(false, Ordering::Release);
    });
}

/// `None` when nothing is asked.
pub fn question(app: &AppHandle) -> Option<Question> {
    let is_asking = app.state::<Closing>().is_asking.load(Ordering::Acquire);
    is_asking.then(|| Question {
        lost_ms: waiting_ms(&app.state::<Tracking>()),
    })
}

pub fn keep_open(app: &AppHandle) {
    app.state::<Closing>()
        .is_asking
        .store(false, Ordering::Release);
    window::tell_closing(app);
}

/// The player read what it costs. Tried one last time all the same.
pub fn quit_anyway(app: &AppHandle) {
    app.state::<Tracking>().stop();
    exit(app);
}

fn exit(app: &AppHandle) {
    app.state::<Closing>()
        .is_decided
        .store(true, Ordering::Release);
    covers::stop(app);
    app.exit(0);
}

/// The app ends, whoever decided it.
pub fn end(app: &AppHandle) {
    if !app.state::<Closing>().is_decided.load(Ordering::Acquire) {
        end_within(&app.state::<Tracking>(), PATIENCE);
    }
    covers::stop(app);
}

fn leave(tracking: &Tracking, patience: Duration) -> Way {
    let limit = Instant::now() + patience;
    // The database first: only what it still refuses after that goes beside it.
    while tracking.leave(false) != End::Saved {
        if Instant::now() >= limit {
            return match tracking.leave(true) {
                End::Lost if waiting_ms(tracking) > 0 => Way::Ask,
                End::Lost => {
                    tracking.stop();
                    Way::Leave
                }
                End::Saved | End::Aside => Way::Leave,
            };
        }
        thread::sleep(BETWEEN_TRIES);
    }
    Way::Leave
}

/// Windows may end this at any moment: the first place that accepts is good.
fn end_within(tracking: &Tracking, patience: Duration) {
    let limit = Instant::now() + patience;
    while tracking.stop() == End::Lost && Instant::now() < limit {
        thread::sleep(BETWEEN_TRIES);
    }
}

fn waiting_ms(tracking: &Tracking) -> u64 {
    tracking.with(Tracker::waiting_ms).unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};
    use std::sync::{Arc, Mutex};

    use chrono::Utc;
    use playprint_core::chosen::Checks;
    use playprint_core::observe::{Clock, Foreground, Moment, Observer, ProcessId};
    use playprint_core::store::Store;

    use super::*;

    const SHORT: Duration = Duration::from_millis(700);

    /// A game in front of everything, on a clock that the test moves.
    #[derive(Clone)]
    struct Evening(Arc<Mutex<Moment>>, PathBuf);

    impl Clock for Evening {
        fn now(&self) -> Moment {
            *self.0.lock().unwrap()
        }
    }

    impl Observer for Evening {
        fn foreground(&mut self) -> Foreground {
            Foreground::Process {
                id: ProcessId { pid: 1, created: 1 },
                path: self.1.to_string_lossy().into_owned(),
            }
        }
        fn is_running(&mut self, _: ProcessId) -> bool {
            true
        }
        fn session_locked(&mut self) -> Option<bool> {
            Some(false)
        }
        fn programs(&mut self) -> Option<Vec<String>> {
            Some(Vec::new())
        }
    }

    struct Pc {
        folder: tempfile::TempDir,
        evening: Evening,
        tracking: Tracking,
    }

    fn open(database: &Path, evening: &Evening) -> Result<Tracker, String> {
        let store = Store::open(database).map_err(|error| error.to_string())?;
        let (clock, observer) = (Box::new(evening.clone()), Box::new(evening.clone()));
        Tracker::new(store, clock, observer).map_err(|error| error.to_string())
    }

    impl Pc {
        /// A game has been played for twenty seconds, and is still there.
        fn playing() -> Self {
            let folder = tempfile::tempdir().unwrap();
            let game = folder.path().join("lune.exe");
            std::fs::write(&game, "").unwrap();
            let file = Checks::default().game_file(&game).unwrap();
            let now = Moment {
                mono_ms: 0,
                utc_ms: 1_800_000_000_000,
            };
            let evening = Evening(Arc::new(Mutex::new(now)), game);
            let mut tracker = open(&folder.path().join("playprint.db"), &evening).unwrap();
            tracker.finish_first_launch(true, None, None).unwrap();
            tracker.add_game("Lune Rousse", &file).unwrap();
            let pc = Self {
                tracking: Tracking::new(Ok(tracker)),
                evening,
                folder,
            };
            pc.play(20);
            pc
        }

        fn play(&self, seconds: u64) {
            for _ in 0..seconds / 2 {
                self.tracking.follow(Tracker::tick).unwrap();
                let mut now = self.evening.0.lock().unwrap();
                now.mono_ms += 2_000;
                now.utc_ms += 2_000;
            }
        }

        fn database(&self) -> PathBuf {
            self.folder.path().join("playprint.db")
        }

        fn refuse(&self) -> rusqlite::Connection {
            let keeper = rusqlite::Connection::open(self.database()).unwrap();
            keeper.execute_batch("BEGIN IMMEDIATE").unwrap();
            keeper
        }

        /// As on a full disk: nothing goes beside the database either.
        fn refuse_aside(&self) {
            std::fs::create_dir(self.folder.path().join("playprint.db-waiting.tmp")).unwrap();
        }

        /// What the next Playprint finds.
        fn restarted(self) -> Vec<u64> {
            let (database, evening) = (self.database(), self.evening.clone());
            drop(self.tracking);
            let tracker = open(&database, &evening).unwrap();
            let sessions = tracker.overview(&Utc).unwrap().recent;
            assert!(sessions.iter().all(|session| !session.open));
            sessions.iter().map(|one| one.duration_ms / 1000).collect()
        }
    }

    #[test]
    fn closing_is_immediate_when_all_is_well() {
        let pc = Pc::playing();
        let start = Instant::now();
        assert_eq!(leave(&pc.tracking, Duration::from_mins(1)), Way::Leave);
        end_within(&pc.tracking, Duration::from_mins(1));
        assert!(start.elapsed() < Duration::from_secs(2));
        assert_eq!(pc.restarted(), [20]);
    }

    #[test]
    fn a_database_that_is_free_in_time_closes_as_usual() {
        let pc = Pc::playing();
        // Even if nothing could be kept beside it.
        pc.refuse_aside();
        let keeper = pc.refuse();
        pc.play(4);
        let way = thread::scope(|scope| {
            scope.spawn(move || {
                thread::sleep(Duration::from_millis(600));
                drop(keeper);
            });
            leave(&pc.tracking, Duration::from_secs(30))
        });
        assert_eq!(way, Way::Leave);
        assert_eq!(pc.restarted(), [24]);
    }

    #[test]
    fn what_is_kept_for_the_next_start_asks_nothing() {
        let pc = Pc::playing();
        let keeper = pc.refuse();
        pc.play(4);
        assert_eq!(leave(&pc.tracking, SHORT), Way::Leave);
        drop(keeper);
        assert_eq!(pc.restarted(), [24]);
    }

    #[test]
    fn the_player_is_asked_when_hours_would_be_lost_and_nothing_stops_meanwhile() {
        let pc = Pc::playing();
        pc.refuse_aside();
        let keeper = pc.refuse();
        pc.play(4);
        assert_eq!(leave(&pc.tracking, SHORT), Way::Ask);
        let lost = waiting_ms(&pc.tracking);
        // The game is still there: it counts while the player thinks.
        pc.play(4);
        assert_eq!(waiting_ms(&pc.tracking), lost + 4_000);
        drop(keeper);
        pc.play(2);
        assert_eq!(waiting_ms(&pc.tracking), 0);
        assert_eq!(leave(&pc.tracking, SHORT), Way::Leave);
        assert_eq!(pc.restarted(), [30]);
    }

    #[test]
    fn a_pause_that_cannot_be_written_alone_asks_nothing() {
        let pc = Pc::playing();
        pc.tracking
            .follow(|tracker| tracker.set_paused(true))
            .unwrap();
        pc.tracking
            .follow(|tracker| tracker.set_paused(false))
            .unwrap();
        pc.refuse_aside();
        let _keeper = pc.refuse();
        pc.tracking
            .follow(|tracker| tracker.set_paused(true))
            .unwrap();
        assert_eq!(leave(&pc.tracking, SHORT), Way::Leave);
    }

    #[test]
    fn the_end_of_windows_keeps_the_hours_at_once_and_never_waits_for_long() {
        let pc = Pc::playing();
        let keeper = pc.refuse();
        pc.play(4);
        let start = Instant::now();
        end_within(&pc.tracking, Duration::from_mins(1));
        assert!(start.elapsed() < Duration::from_secs(2));
        drop(keeper);
        assert_eq!(pc.restarted(), [24]);

        // Refused everywhere: it gives up in time.
        let pc = Pc::playing();
        pc.refuse_aside();
        let keeper = pc.refuse();
        pc.play(4);
        let start = Instant::now();
        end_within(&pc.tracking, SHORT);
        assert!((SHORT..SHORT + Duration::from_secs(2)).contains(&start.elapsed()));
        drop(keeper);
        let kept = pc.restarted();
        assert!(kept.len() == 1 && kept[0] <= 20, "{kept:?}");
    }

    #[test]
    fn without_readable_data_nothing_holds_the_closing() {
        let tracking = Tracking::new(Err(String::new()));
        assert_eq!(leave(&tracking, Duration::from_mins(1)), Way::Leave);
        end_within(&tracking, Duration::from_mins(1));
    }
}

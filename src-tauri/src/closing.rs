//! How Playprint closes without losing hours in silence.
//!
//! The database may refuse the last hours: another program holds it, the disk is
//! full. They are then in memory only, and go with Playprint.
//!
//! - "Quitter" (`quit`) tries for a moment, on a thread of its own, while the session
//!   goes on. If nothing helps, Playprint stays open and the page asks.
//! - Every button of that question which closes tries again the same way. A loss is
//!   only for who was told how much (`quit_anyway`).
//! - The end of the Windows session, and a setup that closes Playprint, both come as
//!   the end of the app (`end`): nobody can be asked any more, and Windows does not
//!   wait for long. What cannot be written then is lost.
//! - An update ends the process by itself, and is refused while something waits: see
//!   `Whole::replace_app`.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

use playprint_core::tracker::Tracker;
use serde::Serialize;
use tauri::{AppHandle, Manager};

use crate::covers;
use crate::tracking::Tracking;
use crate::window;

/// For "Quitter". Windows gives five seconds to what it ends, so the same is good
/// for both.
const PATIENCE: Duration = Duration::from_secs(3);
const BETWEEN_TRIES: Duration = Duration::from_millis(100);
/// The session goes on between what the page showed and the end of the last try.
const SINCE_SHOWN_MS: u64 = 10_000;

#[derive(Default)]
pub struct Closing {
    /// A button that closes was pressed and is being answered.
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
    /// Nothing is lost but what the player accepted, and the tracking has ended.
    Leave,
    /// The tracking goes on.
    Ask,
    /// The player changed their mind meanwhile.
    Stay,
}

/// The player wants to close Playprint. Answers at once.
pub fn quit(app: &AppHandle) {
    let app = app.clone();
    thread::spawn(move || answer(&app, 0, || true));
}

/// The button of the question, which showed `shown_ms`: nothing if it said that all
/// was written. Answers once Playprint closes, or asks again. Keeping it open
/// meanwhile wins.
pub fn quit_anyway(app: &AppHandle, shown_ms: u64) {
    let closing = app.state::<Closing>();
    answer(app, shown_ms, || closing.is_asking.load(Ordering::Acquire));
}

fn answer(app: &AppHandle, shown_ms: u64, is_wanted: impl Fn() -> bool) {
    let closing = app.state::<Closing>();
    if closing.is_trying.swap(true, Ordering::AcqRel) {
        return;
    }
    match leave(&app.state::<Tracking>(), PATIENCE, shown_ms, is_wanted) {
        Way::Leave => {
            closing.is_decided.store(true, Ordering::Release);
            covers::stop(app);
            app.exit(0);
        }
        Way::Ask => {
            closing.is_asking.store(true, Ordering::Release);
            window::tell_closing(app);
            window::show(app);
        }
        Way::Stay => {}
    }
    closing.is_trying.store(false, Ordering::Release);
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

/// The app ends, whoever decided it. Windows may end this at any moment, and
/// nothing may hold it back for long: neither the tracker, which something else may
/// be using, nor the disk.
pub fn end(app: &AppHandle) {
    let app = app.clone();
    within(PATIENCE, move |limit| {
        if !app.state::<Closing>().is_decided.load(Ordering::Acquire) {
            stop(&app.state::<Tracking>(), limit);
        }
        covers::stop(&app);
    });
}

/// Waits for `work`, which knows when nobody will any more, but no longer.
fn within(patience: Duration, work: impl FnOnce(Instant) + Send + 'static) {
    let limit = Instant::now() + patience;
    let (done, is_done) = mpsc::channel();
    thread::spawn(move || {
        work(limit);
        let _ = done.send(());
    });
    let _ = is_done.recv_timeout(patience);
}

fn stop(tracking: &Tracking, limit: Instant) {
    while !tracking.stop() && Instant::now() < limit {
        thread::sleep(BETWEEN_TRIES);
    }
}

fn leave(
    tracking: &Tracking,
    patience: Duration,
    shown_ms: u64,
    is_wanted: impl Fn() -> bool,
) -> Way {
    let limit = Instant::now() + patience;
    while is_wanted() {
        if tracking.leave() {
            return Way::Leave;
        }
        if Instant::now() < limit {
            thread::sleep(BETWEEN_TRIES);
            continue;
        }
        if !is_wanted() {
            break;
        }
        // Who was told of no loss accepted none.
        let accepted_ms = match shown_ms {
            0 => 0,
            shown_ms => shown_ms.saturating_add(SINCE_SHOWN_MS),
        };
        return if tracking.leave_losing(accepted_ms) {
            Way::Leave
        } else {
            Way::Ask
        };
    }
    Way::Stay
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

    /// "Quitter", for who did not change their mind.
    fn quit(pc: &Pc) -> Way {
        leave(&pc.tracking, SHORT, 0, || true)
    }

    fn quit_anyway(pc: &Pc, shown_ms: u64) -> Way {
        leave(&pc.tracking, SHORT, shown_ms, || true)
    }

    #[test]
    fn closing_is_immediate_when_all_is_well() {
        let pc = Pc::playing();
        let start = Instant::now();
        let way = leave(&pc.tracking, Duration::from_mins(1), 0, || true);
        assert_eq!(way, Way::Leave);
        stop(&pc.tracking, start + Duration::from_mins(1));
        assert!(start.elapsed() < Duration::from_secs(2));
        assert_eq!(pc.restarted(), [20]);
    }

    #[test]
    fn a_database_that_is_free_in_time_closes_as_usual() {
        let pc = Pc::playing();
        let keeper = pc.refuse();
        pc.play(4);
        let way = thread::scope(|scope| {
            scope.spawn(move || {
                thread::sleep(Duration::from_millis(600));
                drop(keeper);
            });
            leave(&pc.tracking, Duration::from_secs(30), 0, || true)
        });
        assert_eq!(way, Way::Leave);
        assert_eq!(pc.restarted(), [24]);
    }

    #[test]
    fn the_player_is_asked_when_hours_would_be_lost_and_nothing_stops_meanwhile() {
        let pc = Pc::playing();
        let keeper = pc.refuse();
        pc.play(4);
        assert_eq!(quit(&pc), Way::Ask);
        let lost = waiting_ms(&pc.tracking);
        // The game is still there: it counts while the player thinks.
        pc.play(4);
        assert_eq!(waiting_ms(&pc.tracking), lost + 4_000);
        drop(keeper);
        pc.play(2);
        assert_eq!(waiting_ms(&pc.tracking), 0);
        assert_eq!(quit(&pc), Way::Leave);
        assert_eq!(pc.restarted(), [30]);
    }

    /// The box says that all is written, then the database refuses again.
    #[test]
    fn who_was_told_of_no_loss_is_asked_again() {
        let pc = Pc::playing();
        let keeper = pc.refuse();
        pc.play(4);
        assert_eq!(quit(&pc), Way::Ask);
        drop(keeper);
        pc.play(2);
        assert_eq!(waiting_ms(&pc.tracking), 0);
        let keeper = pc.refuse();
        pc.play(4);
        assert_eq!(quit_anyway(&pc, 0), Way::Ask);
        assert!(waiting_ms(&pc.tracking) > 0);
        drop(keeper);
        assert_eq!(quit_anyway(&pc, 0), Way::Leave);
        assert_eq!(pc.restarted(), [30]);
    }

    #[test]
    fn no_more_is_lost_than_what_the_player_read() {
        let pc = Pc::playing();
        let keeper = pc.refuse();
        pc.play(60);
        let lost = waiting_ms(&pc.tracking);
        assert_eq!(quit_anyway(&pc, lost - SINCE_SHOWN_MS - 1), Way::Ask);
        // Nothing was cut by that.
        pc.play(2);
        let lost = lost + 2_000;
        assert_eq!(waiting_ms(&pc.tracking), lost);
        // The seconds that passed since are fine.
        assert_eq!(quit_anyway(&pc, lost - 2_000), Way::Leave);
        drop(keeper);
        let kept: u64 = pc.restarted().iter().sum();
        assert_eq!(kept + lost / 1000, 82);
    }

    #[test]
    fn who_accepts_a_loss_gets_one_more_try_first() {
        let pc = Pc::playing();
        let keeper = pc.refuse();
        pc.play(4);
        let lost = waiting_ms(&pc.tracking);
        drop(keeper);
        assert_eq!(quit_anyway(&pc, lost), Way::Leave);
        assert_eq!(pc.restarted(), [24]);
    }

    #[test]
    fn keeping_it_open_during_the_last_try_wins() {
        let pc = Pc::playing();
        let keeper = pc.refuse();
        pc.play(4);
        let lost = waiting_ms(&pc.tracking);
        let start = Instant::now();
        let way = leave(&pc.tracking, Duration::from_mins(1), lost, || {
            start.elapsed() < SHORT
        });
        assert_eq!(way, Way::Stay);
        drop(keeper);
        pc.play(2);
        assert_eq!(quit(&pc), Way::Leave);
        assert_eq!(pc.restarted(), [26]);
    }

    #[test]
    fn a_pause_that_cannot_be_written_alone_asks_nothing() {
        let pc = Pc::playing();
        let pause = |paused| {
            pc.tracking
                .follow(|tracker| tracker.set_paused(paused))
                .unwrap();
        };
        pause(true);
        pause(false);
        let _keeper = pc.refuse();
        pause(true);
        assert_eq!(quit(&pc), Way::Leave);
    }

    #[test]
    fn the_end_of_windows_writes_as_soon_as_it_can() {
        let pc = Pc::playing();
        let keeper = pc.refuse();
        pc.play(4);
        let start = Instant::now();
        thread::scope(|scope| {
            scope.spawn(move || {
                thread::sleep(Duration::from_millis(600));
                drop(keeper);
            });
            stop(&pc.tracking, start + Duration::from_mins(1));
        });
        assert!(start.elapsed() < Duration::from_secs(10));
        assert_eq!(pc.restarted(), [24]);
    }

    /// Whatever holds it: the database, or the tracker itself.
    #[test]
    fn the_end_of_windows_never_waits_for_long() {
        for holds_tracker in [false, true] {
            let pc = Pc::playing();
            let keeper = pc.refuse();
            pc.play(4);
            let database = pc.database();
            let evening = pc.evening.clone();
            let tracking = Arc::new(pc.tracking);
            let (let_go, is_let_go) = mpsc::channel::<()>();
            let holding = holds_tracker.then(|| {
                let (taken, is_taken) = mpsc::channel();
                let tracking = tracking.clone();
                let holding = thread::spawn(move || {
                    let _ = tracking.follow(|_| {
                        taken.send(()).unwrap();
                        let _ = is_let_go.recv();
                    });
                });
                is_taken.recv().unwrap();
                holding
            });
            let start = Instant::now();
            let own = tracking.clone();
            within(SHORT, move |limit| stop(&own, limit));
            let waited = start.elapsed();
            assert!(
                (SHORT..SHORT + Duration::from_millis(400)).contains(&waited),
                "{holds_tracker}: {waited:?}"
            );
            // Out of reach: what waited is lost, and nothing is invented.
            drop(let_go);
            if let Some(holding) = holding {
                holding.join().unwrap();
            }
            while Arc::strong_count(&tracking) > 1 {
                thread::sleep(Duration::from_millis(5));
            }
            drop(tracking);
            drop(keeper);
            let tracker = open(&database, &evening).unwrap();
            let sessions = tracker.overview(&Utc).unwrap().recent;
            assert_eq!(sessions.len(), 1);
            assert!(sessions[0].duration_ms <= 20_000);
        }
    }

    #[test]
    fn without_readable_data_nothing_holds_the_closing() {
        let tracking = Tracking::new(Err(String::new()));
        let way = leave(&tracking, Duration::from_mins(1), 0, || true);
        assert_eq!(way, Way::Leave);
        stop(&tracking, Instant::now() + Duration::from_mins(1));
    }
}

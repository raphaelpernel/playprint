use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};

use super::*;

/// What the fakes answer, and what they were asked.
#[derive(Default)]
struct World {
    refused: AtomicBool,
    /// The player says no once the check has begun.
    refuses_late: AtomicBool,
    /// The file kept is no longer the one of its version.
    is_stale: AtomicBool,
    game: Mutex<Option<String>>,
    is_unsure: AtomicBool,
    /// Another one after an erasure or a restore.
    data: AtomicU64,
    checks: AtomicUsize,
    downloads: AtomicUsize,
    installs: AtomicUsize,
    answered: AtomicUsize,
    /// The version on GitHub, or why there is none.
    found: Mutex<Option<Result<&'static str, Problem>>>,
    download: Mutex<Option<Problem>>,
    install: Mutex<Option<Problem>>,
    /// Called in the middle of a request, with what the player can still press.
    during: Mutex<Option<During>>,
    updates: Mutex<Option<std::sync::Weak<Updates>>>,
}

type During = Box<dyn FnOnce(&World, &Updates) + Send>;
type Shared = Arc<World>;

impl World {
    fn middle(&self) {
        let during = self.during.lock().unwrap().take();
        if let Some(during) = during {
            let updates = self.updates.lock().unwrap().as_ref().unwrap().upgrade();
            during(self, &updates.unwrap());
        }
    }

    fn count(&self) -> [usize; 3] {
        [&self.checks, &self.downloads, &self.installs].map(|count| count.load(Ordering::Relaxed))
    }
}

struct FakeSource(Shared);
struct FakeRelease(Shared, &'static str);
struct FakeHost(Shared);

impl Source for FakeSource {
    fn check(&self) -> Result<Option<Arc<dyn Release>>, Problem> {
        self.0.checks.fetch_add(1, Ordering::Relaxed);
        self.0.middle();
        let found = self.0.found.lock().unwrap().clone().transpose()?;
        Ok(found.map(|version| Arc::new(FakeRelease(self.0.clone(), version)) as _))
    }
}

impl Release for FakeRelease {
    fn version(&self) -> &str {
        self.1
    }
    fn notes(&self) -> &'static str {
        "# Nouveautés\n\n- Un premier point\n* Un second"
    }
    fn download(
        &self,
        progress: &(dyn Fn(u64, Option<u64>) + Sync),
        cancel: &Cancel,
    ) -> Result<Vec<u8>, Problem> {
        self.0.downloads.fetch_add(1, Ordering::Relaxed);
        progress(50, Some(100));
        self.0.middle();
        if cancel.is_cancelled() {
            return Err(Problem::Cut);
        }
        let problem = self.0.download.lock().unwrap().clone();
        problem.map_or(Ok(vec![1]), Err)
    }
    fn is_of(&self, setup: &[u8]) -> bool {
        setup == [1] && !self.0.is_stale.load(Ordering::Relaxed)
    }
    fn prepare(&self, setup: &[u8]) -> Result<Launch<'_>, Problem> {
        assert_eq!(setup, [1]);
        Ok(Box::new(|| {
            self.0.installs.fetch_add(1, Ordering::Relaxed);
            let problem = self.0.install.lock().unwrap().clone();
            problem.unwrap_or(Problem::Refused)
        }))
    }
}

impl Host for FakeHost {
    fn may_check(&self) -> bool {
        !self.0.refused.load(Ordering::Relaxed)
    }
    fn running_game(&self) -> Option<String> {
        self.0.game.lock().unwrap().clone()
    }
    fn open_game(&self) -> Result<Option<String>, Problem> {
        if self.0.is_unsure.load(Ordering::Relaxed) {
            return Err(Problem::Unsure);
        }
        Ok(self.running_game())
    }
    fn data(&self) -> Option<u64> {
        Some(self.0.data.load(Ordering::Relaxed))
    }
    fn checked(&self, data: Option<u64>) -> bool {
        let is_same = data == self.data();
        if is_same {
            self.0.answered.fetch_add(1, Ordering::Relaxed);
        }
        is_same
    }
    fn replace(
        &self,
        data: Option<u64>,
        _: &str,
        launch: &mut dyn FnMut() -> Problem,
    ) -> Problem {
        if data != self.data() {
            return Problem::Data("d'autres données".into());
        }
        launch()
    }
    fn changed(&self) {
        if self.0.refuses_late.load(Ordering::Relaxed) {
            self.0.refused.store(true, Ordering::Relaxed);
        }
    }
}

fn world() -> (Shared, Arc<Updates>) {
    let world = Shared::default();
    let updates = Arc::new(Updates::new(
        Box::new(FakeSource(world.clone())),
        Box::new(FakeHost(world.clone())),
        None,
    ));
    *world.updates.lock().unwrap() = Some(Arc::downgrade(&updates));
    (world, updates)
}

/// With a version on offer.
fn offered() -> (Shared, Arc<Updates>) {
    let (world, updates) = world();
    *world.found.lock().unwrap() = Some(Ok("9.1.0"));
    updates.check(true, Instant::now());
    assert_eq!(updates.view().phase, Phase::Available);
    (world, updates)
}

const HOUR: Duration = Duration::from_hours(1);

#[test]
fn turned_off_nothing_is_asked_unless_the_player_does() {
    let (world, updates) = world();
    world.refused.store(true, Ordering::Relaxed);
    let start = Instant::now();
    for hour in 0..240 {
        updates.tick(start + HOUR * hour);
    }
    assert_eq!(world.count(), [0, 0, 0]);
    assert_eq!(updates.view().phase, Phase::Idle);

    updates.check(true, start);
    assert_eq!(world.count(), [1, 0, 0]);
    assert_eq!(updates.view().phase, Phase::UpToDate);
}

#[test]
fn it_asks_at_the_start_then_once_a_day_even_when_it_fails() {
    for answer in [Some(Err(Problem::Offline)), None, Some(Ok("9.1.0"))] {
        let (world, updates) = world();
        *world.found.lock().unwrap() = answer.clone();
        let start = Instant::now();
        for minute in 0..=3 * 24 * 60 {
            updates.tick(start + Duration::from_mins(minute));
        }
        assert_eq!(world.count(), [4, 0, 0], "{answer:?}");
        // By itself, a failure is silent, and an answer is not a download.
        assert_eq!(updates.view().failure, None);
        let answered = world.answered.load(Ordering::Relaxed);
        assert_eq!(answered, if matches!(answer, Some(Err(_))) { 0 } else { 4 });
    }
}

#[test]
fn nothing_is_asked_by_itself_during_a_game() {
    let (world, updates) = world();
    let start = Instant::now();
    *world.game.lock().unwrap() = Some("Lune Rousse".into());
    updates.tick(start);
    updates.tick(start + HOUR * 30);
    assert_eq!(world.count(), [0, 0, 0]);
    *world.game.lock().unwrap() = None;
    updates.tick(start + HOUR * 31);
    assert_eq!(world.count(), [1, 0, 0]);
}

#[test]
fn turned_off_during_the_request_its_answer_is_dropped() {
    let (world, updates) = world();
    *world.found.lock().unwrap() = Some(Ok("9.1.0"));
    *world.during.lock().unwrap() = Some(Box::new(|world, _| {
        world.refused.store(true, Ordering::Relaxed);
    }));
    updates.tick(Instant::now());
    assert_eq!(world.count(), [1, 0, 0]);
    assert_eq!(world.answered.load(Ordering::Relaxed), 0);
    assert_eq!(
        (updates.view().phase, updates.view().offer),
        (Phase::Idle, None)
    );
}

#[test]
fn a_click_during_an_automatic_check_gets_its_answer() {
    let (world, updates) = world();
    *world.found.lock().unwrap() = Some(Err(Problem::Offline));
    *world.during.lock().unwrap() = Some(Box::new(|_, updates| {
        assert!(!updates.view().checking);
        updates.check(true, Instant::now());
        assert!(updates.view().checking);
    }));
    updates.tick(Instant::now());
    assert_eq!(world.count(), [1, 0, 0]);
    let view = updates.view();
    assert_eq!(view.failure, Some(Problem::Offline.to_string()));
    assert!(!view.checking);
}

#[test]
fn a_failed_check_keeps_the_version_already_found() {
    let (world, updates) = offered();
    *world.found.lock().unwrap() = Some(Err(Problem::Unreadable));
    updates.check(true, Instant::now());
    let view = updates.view();
    assert_eq!(view.phase, Phase::Available);
    assert_eq!(view.offer.unwrap().version, "9.1.0");
    assert_eq!(view.failure, Some(Problem::Unreadable.to_string()));
}

#[test]
fn a_download_that_fails_can_be_tried_again_and_is_not_by_itself() {
    for problem in [
        Problem::Offline,
        Problem::Unavailable,
        Problem::Cut,
        Problem::Forged,
        Problem::Full,
    ] {
        let (world, updates) = offered();
        *world.download.lock().unwrap() = Some(problem.clone());
        updates.download();
        updates.tick(Instant::now() + HOUR);
        assert_eq!(world.count(), [1, 1, 0], "{problem:?}");
        let view = updates.view();
        assert_eq!(view.phase, Phase::Available);
        assert_eq!(view.failure, Some(problem.to_string()));
        *world.download.lock().unwrap() = None;
        updates.download();
        assert_eq!(world.count(), [1, 2, 1], "{problem:?}");
    }
}

#[test]
fn a_cancelled_download_installs_nothing() {
    let (world, updates) = offered();
    *world.during.lock().unwrap() = Some(Box::new(|_, updates| {
        let half = Phase::Downloading {
            received: 50,
            total: Some(100),
        };
        assert_eq!(updates.view().phase, half);
        // A second click starts nothing else.
        updates.download();
        updates.install();
        updates.check(true, Instant::now());
        updates.cancel();
    }));
    updates.download();
    assert_eq!(world.count(), [1, 1, 0]);
    let view = updates.view();
    assert_eq!((view.phase, view.cancelled), (Phase::Available, true));
    assert_eq!(view.failure, None);
    // What was cancelled says nothing about the next one.
    updates.download();
    assert_eq!(world.count(), [1, 2, 1]);
}

#[test]
fn a_game_refuses_the_download_and_the_installation() {
    let (world, updates) = offered();
    let game = Some("Lune Rousse".to_owned());
    let said = Some(Problem::Game("Lune Rousse".into()).to_string());
    *world.game.lock().unwrap() = game.clone();
    updates.download();
    assert_eq!(world.count(), [1, 0, 0]);
    let view = updates.view();
    assert_eq!((view.phase, &view.failure), (Phase::Available, &said));

    // It starts during the download.
    *world.game.lock().unwrap() = None;
    *world.during.lock().unwrap() = Some(Box::new(move |world, _| {
        *world.game.lock().unwrap() = game;
    }));
    updates.download();
    assert_eq!(world.count(), [1, 1, 0]);
    let view = updates.view();
    assert_eq!((view.phase, &view.failure), (Phase::Ready, &said));
    updates.install();
    assert_eq!(world.count(), [1, 1, 0]);

    // Closed: nothing starts by itself, and nothing is downloaded again.
    *world.game.lock().unwrap() = None;
    updates.tick(Instant::now() + HOUR * 48);
    assert_eq!(world.count(), [2, 1, 0]);
    updates.install();
    assert_eq!(world.count(), [2, 1, 1]);
}

#[test]
fn a_setup_that_does_not_start_waits_for_another_click() {
    let (world, updates) = offered();
    updates.download();
    let view = updates.view();
    assert_eq!(view.phase, Phase::Ready);
    assert_eq!(view.failure, Some(Problem::Refused.to_string()));
    *world.install.lock().unwrap() = Some(Problem::Forged);
    updates.install();
    assert_eq!(world.count(), [1, 1, 2]);
    assert_eq!(updates.view().phase, Phase::Available);
}

#[test]
fn later_lasts_until_another_version() {
    let (world, updates) = offered();
    updates.postpone();
    updates.tick(Instant::now() + HOUR * 25);
    assert_eq!(world.count()[0], 2);
    assert!(updates.view().postponed);
    *world.found.lock().unwrap() = Some(Ok("9.2.0"));
    updates.tick(Instant::now() + HOUR * 50);
    let view = updates.view();
    assert!(!view.postponed);
    assert_eq!(view.offer.unwrap().version, "9.2.0");
}

/// Downloaded, then left for later because of a game.
fn ready() -> (Shared, Arc<Updates>) {
    let (world, updates) = offered();
    *world.during.lock().unwrap() = Some(Box::new(|world, _| {
        *world.game.lock().unwrap() = Some("Lune Rousse".into());
    }));
    updates.download();
    *world.game.lock().unwrap() = None;
    updates.postpone();
    let view = updates.view();
    assert_eq!((view.phase, view.postponed), (Phase::Ready, true));
    (world, updates)
}

#[test]
fn a_version_that_waits_stops_no_check() {
    let (world, updates) = ready();
    updates.tick(Instant::now() + HOUR * 25);
    assert_eq!(world.count(), [2, 1, 0]);
    updates.check(true, Instant::now());
    assert_eq!(world.count(), [3, 1, 0]);
    // The same version: its file stays, and so does "Plus tard".
    let view = updates.view();
    assert_eq!((view.phase, view.postponed), (Phase::Ready, true));
    // Without an answer, it stays too.
    *world.found.lock().unwrap() = Some(Err(Problem::Offline));
    updates.check(true, Instant::now());
    assert_eq!(updates.view().phase, Phase::Ready);
    updates.install();
    assert_eq!(world.count(), [4, 1, 1]);
}

#[test]
fn a_higher_version_takes_the_place_of_the_file_that_waits() {
    for by_click in [true, false] {
        let (world, updates) = ready();
        *world.found.lock().unwrap() = Some(Ok("9.2.0"));
        if by_click {
            updates.check(true, Instant::now());
        } else {
            updates.tick(Instant::now() + HOUR * 25);
        }
        let view = updates.view();
        assert_eq!((view.phase, view.postponed), (Phase::Available, false));
        assert_eq!(view.offer.unwrap().version, "9.2.0");
        updates.install();
        assert_eq!(world.count(), [2, 1, 0], "the earlier file is gone");
        updates.download();
        assert_eq!(world.count(), [2, 2, 1]);
    }
}

#[test]
fn a_file_that_is_no_longer_the_right_one_or_was_taken_back_is_dropped() {
    let (world, updates) = ready();
    world.is_stale.store(true, Ordering::Relaxed);
    updates.check(true, Instant::now());
    assert_eq!(updates.view().phase, Phase::Available);

    let (world, updates) = ready();
    *world.found.lock().unwrap() = None;
    updates.check(true, Instant::now());
    assert_eq!(updates.view().phase, Phase::UpToDate);
    updates.install();
    assert_eq!(world.count(), [2, 1, 0]);
}

#[test]
fn a_no_said_just_before_the_request_stops_it() {
    let (world, updates) = world();
    world.refuses_late.store(true, Ordering::Relaxed);
    updates.tick(Instant::now());
    assert_eq!(world.count(), [0, 0, 0]);
    // Nothing was asked: a yes is followed at once.
    world.refuses_late.store(false, Ordering::Relaxed);
    world.refused.store(false, Ordering::Relaxed);
    updates.tick(Instant::now());
    assert_eq!(world.count(), [1, 0, 0]);
}

#[test]
fn what_became_of_the_setup_is_known_at_the_next_start() {
    let of = |installing: &str| Outcome::of(installing.into(), "9.1.0");
    assert!(matches!(of("9.1.0"), Outcome::Updated { .. }));
    assert!(matches!(of("9.2.0"), Outcome::NotInstalled { .. }));
}

#[test]
fn notes_are_short_plain_lines() {
    let (_, updates) = offered();
    let notes = updates.view().offer.unwrap().notes;
    assert_eq!(notes, ["Nouveautés", "Un premier point", "Un second"]);
    let long = plain(&format!("- {}\n{}", "é".repeat(500), "a\n".repeat(50)));
    assert_eq!(long.len(), MAX_NOTES);
    assert_eq!(long[0].chars().count(), MAX_NOTE_CHARS);
    // Little is read, whatever the size.
    let far = format!("{}\nLoin", "\n".repeat(MAX_READ_CHARS));
    assert!(plain(&far).is_empty());
}

/// Other data takes the place of the player's, as `data.rs` does it.
fn replaced(world: &World, updates: &Updates) {
    world.data.fetch_add(1, Ordering::Relaxed);
    updates.forget();
}

/// As after a first start.
fn assert_blank(updates: &Updates) {
    let blank = world().1.view();
    assert_eq!(updates.view(), blank);
}

#[test]
fn an_answer_for_the_data_before_changes_nothing() {
    for by_click in [true, false] {
        let (world, updates) = world();
        *world.found.lock().unwrap() = Some(Ok("9.1.0"));
        *world.during.lock().unwrap() = Some(Box::new(replaced));
        if by_click {
            updates.check(true, Instant::now());
        } else {
            updates.tick(Instant::now());
        }
        assert_eq!(world.count(), [1, 0, 0]);
        assert_eq!(world.answered.load(Ordering::Relaxed), 0);
        assert_blank(&updates);
        // The next one is for the data there now.
        updates.check(true, Instant::now());
        assert_eq!(world.answered.load(Ordering::Relaxed), 1);
        assert_eq!(updates.view().phase, Phase::Available);
    }
}

#[test]
fn an_answer_that_comes_after_does_not_end_the_check_of_the_new_data() {
    let (world, updates) = world();
    *world.found.lock().unwrap() = Some(Ok("9.1.0"));
    *world.during.lock().unwrap() = Some(Box::new(|world, updates| {
        replaced(world, updates);
        // The new player asks while the first request is still there.
        *world.during.lock().unwrap() = Some(Box::new(|_, updates| {
            assert!(updates.view().checking);
        }));
        updates.check(true, Instant::now());
        assert_eq!(updates.view().phase, Phase::Available);
        *world.found.lock().unwrap() = None;
    }));
    updates.tick(Instant::now());
    assert_eq!(world.count(), [2, 0, 0]);
    assert_eq!(updates.view().phase, Phase::Available);
    assert_eq!(world.answered.load(Ordering::Relaxed), 1);
}

#[test]
fn a_download_that_ends_after_a_replacement_installs_nothing() {
    let (world, updates) = offered();
    *world.during.lock().unwrap() = Some(Box::new(replaced));
    updates.download();
    assert_eq!(world.count(), [1, 1, 0]);
    assert_blank(&updates);

    // Also when nobody told it: the data itself is another one.
    let (world, updates) = offered();
    *world.during.lock().unwrap() = Some(Box::new(|world, _| {
        world.data.fetch_add(1, Ordering::Relaxed);
    }));
    updates.download();
    assert_eq!(world.count(), [1, 1, 0]);
}

#[test]
fn a_file_that_waits_ends_with_its_data() {
    let (world, updates) = ready();
    replaced(&world, &updates);
    assert_blank(&updates);
    updates.install();
    updates.download();
    assert_eq!(world.count(), [1, 1, 0]);
    // This PC already asked today.
    updates.tick(Instant::now() + HOUR);
    assert_eq!(world.count(), [1, 1, 0]);
    updates.tick(Instant::now() + HOUR * 25);
    assert_eq!(world.count(), [2, 1, 0]);
}

#[test]
fn without_the_list_of_programs_nothing_is_downloaded_nor_installed() {
    let said = Some(Problem::Unsure.to_string());
    let (world, updates) = offered();
    world.is_unsure.store(true, Ordering::Relaxed);
    updates.download();
    assert_eq!(world.count(), [1, 0, 0]);
    assert_eq!(updates.view().failure, said);

    let (world, updates) = ready();
    world.is_unsure.store(true, Ordering::Relaxed);
    updates.install();
    assert_eq!(world.count(), [1, 1, 0]);
    let view = updates.view();
    assert_eq!((view.phase, view.failure), (Phase::Ready, said));
    world.is_unsure.store(false, Ordering::Relaxed);
    updates.install();
    assert_eq!(world.count(), [1, 1, 1]);
}

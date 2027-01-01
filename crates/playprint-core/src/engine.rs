//! Turns timed observations into changes to store.
//!
//! The engine holds no path, no name and no clock: the caller says what was
//! seen and when. A session is opened once a game was seen twice in a row, and
//! every duration comes from the monotonic clock.

use serde::{Deserialize, Serialize};

use crate::observe::{Moment, ProcessId};

pub type GameId = i64;

/// Rhythm expected from the caller.
pub const OBSERVE_EVERY_MS: u64 = 2_000;
/// Coming back to the same game within this delay continues the session.
pub const RETURN_WINDOW_MS: u64 = 120_000;
/// Longest time a running game stays unsaved.
pub const SAVE_EVERY_MS: u64 = 15_000;
/// Beyond this, the loop was frozen or asleep and the time is not counted.
const MAX_GAP_MS: u64 = 5_000;

/// An associated game seen in the foreground.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Seen {
    pub game: GameId,
    pub process: ProcessId,
}

/// Changes always apply to the only open session, and to its last segment. Also
/// written by these names in the file of `waiting.rs`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Change {
    Open { game: GameId },
    StartSegment { start_utc_ms: i64 },
    Extend { end_utc_ms: i64, duration_ms: u64 },
    Close,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EngineState {
    Idle,
    /// The game lost the foreground and may still come back.
    Suspended {
        game: GameId,
    },
    InGame {
        game: GameId,
    },
}

/// Real extent of the running segment, including what is not saved yet.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Live {
    pub end_utc_ms: i64,
    pub duration_ms: u64,
}

#[derive(Clone, Copy)]
struct Candidate {
    seen: Seen,
    since: Moment,
}

#[derive(Clone, Copy)]
enum Phase {
    Running { start: Moment, saved: Moment },
    Suspended { lost_at: Moment },
}

#[derive(Clone, Copy)]
struct Session {
    seen: Seen,
    phase: Phase,
    /// Its segments that are over.
    counted_ms: u64,
}

#[derive(Clone, Default)]
pub struct Engine {
    last: Option<Moment>,
    candidate: Option<Candidate>,
    session: Option<Session>,
}

impl Engine {
    pub fn tick(
        &mut self,
        now: Moment,
        seen: Option<Seen>,
        mut is_running: impl FnMut(ProcessId) -> bool,
    ) -> Vec<Change> {
        let mut changes = Vec::new();

        if let Some(last) = self.last.replace(now)
            && is_discontinuous(last, now)
        {
            self.candidate = None;
            self.suspend(last, &mut changes);
        }

        // The game exited, wherever the foreground is now.
        if let Some(session) = self.session
            && seen.map(|seen| seen.process) != Some(session.seen.process)
            && !is_running(session.seen.process)
        {
            self.suspend(now, &mut changes);
            self.close(&mut changes);
        }

        if let Some(seen) = seen
            && let Some(session) = &mut self.session
            && let Phase::Running { start, saved } = &mut session.phase
            && session.seen.game == seen.game
        {
            session.seen = seen;
            // Waiting for the next observation would exceed the limit.
            if now.mono_ms - saved.mono_ms + OBSERVE_EVERY_MS > SAVE_EVERY_MS {
                *saved = now;
                changes.push(extend(*start, now));
            }
            return changes;
        }

        self.suspend(now, &mut changes);
        match (seen, self.candidate) {
            (Some(seen), Some(first)) if first.seen.game == seen.game => {
                self.retain(seen, first.since, now, &mut changes);
            }
            _ => self.candidate = seen.map(|seen| Candidate { seen, since: now }),
        }
        self.expire(now, &mut changes);
        changes
    }

    /// Ends everything now, or at the last observation if the loop was frozen.
    /// Counting can start again, from new observations only.
    pub fn stop(&mut self, now: Moment) -> Vec<Change> {
        let mut changes = Vec::new();
        let end = match self.last {
            Some(last) if is_discontinuous(last, now) => last,
            _ => now,
        };
        self.suspend(end, &mut changes);
        self.close(&mut changes);
        self.candidate = None;
        changes
    }

    /// Same, when it is only known now that the time since then must not count.
    pub fn stop_at_last_observation(&mut self) -> Vec<Change> {
        self.last.map_or_else(Vec::new, |last| self.stop(last))
    }

    /// Ends what concerns this game only: its session, and an observation of
    /// it that was not confirmed yet.
    pub fn forget(&mut self, game: GameId, now: Moment) -> Vec<Change> {
        let candidate = self.candidate.filter(|first| first.seen.game != game);
        let changes = if self.session.is_some_and(|open| open.seen.game == game) {
            self.stop(now)
        } else {
            Vec::new()
        };
        self.candidate = candidate;
        changes
    }

    pub fn state(&self) -> EngineState {
        match self.session {
            None => EngineState::Idle,
            Some(Session { seen, phase, .. }) => match phase {
                Phase::Running { .. } => EngineState::InGame { game: seen.game },
                Phase::Suspended { .. } => EngineState::Suspended { game: seen.game },
            },
        }
    }

    pub fn live(&self) -> Option<Live> {
        let Phase::Running { start, .. } = self.session?.phase else {
            return None;
        };
        let last = self.last?;
        Some(Live {
            end_utc_ms: last.utc_ms,
            duration_ms: last.mono_ms - start.mono_ms,
        })
    }

    /// What would be counted for the running segment if it stopped now: the
    /// same as `stop`, without changing anything.
    pub fn live_at(&self, now: Moment) -> Option<Live> {
        let Phase::Running { start, .. } = self.session?.phase else {
            return None;
        };
        let end = match self.last {
            Some(last) if is_discontinuous(last, now) => last,
            _ => now,
        };
        Some(Live {
            end_utc_ms: end.utc_ms,
            duration_ms: end.mono_ms - start.mono_ms,
        })
    }

    /// Same, with the earlier segments of the session.
    pub fn session_ms_at(&self, now: Moment) -> Option<u64> {
        Some(self.session?.counted_ms + self.live_at(now)?.duration_ms)
    }

    /// Second observation in a row: the game counts from the first one.
    fn retain(&mut self, seen: Seen, since: Moment, now: Moment, changes: &mut Vec<Change>) {
        let mut counted_ms = self.session.map_or(0, |session| session.counted_ms);
        if !self.can_resume(seen.game, since) {
            counted_ms = 0;
            self.close(changes);
            changes.push(Change::Open { game: seen.game });
        }
        changes.push(Change::StartSegment {
            start_utc_ms: since.utc_ms,
        });
        changes.push(extend(since, now));
        self.candidate = None;
        self.session = Some(Session {
            seen,
            phase: Phase::Running {
                start: since,
                saved: now,
            },
            counted_ms,
        });
    }

    fn can_resume(&self, game: GameId, since: Moment) -> bool {
        matches!(
            self.session,
            Some(Session { seen, phase: Phase::Suspended { lost_at }, .. })
                if seen.game == game && since.mono_ms - lost_at.mono_ms <= RETURN_WINDOW_MS
        )
    }

    /// Closes a suspended session, unless its game is just being confirmed.
    fn expire(&mut self, now: Moment, changes: &mut Vec<Change>) {
        if let Some(Session {
            phase: Phase::Suspended { lost_at },
            ..
        }) = self.session
            && now.mono_ms - lost_at.mono_ms > RETURN_WINDOW_MS
            && !self
                .candidate
                .is_some_and(|first| self.can_resume(first.seen.game, first.since))
        {
            self.close(changes);
        }
    }

    fn suspend(&mut self, at: Moment, changes: &mut Vec<Change>) {
        if let Some(session) = &mut self.session
            && let Phase::Running { start, .. } = session.phase
        {
            changes.push(extend(start, at));
            session.counted_ms += at.mono_ms - start.mono_ms;
            session.phase = Phase::Suspended { lost_at: at };
        }
    }

    fn close(&mut self, changes: &mut Vec<Change>) {
        if self.session.take().is_some() {
            changes.push(Change::Close);
        }
    }
}

fn extend(start: Moment, end: Moment) -> Change {
    Change::Extend {
        end_utc_ms: end.utc_ms,
        duration_ms: end.mono_ms - start.mono_ms,
    }
}

/// True after a sleep or a freeze, and when the Windows clock was changed.
pub(crate) fn is_discontinuous(last: Moment, now: Moment) -> bool {
    let elapsed = now.mono_ms - last.mono_ms;
    let utc_elapsed = now.utc_ms - last.utc_ms;
    elapsed > MAX_GAP_MS || utc_elapsed.abs_diff(elapsed as i64) > MAX_GAP_MS
}

#[cfg(test)]
mod tests {
    use super::*;

    const A: GameId = 1;
    const B: GameId = 2;
    const UTC: i64 = 1_800_000_000_000;

    /// Replays observations every 2 s and rebuilds what the store would hold.
    struct Run {
        engine: Engine,
        now: Moment,
        dead: Vec<u32>,
        /// Per session: game, segment durations in ms, closed.
        sessions: Vec<(GameId, Vec<u64>, bool)>,
        extends_at: Vec<u64>,
    }

    fn seen(game: GameId, pid: u32) -> Option<Seen> {
        let process = ProcessId { pid, created: 7 };
        Some(Seen { game, process })
    }

    impl Run {
        fn new() -> Self {
            Self {
                engine: Engine::default(),
                now: Moment {
                    mono_ms: 1_000,
                    utc_ms: UTC,
                },
                dead: vec![],
                sessions: vec![],
                extends_at: vec![],
            }
        }

        fn record(&mut self, changes: Vec<Change>) {
            for change in changes {
                match change {
                    Change::Open { game } => {
                        assert!(self.sessions.iter().all(|s| s.2), "two open sessions");
                        self.sessions.push((game, vec![], false));
                    }
                    Change::StartSegment { .. } => self.open().1.push(0),
                    Change::Extend { duration_ms, .. } => {
                        *self.open().1.last_mut().unwrap() = duration_ms;
                        self.extends_at.push(self.now.mono_ms);
                    }
                    Change::Close => self.open().2 = true,
                }
            }
        }

        fn open(&mut self) -> &mut (GameId, Vec<u64>, bool) {
            let last = self.sessions.last_mut().expect("no session");
            assert!(!last.2, "change on a closed session");
            last
        }

        fn skip(&mut self, ms: u64) -> &mut Self {
            self.now.mono_ms += ms;
            self.now.utc_ms += ms as i64;
            self
        }

        fn observe(&mut self, seen: Option<Seen>) -> &mut Self {
            let dead = self.dead.clone();
            let changes = self
                .engine
                .tick(self.now, seen, |id| !dead.contains(&id.pid));
            self.record(changes);
            self
        }

        /// The foreground shows `seen` for this long, from now on.
        fn show(&mut self, seen: Option<Seen>, seconds: u64) -> &mut Self {
            assert_eq!(seconds % 2, 0);
            for _ in 0..seconds / 2 {
                self.observe(seen).skip(OBSERVE_EVERY_MS);
            }
            self
        }

        fn stop(&mut self) -> &mut Self {
            let changes = self.engine.stop(self.now);
            self.record(changes);
            self
        }

        fn seconds(&self) -> u64 {
            self.sessions.iter().flat_map(|s| &s.1).sum::<u64>() / 1000
        }
    }

    #[test]
    fn one_observation_is_not_enough() {
        let mut run = Run::new();
        run.observe(seen(A, 1)).skip(2_000).observe(None);
        assert!(run.sessions.is_empty());
        assert_eq!(run.engine.state(), EngineState::Idle);
    }

    #[test]
    fn the_time_shown_is_what_stopping_now_would_count() {
        for late in [0, 1, 700, 1_999, 2_000, 4_900, 5_001, 3_600_000] {
            let mut run = Run::new();
            run.show(seen(A, 1), 20);
            assert_eq!(run.engine.live_at(run.now).unwrap().duration_ms, 20_000);
            run.skip(late);
            let shown = run.engine.live_at(run.now).unwrap();
            let changes = run.engine.stop(run.now);
            let Some(Change::Extend {
                end_utc_ms,
                duration_ms,
            }) = changes.first()
            else {
                panic!("nothing was counted");
            };
            assert_eq!(
                (shown.end_utc_ms, shown.duration_ms),
                (*end_utc_ms, *duration_ms)
            );
            assert_eq!(run.engine.live_at(run.now), None);
        }
    }

    #[test]
    fn two_observations_count_from_the_first() {
        let mut run = Run::new();
        run.observe(seen(A, 1)).skip(2_000).observe(seen(A, 1));
        assert_eq!(run.sessions, [(A, vec![2_000], false)]);
        assert_eq!(run.engine.state(), EngineState::InGame { game: A });
    }

    #[test]
    fn alternating_games_are_never_retained() {
        let mut run = Run::new();
        for _ in 0..20 {
            run.show(seen(A, 1), 2).show(seen(B, 2), 2);
        }
        assert!(run.sessions.is_empty());
    }

    #[test]
    fn brief_example_same_game_is_one_session() {
        let mut run = Run::new();
        run.show(seen(A, 1), 1200)
            .show(None, 60)
            .show(seen(A, 1), 600)
            .stop();
        assert_eq!(run.sessions, [(A, vec![1_200_000, 600_000], true)]);
        assert_eq!(run.seconds(), 1800);
    }

    #[test]
    fn brief_example_other_game_is_two_sessions() {
        let mut run = Run::new();
        run.show(seen(A, 1), 1200)
            .show(None, 60)
            .show(seen(B, 2), 600)
            .stop();
        assert_eq!(
            run.sessions,
            [(A, vec![1_200_000], true), (B, vec![600_000], true)]
        );
    }

    #[test]
    fn direct_game_change_never_counts_both() {
        let mut run = Run::new();
        run.show(seen(A, 1), 300).show(seen(B, 2), 300).stop();
        assert_eq!(
            run.sessions,
            [(A, vec![300_000], true), (B, vec![300_000], true)]
        );
    }

    #[test]
    fn focus_loss_stops_at_the_observed_change() {
        let mut run = Run::new();
        run.show(seen(A, 1), 60).observe(None);
        assert_eq!(run.sessions, [(A, vec![60_000], false)]);
        assert_eq!(run.engine.state(), EngineState::Suspended { game: A });
        assert_eq!(run.engine.live(), None);
    }

    #[test]
    fn return_window_is_two_minutes() {
        let mut run = Run::new();
        // Back at exactly 120 s, confirmed at 122 s.
        run.show(seen(A, 1), 60)
            .show(None, 120)
            .show(seen(A, 1), 60)
            .stop();
        assert_eq!(run.sessions, [(A, vec![60_000, 60_000], true)]);

        let mut run = Run::new();
        run.show(seen(A, 1), 60)
            .show(None, 122)
            .show(seen(A, 1), 60)
            .stop();
        assert_eq!(
            run.sessions,
            [(A, vec![60_000], true), (A, vec![60_000], true)]
        );
    }

    #[test]
    fn a_glimpse_near_the_limit_does_not_keep_the_session() {
        let mut run = Run::new();
        run.show(seen(A, 1), 60)
            .show(None, 118)
            .show(seen(A, 1), 2)
            .show(None, 4);
        assert_eq!(run.sessions, [(A, vec![60_000], true)]);
    }

    #[test]
    fn a_glimpse_of_another_game_does_not_end_the_session() {
        let mut run = Run::new();
        run.show(seen(A, 1), 60)
            .show(seen(B, 2), 2)
            .show(seen(A, 1), 60)
            .stop();
        assert_eq!(run.sessions, [(A, vec![60_000, 60_000], true)]);
    }

    #[test]
    fn exit_while_suspended_ends_at_the_focus_loss() {
        let mut run = Run::new();
        run.show(seen(A, 1), 60).show(None, 20);
        run.dead.push(1);
        run.observe(None);
        assert_eq!(run.sessions, [(A, vec![60_000], true)]);
        // Relaunched within the two minutes: a new session.
        run.skip(2_000).show(seen(A, 3), 60).stop();
        assert_eq!(
            run.sessions,
            [(A, vec![60_000], true), (A, vec![60_000], true)]
        );
    }

    #[test]
    fn exit_in_the_foreground_ends_the_session() {
        let mut run = Run::new();
        run.show(seen(A, 1), 60);
        run.dead.push(1);
        run.observe(None);
        assert_eq!(run.sessions, [(A, vec![60_000], true)]);
        assert_eq!(run.engine.state(), EngineState::Idle);
    }

    #[test]
    fn a_game_that_restarts_itself_opens_a_new_session() {
        let mut run = Run::new();
        run.show(seen(A, 1), 60);
        run.dead.push(1);
        run.show(seen(A, 2), 60).stop();
        assert_eq!(
            run.sessions,
            [(A, vec![60_000], true), (A, vec![60_000], true)]
        );
    }

    #[test]
    fn a_second_live_process_of_the_game_continues() {
        let mut run = Run::new();
        run.show(seen(A, 1), 60).show(seen(A, 2), 60).stop();
        assert_eq!(run.sessions, [(A, vec![120_000], true)]);
    }

    #[test]
    fn stop_counts_up_to_now_and_is_repeatable() {
        let mut run = Run::new();
        run.show(seen(A, 1), 60).stop().stop();
        assert_eq!(run.sessions, [(A, vec![60_000], true)]);
    }

    #[test]
    fn stop_after_a_freeze_ends_at_the_last_observation() {
        let mut run = Run::new();
        run.show(seen(A, 1), 60).skip(600_000).stop();
        assert_eq!(run.sessions, [(A, vec![58_000], true)]);
    }

    #[test]
    fn after_a_stop_the_game_counts_from_new_observations() {
        let mut run = Run::new();
        run.show(seen(A, 1), 60).stop();
        run.observe(seen(A, 1));
        assert_eq!(run.sessions.len(), 1, "one observation is not enough");
        run.skip(2_000).show(seen(A, 1), 30).stop();
        assert_eq!(
            run.sessions,
            [(A, vec![60_000], true), (A, vec![32_000], true)]
        );
    }

    #[test]
    fn forgetting_a_game_leaves_the_others_alone() {
        let mut run = Run::new();
        run.show(seen(A, 1), 60);
        let changes = run.engine.forget(B, run.now);
        assert_eq!(changes, []);
        assert_eq!(run.engine.state(), EngineState::InGame { game: A });
        let changes = run.engine.forget(A, run.now);
        run.record(changes);
        assert_eq!(run.sessions, [(A, vec![60_000], true)]);

        // Seen once, then forgotten: the next observation is a first one.
        run.observe(seen(B, 2)).skip(2_000);
        assert_eq!(run.engine.forget(B, run.now), []);
        run.observe(seen(B, 2));
        assert_eq!(run.sessions.len(), 1);
    }

    #[test]
    fn saves_at_least_every_fifteen_seconds() {
        let mut run = Run::new();
        run.show(seen(A, 1), 600).stop();
        for pair in run.extends_at.windows(2) {
            assert!(pair[1] - pair[0] <= SAVE_EVERY_MS, "{pair:?}");
        }
        assert!(run.extends_at.len() >= 40);
    }

    #[test]
    fn a_long_gap_adds_nothing_and_ends_the_session() {
        let mut run = Run::new();
        run.show(seen(A, 1), 60).skip(3_600_000);
        run.show(seen(A, 1), 60).stop();
        // The last observation before the gap was at 58 s.
        assert_eq!(
            run.sessions,
            [(A, vec![58_000], true), (A, vec![60_000], true)]
        );
    }

    #[test]
    fn a_short_gap_adds_nothing_and_keeps_the_session() {
        let mut run = Run::new();
        run.show(seen(A, 1), 60).skip(30_000);
        run.show(seen(A, 1), 60).stop();
        assert_eq!(run.sessions, [(A, vec![58_000, 60_000], true)]);
    }

    #[test]
    fn changing_the_windows_clock_adds_nothing() {
        for jump in [3_600_000, -3_600_000] {
            let mut run = Run::new();
            run.show(seen(A, 1), 60);
            run.now.utc_ms += jump;
            run.show(seen(A, 1), 60).stop();
            assert_eq!(run.sessions, [(A, vec![58_000, 60_000], true)], "{jump}");
        }
    }

    #[test]
    fn live_time_includes_what_is_not_saved_yet() {
        let mut run = Run::new();
        run.show(seen(A, 1), 12);
        assert_eq!(run.sessions, [(A, vec![2_000], false)]);
        assert_eq!(run.engine.live().unwrap().duration_ms, 10_000);
    }
}

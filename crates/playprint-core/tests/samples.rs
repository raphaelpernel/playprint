//! The fictional samples, each loaded alone in its own temporary database.
//! They overlap: they must never be added together.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::atomic::{AtomicI64, Ordering};

use chrono::{DateTime, NaiveDate};
use chrono_tz::Europe::Paris;
use playprint_core::engine::{Change, GameId};
use playprint_core::observe::{Clock, Foreground, Moment, Observer, ProcessId};
use playprint_core::report::{Report, SessionRecord, report, report_between};
use playprint_core::share::{ShareFigures, share_figures};
use playprint_core::stats::{Period, period_stats};
use playprint_core::store::Store;
use playprint_core::tracker::Tracker;
use serde_json::Value;

fn load(json: &str) -> (Value, HashMap<String, GameId>, Vec<SessionRecord>) {
    let sample: Value = serde_json::from_str(json).unwrap();
    assert_eq!(sample["timezone"], "Europe/Paris");
    let folder = tempfile::tempdir().unwrap();
    let mut store = Store::open(&folder.path().join("sample.db")).unwrap();
    let games = fill(&mut store, &sample);
    let sessions = store.sessions().unwrap();
    (sample, games, sessions)
}

fn fill(store: &mut Store, sample: &Value) -> HashMap<String, GameId> {
    let mut games = HashMap::new();
    for (key, name) in sample["games"].as_object().unwrap() {
        let path = format!(r"c:\samples\{key}.exe");
        let id = store
            .add_game(
                name.as_str().unwrap(),
                &path,
                std::slice::from_ref(&path),
                0,
            )
            .unwrap();
        games.insert(key.clone(), id.game);
    }
    let utc = |value: &Value| {
        DateTime::parse_from_rfc3339(value.as_str().unwrap())
            .unwrap()
            .timestamp_millis()
    };
    for session in sample["sessions"].as_array().unwrap() {
        let mut changes = vec![Change::Open {
            game: games[session["game_id"].as_str().unwrap()],
        }];
        for segment in session["segments"].as_array().unwrap() {
            let (start, end) = (utc(&segment["start_utc"]), utc(&segment["end_utc"]));
            changes.push(Change::StartSegment {
                start_utc_ms: start,
            });
            changes.push(Change::Extend {
                end_utc_ms: end,
                duration_ms: (end - start) as u64,
            });
        }
        changes.push(Change::Close);
        store.apply(&changes).unwrap();
    }
    games
}

/// Sunday evening of the sample week, in front of nothing.
struct SundayEvening;

impl Clock for SundayEvening {
    fn now(&self) -> Moment {
        let now = DateTime::parse_from_rfc3339("2026-12-13T23:30:00+01:00").unwrap();
        Moment {
            mono_ms: 0,
            utc_ms: now.timestamp_millis(),
        }
    }
}

impl Observer for SundayEvening {
    fn foreground(&mut self) -> Foreground {
        Foreground::None
    }
    fn is_running(&mut self, _: ProcessId) -> bool {
        false
    }
    fn session_locked(&mut self) -> Option<bool> {
        Some(false)
    }
    fn programs(&mut self) -> Option<Vec<String>> {
        Some(Vec::new())
    }
}

/// A day goes by each time it is looked at.
struct Hurried(AtomicI64);

impl Clock for Hurried {
    fn now(&self) -> Moment {
        let days = self.0.fetch_add(1, Ordering::Relaxed);
        let first = SundayEvening.now();
        Moment {
            utc_ms: first.utc_ms + days * 86_400_000,
            ..first
        }
    }
}

#[test]
fn a_card_is_of_one_instant() {
    let folder = tempfile::tempdir().unwrap();
    let store = Store::open(&folder.path().join("sample.db")).unwrap();
    let clock = Box::new(Hurried(AtomicI64::new(0)));
    let mut tracker = Tracker::new(store, clock, Box::new(SundayEvening)).unwrap();
    let card = tracker.open_card(1, Period::Week, &Paris).unwrap().unwrap();
    let figures = tracker.share_figures(1, Period::Week, &BTreeSet::new(), &Paris);
    let taken = DateTime::from_timestamp_millis(card.taken_utc_ms).unwrap();
    assert_eq!(
        taken.with_timezone(&Paris).date_naive(),
        figures.unwrap().unwrap().to
    );
}

/// The way of the app: opened from Aperçu, then a game is hidden.
#[test]
fn the_card_of_the_week_says_nothing_of_a_hidden_game() {
    let sample: Value = serde_json::from_str(include_str!("data/semaine.json")).unwrap();
    let folder = tempfile::tempdir().unwrap();
    let mut store = Store::open(&folder.path().join("sample.db")).unwrap();
    let games = fill(&mut store, &sample);
    let (clock, observer) = (Box::new(SundayEvening), Box::new(SundayEvening));
    let mut tracker = Tracker::new(store, clock, observer).unwrap();

    let opened = tracker.open_card(1, Period::Week, &Paris).unwrap().unwrap();
    assert_eq!(
        (opened.total_ms / 60_000, opened.games.len()),
        (18 * 60 + 42, 3)
    );
    let hidden = games["wow"];
    let name = sample["games"]["wow"].as_str().unwrap();
    let figures = tracker
        .share_figures(1, Period::Week, &[hidden].into(), &Paris)
        .unwrap()
        .unwrap();
    assert_eq!(figures.total_ms / 60_000, 12 * 60 + 34);
    assert_eq!((figures.sessions, figures.games.len()), (8, 2));
    let said = serde_json::to_string(&figures).unwrap();
    assert!(!said.contains(name));
}

fn check(report: &Report, expected: &Value, games: &HashMap<String, GameId>) {
    let seconds = |ms: u64| ms / 1000;
    let expected_map = |name: &str| -> BTreeMap<String, u64> {
        serde_json::from_value(expected[name].clone()).unwrap()
    };
    assert_eq!(seconds(report.total_ms), expected["seconds"]);
    assert_eq!(report.sessions, expected["sessions"]);
    assert_eq!(report.by_day.len(), expected["active_days"]);
    let by_game: BTreeMap<String, u64> = games
        .iter()
        .filter_map(|(key, id)| Some((key.clone(), seconds(report.by_game.get(id)?.duration_ms))))
        .collect();
    assert_eq!(by_game, expected_map("seconds_by_game"));
    let by_month: BTreeMap<String, u64> = report
        .by_month
        .iter()
        .map(|((year, month), ms)| (format!("{year}-{month:02}"), seconds(*ms)))
        .collect();
    assert_eq!(by_month, expected_map("seconds_by_month"));
    let busiest = report.busiest_day.unwrap().to_string();
    assert_eq!(busiest, expected["busiest_day"].as_str().unwrap());
    assert_eq!(
        seconds(report.longest_session_ms),
        expected["longest_session_seconds"]
    );
    if let Some(days) = expected.get("seconds_by_day") {
        let monday: NaiveDate = "2026-12-07".parse().unwrap();
        let by_day: Vec<u64> = monday
            .iter_days()
            .take(7)
            .map(|day| seconds(report.by_day.get(&day).copied().unwrap_or(0)))
            .collect();
        assert_eq!(serde_json::json!(by_day), *days);
    }
}

#[test]
fn week_sample_matches_its_expected_totals() {
    let (sample, games, sessions) = load(include_str!("data/semaine.json"));
    check(&report(&sessions, &Paris), &sample["expected"], &games);
    let day = |text: &str| text.parse::<NaiveDate>().unwrap();
    let week = report_between(&sessions, &Paris, day("2026-12-07")..=day("2026-12-13"));
    check(&week, &sample["expected"], &games);

    let visible: Vec<_> = sessions
        .into_iter()
        .filter(|session| session.game != games["wow"])
        .collect();
    let without_wow = &sample["expected_without_wow"];
    check(&report(&visible, &Paris), without_wow, &games);
}

#[test]
fn year_sample_matches_its_expected_totals() {
    let (sample, games, sessions) = load(include_str!("data/annee.json"));
    check(&report(&sessions, &Paris), &sample["expected"], &games);
}

fn shared(
    sessions: &[SessionRecord],
    hidden: &[GameId],
    period: Period,
    today: &str,
) -> ShareFigures {
    let hidden: BTreeSet<_> = hidden.iter().copied().collect();
    let name = |game: GameId| game.to_string();
    share_figures(
        sessions,
        &hidden,
        period,
        today.parse().unwrap(),
        None,
        &Paris,
        name,
    )
}

const MINUTE: u64 = 60_000;

#[test]
fn a_shared_week_forgets_the_hidden_game() {
    let (_, games, sessions) = load(include_str!("data/semaine.json"));
    let said = |figures: &ShareFigures| (figures.total_ms, figures.sessions, figures.games.len());
    let all = shared(&sessions, &[], Period::Week, "2026-12-13");
    assert_eq!(said(&all), ((18 * 60 + 42) * MINUTE, 12, 3));
    assert_eq!(all.days_played, 7);
    let without = shared(&sessions, &[games["wow"]], Period::Week, "2026-12-13");
    assert_eq!(said(&without), ((12 * 60 + 34) * MINUTE, 8, 2));
    assert_eq!(without.days_played, 6);
    let percents: Vec<_> = without.games.iter().map(|game| game.percent).collect();
    assert_eq!(percents, [75, 25]);
    assert_eq!(without.fact.unwrap().day.to_string(), "2026-12-11");
}

#[test]
fn a_shared_year_has_the_totals_of_apercu() {
    let (_, _, sessions) = load(include_str!("data/annee.json"));
    let year = shared(&sessions, &[], Period::Year { year: 2026 }, "2026-12-31");
    assert_eq!(year.total_ms, 486 * 60 * MINUTE);
    assert_eq!((year.sessions, year.days_played), (226, 221));
    for period in [Period::Week, Period::Month, Period::Year { year: 2026 }] {
        let day = "2026-12-31".parse().unwrap();
        let stats = period_stats(&sessions, period, day, None, &Paris, |game| {
            game.to_string()
        });
        let figures = shared(&sessions, &[], period, "2026-12-31");
        assert_eq!(figures.total_ms, stats.total_ms);
        assert_eq!(figures.sessions, stats.sessions);
    }
}

/// One second before midnight on 31 December, or one after.
struct NewYear {
    after: bool,
}

impl Clock for NewYear {
    fn now(&self) -> Moment {
        let midnight = DateTime::parse_from_rfc3339("2027-01-01T00:00:00+01:00").unwrap();
        Moment {
            mono_ms: 0,
            utc_ms: midnight.timestamp_millis() + if self.after { 1_000 } else { -1_000 },
        }
    }
}

/// The way of the app, on both sides of New Year.
#[test]
fn the_rewind_of_the_year_has_the_figures_of_apercu() {
    let sample: Value = serde_json::from_str(include_str!("data/annee.json")).unwrap();
    let rewind = |after| {
        let folder = tempfile::tempdir().unwrap();
        let mut store = Store::open(&folder.path().join("sample.db")).unwrap();
        fill(&mut store, &sample);
        let clock = Box::new(NewYear { after });
        let tracker = Tracker::new(store, clock, Box::new(SundayEvening)).unwrap();
        let stats = tracker.stats(Period::Year { year: 2026 }, &Paris).unwrap();
        let mut rewind = tracker.rewind(&Paris).unwrap();
        assert_eq!(rewind.years.len(), 1, "2027 has no play yet");
        let year = rewind.years.remove(0);
        assert_eq!((year.total_ms, year.sessions), (stats.total_ms, 226));
        assert_eq!(year.games.len(), stats.games);
        assert_eq!(year.others, stats.others);
        for (game, top) in year.games.iter().zip(&stats.top) {
            assert_eq!(
                (game.id, game.duration_ms, game.percent),
                (top.id, top.duration_ms, top.percent)
            );
        }
        for (zone, bar) in year.zones.iter().zip(&stats.bars) {
            assert_eq!(zone.total_ms, bar.total_ms);
        }
        assert!(year.fact.is_some());
        (rewind.today.to_string(), year)
    };
    let (before, after) = (rewind(false), rewind(true));
    assert_eq!((&*before.0, &*after.0), ("2026-12-31", "2027-01-01"));
    assert_eq!(before.1, after.1);
}

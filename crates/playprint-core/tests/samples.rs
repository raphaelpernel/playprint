//! The fictional samples, each loaded alone in its own temporary database.
//! They overlap: they must never be added together.

use std::collections::{BTreeMap, HashMap};

use chrono::{DateTime, NaiveDate};
use chrono_tz::Europe::Paris;
use playprint_core::engine::{Change, GameId};
use playprint_core::report::{Report, SessionRecord, report, report_between};
use playprint_core::store::Store;
use serde_json::Value;

fn load(json: &str) -> (Value, HashMap<String, GameId>, Vec<SessionRecord>) {
    let sample: Value = serde_json::from_str(json).unwrap();
    assert_eq!(sample["timezone"], "Europe/Paris");
    let folder = tempfile::tempdir().unwrap();
    let mut store = Store::open(&folder.path().join("sample.db")).unwrap();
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
    let sessions = store.sessions().unwrap();
    (sample, games, sessions)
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

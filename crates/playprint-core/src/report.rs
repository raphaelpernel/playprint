//! The single calculation behind every total.

use std::collections::BTreeMap;
use std::ops::RangeInclusive;

use chrono::{DateTime, Datelike, Days, NaiveDate, TimeDelta, TimeZone};

use crate::engine::GameId;

/// A closed session shorter than this is kept but excluded from totals.
pub const MIN_SESSION_MS: u64 = 30_000;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Segment {
    pub start_utc_ms: i64,
    pub end_utc_ms: i64,
    pub duration_ms: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SessionRecord {
    pub id: i64,
    pub game: GameId,
    pub closed: bool,
    pub segments: Vec<Segment>,
}

impl SessionRecord {
    pub fn duration_ms(&self) -> u64 {
        self.segments
            .iter()
            .map(|segment| segment.duration_ms)
            .sum()
    }

    pub fn end_utc_ms(&self) -> Option<i64> {
        self.segments.last().map(|segment| segment.end_utc_ms)
    }

    pub fn is_counted(&self) -> bool {
        !self.closed || self.duration_ms() >= MIN_SESSION_MS
    }
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct GameTotal {
    pub duration_ms: u64,
    pub sessions: usize,
    /// End of the last session that counts.
    pub last_utc_ms: Option<i64>,
}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Report {
    pub total_ms: u64,
    pub sessions: usize,
    pub by_game: BTreeMap<GameId, GameTotal>,
    /// Local days with some play time.
    pub by_day: BTreeMap<NaiveDate, u64>,
    pub by_day_game: BTreeMap<(NaiveDate, GameId), u64>,
    /// Keyed by year and month.
    pub by_month: BTreeMap<(i32, u32), u64>,
    pub busiest_day: Option<NaiveDate>,
    pub longest_session_ms: u64,
}

/// Everything, whatever the day.
pub fn report<Tz: TimeZone>(sessions: &[SessionRecord], timezone: &Tz) -> Report {
    report_between(sessions, timezone, NaiveDate::MIN..=NaiveDate::MAX)
}

/// Only what was played on these local days. A session that also covers other
/// days counts once, with its part of the time. Whether it is long enough to
/// count is decided on the whole session.
pub fn report_between<Tz: TimeZone>(
    sessions: &[SessionRecord],
    timezone: &Tz,
    days: RangeInclusive<NaiveDate>,
) -> Report {
    let mut report = Report::default();
    for session in sessions.iter().filter(|session| session.is_counted()) {
        let mut played = BTreeMap::new();
        for segment in &session.segments {
            split_by_day(segment, timezone, &mut played);
        }
        let mut duration = 0;
        for (day, ms) in played.range(days.clone()) {
            duration += ms;
            *report.by_day.entry(*day).or_default() += ms;
            *report.by_day_game.entry((*day, session.game)).or_default() += ms;
        }
        if duration == 0 {
            continue;
        }
        report.total_ms += duration;
        report.sessions += 1;
        report.longest_session_ms = report.longest_session_ms.max(duration);
        let game = report.by_game.entry(session.game).or_default();
        game.duration_ms += duration;
        game.sessions += 1;
        game.last_utc_ms = game.last_utc_ms.max(session.end_utc_ms());
    }
    for (day, duration) in &report.by_day {
        *report
            .by_month
            .entry((day.year(), day.month()))
            .or_default() += duration;
    }
    // The earliest day wins a tie.
    report.busiest_day = report
        .by_day
        .iter()
        .rev()
        .max_by_key(|(_, duration)| **duration)
        .map(|(day, _)| *day);
    report
}

/// Shares a segment between local days. The measured duration is what is
/// shared: the UTC instants only give the proportions.
fn split_by_day<Tz: TimeZone>(
    segment: &Segment,
    timezone: &Tz,
    days: &mut BTreeMap<NaiveDate, u64>,
) {
    if segment.duration_ms == 0 {
        return;
    }
    let mut day = local_day(segment.start_utc_ms, timezone);
    let span = i128::from(segment.end_utc_ms) - i128::from(segment.start_utc_ms);
    let mut shared = 0;
    if span > 0 {
        while let Some((next, midnight)) = next_midnight(day, timezone)
            && midnight < segment.end_utc_ms
        {
            let before = i128::from(midnight) - i128::from(segment.start_utc_ms);
            let until = (i128::from(segment.duration_ms) * before / span) as u64;
            if until > shared {
                *days.entry(day).or_default() += until - shared;
                shared = until;
            }
            day = next;
        }
    }
    *days.entry(day).or_default() += segment.duration_ms - shared;
}

pub(crate) fn local_day<Tz: TimeZone>(utc_ms: i64, timezone: &Tz) -> NaiveDate {
    DateTime::from_timestamp_millis(utc_ms)
        .unwrap_or_default()
        .with_timezone(timezone)
        .date_naive()
}

fn next_midnight<Tz: TimeZone>(day: NaiveDate, timezone: &Tz) -> Option<(NaiveDate, i64)> {
    let next = day.checked_add_days(Days::new(1))?;
    let midnight = next.and_hms_opt(0, 0, 0)?;
    // Some time zones skip midnight when the clocks change.
    (0..=3).find_map(|hours| {
        timezone
            .from_local_datetime(&(midnight + TimeDelta::hours(hours)))
            .earliest()
            .map(|start| (next, start.timestamp_millis()))
    })
}

#[cfg(test)]
mod tests {
    use chrono_tz::Europe::Paris;

    use super::*;

    fn utc(text: &str) -> i64 {
        DateTime::parse_from_rfc3339(text)
            .unwrap()
            .timestamp_millis()
    }

    fn session(closed: bool, start: &str, duration_ms: u64) -> SessionRecord {
        SessionRecord {
            id: 1,
            game: 1,
            closed,
            segments: vec![Segment {
                start_utc_ms: utc(start),
                end_utc_ms: utc(start) + duration_ms as i64,
                duration_ms,
            }],
        }
    }

    fn day(text: &str) -> NaiveDate {
        text.parse().unwrap()
    }

    #[test]
    fn short_sessions_are_excluded_once_closed() {
        let start = "2026-12-07T16:30:00Z";
        let total = |closed, ms| report(&[session(closed, start, ms)], &Paris).total_ms;
        assert_eq!(total(true, 29_999), 0);
        assert_eq!(total(true, 30_000), 30_000);
        assert_eq!(total(false, 29_999), 29_999);
    }

    #[test]
    fn new_year_night_is_one_session_over_two_years() {
        let night = session(true, "2026-12-31T22:50:00Z", 30 * 60_000);
        let report = report(&[night], &Paris);
        assert_eq!(report.sessions, 1);
        assert_eq!(report.by_day[&day("2026-12-31")], 10 * 60_000);
        assert_eq!(report.by_day[&day("2027-01-01")], 20 * 60_000);
        assert_eq!(report.by_month[&(2026, 12)], 10 * 60_000);
        assert_eq!(report.by_month[&(2027, 1)], 20 * 60_000);
    }

    #[test]
    fn a_period_only_takes_its_part_of_a_session() {
        // 40 s over midnight: each side is under 30 s, the session is not.
        let night = [session(true, "2026-12-31T22:59:40Z", 40_000)];
        for (first, last, ms) in [
            ("2026-12-31", "2026-12-31", 20_000),
            ("2027-01-01", "2027-12-31", 20_000),
            ("2026-12-26", "2027-01-01", 40_000),
        ] {
            let report = report_between(&night, &Paris, day(first)..=day(last));
            assert_eq!((report.total_ms, report.sessions), (ms, 1), "{first}");
            assert_eq!(report.by_game[&1].duration_ms, ms);
            assert_eq!(report.by_game[&1].sessions, 1);
        }
        let before = report_between(&night, &Paris, day("2026-12-01")..=day("2026-12-30"));
        assert_eq!(before, Report::default());
    }

    #[test]
    fn days_of_23_and_25_hours_keep_every_minute() {
        // From midnight to midnight, on the two clock change days in Paris.
        for (date, start, hours) in [
            ("2026-03-29", "2026-03-28T23:00:00Z", 23),
            ("2026-10-25", "2026-10-24T22:00:00Z", 25),
        ] {
            // One hour more on each side.
            let ms = (hours + 2) * 3_600_000;
            let mut long = session(true, start, ms);
            long.segments[0].start_utc_ms -= 3_600_000;
            long.segments[0].end_utc_ms -= 3_600_000;
            let whole = report(std::slice::from_ref(&long), &Paris);
            assert_eq!(whole.by_day[&day(date)], hours * 3_600_000, "{date}");
            assert_eq!(whole.by_day.values().sum::<u64>(), ms);
            let only = report_between(&[long], &Paris, day(date)..=day(date));
            assert_eq!(only.total_ms, hours * 3_600_000);
        }
    }

    #[test]
    fn a_segment_whose_clock_went_backwards_keeps_its_duration() {
        let mut odd = session(true, "2026-12-07T16:30:00Z", 60_000);
        odd.segments[0].end_utc_ms = odd.segments[0].start_utc_ms - 1_000;
        assert_eq!(report(&[odd], &Paris).by_day[&day("2026-12-07")], 60_000);
    }

    #[test]
    fn nothing_played_gives_an_empty_report() {
        assert_eq!(report(&[], &Paris), Report::default());
    }
}

//! The finished sessions of one game, a page at a time.

use std::ops::RangeInclusive;

use chrono::{Datelike, NaiveDate, TimeZone};
use serde::{Deserialize, Serialize};

use crate::report::{SessionRecord, local_day, report_between};
use crate::stats::{Period, days_of};

/// More rows than a tall window shows.
const MOST_ROWS: usize = 50;

/// Which sessions to list.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Span {
    All,
    Week,
    Month,
    Year { year: i32 },
}

#[derive(Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct History {
    /// Finished sessions in this span, those that do not count included.
    pub total: usize,
    /// Of these, the ones too short to count.
    pub uncounted: usize,
    /// Position of the first row. It moves back when the page asked for no
    /// longer exists.
    pub offset: usize,
    /// Years with a session of this game, the last one first.
    pub years: Vec<i32>,
    /// The last one first.
    pub rows: Vec<HistoryRow>,
}

#[derive(Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HistoryRow {
    pub id: i64,
    pub start_utc_ms: i64,
    pub end_utc_ms: i64,
    pub duration_ms: u64,
    pub counted: bool,
    /// Oldest first. What lies between two of them was not counted.
    pub segments: Vec<Part>,
}

#[derive(Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Part {
    pub start_utc_ms: i64,
    pub end_utc_ms: i64,
    pub duration_ms: u64,
}

/// `sessions` are those of one game, in any order.
pub fn history<Tz: TimeZone>(
    sessions: &[SessionRecord],
    span: Span,
    today: NaiveDate,
    offset: usize,
    limit: usize,
    timezone: &Tz,
) -> History {
    let mut finished: Vec<_> = sessions
        .iter()
        .filter(|session| session.closed)
        .filter_map(|session| Some((start(session)?, session)))
        .collect();
    finished.sort_by_key(|(start, session)| std::cmp::Reverse((*start, session.id)));
    let mut years: Vec<_> = finished
        .iter()
        .map(|(start, _)| local_day(*start, timezone).year())
        .collect();
    years.dedup();

    let days = match span {
        Span::All => None,
        Span::Week => Some(days_of(Period::Week, today)),
        Span::Month => Some(days_of(Period::Month, today)),
        Span::Year { year } => Some(days_of(Period::Year { year }, today)),
    };
    if let Some(days) = days {
        finished.retain(|(start, session)| is_in(session, *start, &days, timezone));
    }
    let total = finished.len();
    let uncounted = finished
        .iter()
        .filter(|(_, session)| !session.is_counted())
        .count();
    let limit = limit.clamp(1, MOST_ROWS);
    let last_page = total.saturating_sub(1) / limit * limit;
    let offset = if offset < total { offset } else { last_page };
    let rows = finished
        .into_iter()
        .skip(offset)
        .take(limit)
        .map(|(start_utc_ms, session)| HistoryRow {
            id: session.id,
            start_utc_ms,
            end_utc_ms: session.end_utc_ms().unwrap_or(start_utc_ms),
            duration_ms: session.duration_ms(),
            counted: session.is_counted(),
            segments: session
                .segments
                .iter()
                .map(|segment| Part {
                    start_utc_ms: segment.start_utc_ms,
                    end_utc_ms: segment.end_utc_ms,
                    duration_ms: segment.duration_ms,
                })
                .collect(),
        })
        .collect();
    History {
        total,
        uncounted,
        offset,
        years,
        rows,
    }
}

fn start(session: &SessionRecord) -> Option<i64> {
    session.segments.first().map(|first| first.start_utc_ms)
}

/// The same answer as the totals of these days. A session that does not count
/// has no time in them: the day it started decides.
fn is_in<Tz: TimeZone>(
    session: &SessionRecord,
    start: i64,
    days: &RangeInclusive<NaiveDate>,
    timezone: &Tz,
) -> bool {
    if session.is_counted() {
        report_between(std::slice::from_ref(session), timezone, days.clone()).sessions > 0
    } else {
        days.contains(&local_day(start, timezone))
    }
}

#[cfg(test)]
mod tests {
    use chrono::DateTime;
    use chrono_tz::Europe::Paris;

    use super::*;
    use crate::report::Segment;

    const MINUTE: u64 = 60_000;

    fn session(id: i64, start: &str, minutes: &[u64]) -> SessionRecord {
        let mut at = DateTime::parse_from_rfc3339(start)
            .unwrap()
            .timestamp_millis();
        let segments = minutes
            .iter()
            .map(|minutes| {
                let start_utc_ms = at;
                let duration_ms = minutes * MINUTE;
                let end_utc_ms = at + duration_ms as i64;
                // One minute elsewhere between two segments.
                at = end_utc_ms + MINUTE as i64;
                Segment {
                    start_utc_ms,
                    end_utc_ms,
                    duration_ms,
                }
            })
            .collect();
        SessionRecord {
            id,
            game: 1,
            closed: true,
            segments,
        }
    }

    fn pages(sessions: &[SessionRecord], span: Span, offset: usize, limit: usize) -> History {
        let today = "2027-01-02".parse().unwrap();
        history(sessions, span, today, offset, limit, &Paris)
    }

    fn ids(history: &History) -> Vec<i64> {
        history.rows.iter().map(|row| row.id).collect()
    }

    #[test]
    fn finished_sessions_come_last_first_with_their_segments() {
        let mut running = session(4, "2027-01-02T10:00:00Z", &[5]);
        running.closed = false;
        let sessions = [
            session(1, "2026-12-01T10:00:00Z", &[10]),
            session(2, "2026-12-03T10:00:00Z", &[20, 10]),
            session(3, "2026-12-02T10:00:00Z", &[0]),
            running,
        ];
        let all = pages(&sessions, Span::All, 0, 10);
        assert_eq!(ids(&all), [2, 3, 1]);
        assert_eq!((all.total, all.uncounted), (3, 1));
        let row = &all.rows[0];
        // 31 minutes on the clock, 30 counted.
        assert_eq!(row.duration_ms, 30 * MINUTE);
        assert_eq!(row.end_utc_ms - row.start_utc_ms, 31 * MINUTE as i64);
        assert_eq!(row.segments.len(), 2);
        assert!(!all.rows[1].counted);
    }

    #[test]
    fn a_period_keeps_the_sessions_that_have_time_in_it() {
        let sessions = [
            session(1, "2026-11-30T10:00:00Z", &[10]),
            session(2, "2026-12-31T22:50:00Z", &[30]), // 23:50 to 00:20
            session(3, "2026-12-31T22:59:00Z", &[0]),  // too short, still in 2026
            session(4, "2027-01-01T10:00:00Z", &[10]),
        ];
        assert_eq!(ids(&pages(&sessions, Span::Month, 0, 10)), [4, 2]);
        assert_eq!(ids(&pages(&sessions, Span::Week, 0, 10)), [4, 3, 2]);
        let year = |year| pages(&sessions, Span::Year { year }, 0, 10);
        assert_eq!(ids(&year(2026)), [3, 2, 1]);
        assert_eq!(ids(&year(2027)), [4, 2]);
        assert_eq!(year(2027).years, [2027, 2026]);
    }

    #[test]
    fn a_page_that_no_longer_exists_becomes_the_last_one() {
        let sessions: Vec<_> = (0..9)
            .map(|day| session(day, &format!("2026-12-0{}T10:00:00Z", day + 1), &[5]))
            .collect();
        let page = |count: usize, offset| pages(&sessions[..count], Span::All, offset, 4);
        assert_eq!(page(9, 8).rows.len(), 1);
        let back = page(8, 8);
        assert_eq!((back.offset, back.rows.len()), (4, 4));
        let empty = page(0, 8);
        assert_eq!((empty.offset, empty.total), (0, 0));
        assert_eq!(pages(&sessions, Span::All, 0, 0).rows.len(), 1);
    }

    #[test]
    fn the_page_asks_and_reads_plain_names() {
        let asked: Span = serde_json::from_str(r#"{"kind":"year","year":2025}"#).unwrap();
        assert_eq!(asked, Span::Year { year: 2025 });
        let sent = serde_json::to_value(pages(
            &[session(1, "2026-12-01T10:00:00Z", &[1])],
            Span::All,
            0,
            4,
        ));
        assert_eq!(
            sent.unwrap()["rows"][0]["segments"][0]["durationMs"],
            60_000
        );
    }
}

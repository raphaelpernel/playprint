//! What Aperçu shows for one period. It only arranges what `report` adds up.

use std::cmp::Reverse;
use std::ops::RangeInclusive;

use chrono::{Datelike, Days, Months, NaiveDate, TimeZone};
use serde::{Deserialize, Serialize};

use crate::engine::GameId;
use crate::report::{GameTotal, Report, SessionRecord, report, report_between};

const TOP: usize = 3;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Period {
    /// The last 7 days, today included.
    Week,
    /// The current month, whole.
    Month,
    Year {
        year: i32,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Unit {
    Day,
    Month,
}

#[derive(Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PeriodStats {
    /// First and last day, both included.
    pub from: NaiveDate,
    pub to: NaiveDate,
    /// Set when the tracking started after `from`.
    pub tracking_since: Option<NaiveDate>,
    /// Years the player can choose, oldest first.
    pub years: Vec<i32>,
    pub total_ms: u64,
    pub sessions: usize,
    pub games: usize,
    /// Per day already started, since the tracking exists.
    pub average_ms: u64,
    pub top: Vec<TopGame>,
    /// The games after the top 3.
    pub others: Option<Others>,
    pub unit: Unit,
    pub bars: Vec<Bar>,
    /// False until a first session counts, in any period.
    pub ever_played: bool,
}

#[derive(Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TopGame {
    pub id: GameId,
    pub name: String,
    pub duration_ms: u64,
    pub sessions: usize,
    /// Of the full total: see `shares`.
    pub percent: u64,
}

#[derive(Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Others {
    pub games: usize,
    pub duration_ms: u64,
    pub percent: u64,
}

#[derive(Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Bar {
    /// The day, or the first day of the month.
    pub start: NaiveDate,
    pub total_ms: u64,
    /// In the order of `top`, then `others` if there are some.
    pub parts: Vec<u64>,
}

/// `since` is the day the tracking started, if it did.
pub fn period_stats<Tz: TimeZone>(
    sessions: &[SessionRecord],
    period: Period,
    today: NaiveDate,
    since: Option<NaiveDate>,
    timezone: &Tz,
    name: impl Fn(GameId) -> String,
) -> PeriodStats {
    let days = days_of(period, today);
    let (from, to) = (*days.start(), *days.end());
    let report = report_between(sessions, timezone, days);
    let ranking = ranking(&report);
    let times: Vec<_> = ranking.iter().map(|(_, all)| all.duration_ms).collect();
    let percents = shares(&times);
    let (first, rest) = ranking.split_at(ranking.len().min(TOP));
    let top: Vec<_> = first
        .iter()
        .zip(&percents)
        .map(|((game, total), percent)| TopGame {
            id: *game,
            name: name(*game),
            duration_ms: total.duration_ms,
            sessions: total.sessions,
            percent: *percent,
        })
        .collect();
    let others = (!rest.is_empty()).then(|| Others {
        games: rest.len(),
        duration_ms: times[first.len()..].iter().sum(),
        percent: share_of_others(&percents),
    });

    let unit = match period {
        Period::Week | Period::Month => Unit::Day,
        Period::Year { .. } => Unit::Month,
    };
    let start = since.map_or(from, |since| since.max(from));
    let counted_days = (to.min(today) - start).num_days().max(0) as u64 + 1;
    let first_year = since.map_or(today.year(), |since| since.year().min(today.year()));
    PeriodStats {
        from,
        to,
        tracking_since: since.filter(|since| (from..=to).contains(since) && *since > from),
        years: (first_year..=today.year()).collect(),
        total_ms: report.total_ms,
        sessions: report.sessions,
        games: report.by_game.len(),
        average_ms: report.total_ms / counted_days,
        bars: bars(&report, from..=to, unit, &top, others.is_some()),
        top,
        others,
        unit,
        ever_played: report.total_ms > 0 || self::report(sessions, timezone).total_ms > 0,
    }
}

/// The most played first. The older game wins a tie.
pub(crate) fn ranking(report: &Report) -> Vec<(GameId, GameTotal)> {
    let mut ranking: Vec<_> = report.by_game.iter().map(|(id, all)| (*id, *all)).collect();
    ranking.sort_by_key(|(game, total)| (Reverse(total.duration_ms), *game));
    ranking
}

/// What each game is of the total, in whole percents, for the whole ranking at
/// once: the only rule, for Aperçu and for what is shared. A game under 1 is
/// written "< 1 %" and never gains a point. The others are rounded down, then those
/// that lost one half or more may gain one, the greatest loss first, equal times
/// together or not at all. It stops when these shares and the real weight of the
/// games under 1, rounded up, would go above 100. An exact share never changes.
pub(crate) fn shares(parts: &[u64]) -> Vec<u64> {
    let total: u128 = parts.iter().map(|part| u128::from(*part)).sum();
    if total == 0 {
        return vec![0; parts.len()];
    }
    let hundredfold: Vec<_> = parts.iter().map(|part| u128::from(*part) * 100).collect();
    let mut shares: Vec<_> = hundredfold
        .iter()
        .map(|part| (part / total) as u64)
        .collect();
    let tiny: u128 = hundredfold.iter().filter(|part| **part < total).sum();
    let mut spare = 100 - shares.iter().sum::<u64>() - tiny.div_ceil(total) as u64;
    let lost = |index: usize| hundredfold[index] % total;
    let mut order: Vec<_> = (0..parts.len())
        .filter(|index| shares[*index] > 0 && lost(*index) * 2 >= total)
        .collect();
    order.sort_by_key(|index| (Reverse(lost(*index)), Reverse(parts[*index])));
    for equals in order.chunk_by(|one, other| parts[*one] == parts[*other]) {
        if equals.len() as u64 > spare {
            break;
        }
        spare -= equals.len() as u64;
        for index in equals {
            shares[*index] += 1;
        }
    }
    shares
}

/// The share of the games after the first three: what these leave, as displayed.
fn share_of_others(shares: &[u64]) -> u64 {
    100 - shares.iter().take(TOP).sum::<u64>()
}

/// The place of a day among the bars of its period.
pub(crate) fn bar_of(day: NaiveDate, from: NaiveDate, unit: Unit) -> usize {
    match unit {
        Unit::Day => (day - from).num_days() as usize,
        Unit::Month => day.month0() as usize,
    }
}

pub(crate) fn days_of(period: Period, today: NaiveDate) -> RangeInclusive<NaiveDate> {
    let last_of_month = |first: NaiveDate| first + Months::new(1) - Days::new(1);
    match period {
        Period::Week => today - Days::new(6)..=today,
        Period::Month => {
            let first = today - Days::new(u64::from(today.day0()));
            first..=last_of_month(first)
        }
        Period::Year { year } => {
            // The page only offers real years; any other one means this year.
            let year = if (1970..=today.year()).contains(&year) {
                year
            } else {
                today.year()
            };
            let first = |month| NaiveDate::from_ymd_opt(year, month, 1).unwrap_or(today);
            first(1)..=last_of_month(first(12))
        }
    }
}

fn bars(
    report: &Report,
    days: RangeInclusive<NaiveDate>,
    unit: Unit,
    top: &[TopGame],
    others: bool,
) -> Vec<Bar> {
    let mut bars: Vec<Bar> = days
        .start()
        .iter_days()
        .take_while(|day| day <= days.end())
        .filter(|day| unit == Unit::Day || day.day() == 1)
        .map(|start| Bar {
            start,
            total_ms: 0,
            parts: vec![0; top.len() + usize::from(others)],
        })
        .collect();
    for ((day, game), ms) in &report.by_day_game {
        let part = top
            .iter()
            .position(|ranked| ranked.id == *game)
            .unwrap_or(top.len());
        if let Some(bar) = bars.get_mut(bar_of(*day, *days.start(), unit)) {
            bar.total_ms += ms;
            bar.parts[part] += ms;
        }
    }
    bars
}

#[cfg(test)]
mod tests {
    use chrono::DateTime;
    use chrono_tz::Europe::Paris;

    use super::*;
    use crate::report::Segment;

    const HOUR: u64 = 3_600_000;

    fn day(text: &str) -> NaiveDate {
        text.parse().unwrap()
    }

    fn played(game: GameId, start: &str, duration_ms: u64) -> SessionRecord {
        let start_utc_ms = DateTime::parse_from_rfc3339(start)
            .unwrap()
            .timestamp_millis();
        SessionRecord {
            id: start_utc_ms,
            game,
            closed: true,
            segments: vec![Segment {
                start_utc_ms,
                end_utc_ms: start_utc_ms + duration_ms as i64,
                duration_ms,
            }],
        }
    }

    fn stats(sessions: &[SessionRecord], period: Period, today: &str, since: &str) -> PeriodStats {
        let name = |game| format!("Game {game}");
        let stats = period_stats(sessions, period, day(today), Some(day(since)), &Paris, name);
        // Whatever the period, every way to add up gives the same total.
        let top: u64 = stats.top.iter().map(|game| game.duration_ms).sum();
        let others = stats.others.as_ref().map_or(0, |rest| rest.duration_ms);
        assert_eq!(top + others, stats.total_ms);
        assert_eq!(
            stats.bars.iter().map(|bar| bar.total_ms).sum::<u64>(),
            stats.total_ms
        );
        for bar in &stats.bars {
            assert_eq!(bar.parts.iter().sum::<u64>(), bar.total_ms);
        }
        stats
    }

    #[test]
    fn the_week_is_the_last_seven_days_with_today() {
        let sessions = [
            played(1, "2026-12-06T22:30:00Z", HOUR), // half on the 6th, half on the 7th
            played(1, "2026-12-13T10:00:00Z", HOUR),
            played(2, "2026-12-13T12:00:00Z", 2 * HOUR),
        ];
        let week = stats(&sessions, Period::Week, "2026-12-13", "2026-10-01");
        assert_eq!((week.from, week.to), (day("2026-12-07"), day("2026-12-13")));
        assert_eq!((week.unit, week.bars.len()), (Unit::Day, 7));
        assert_eq!(week.total_ms, 7 * HOUR / 2);
        assert_eq!((week.sessions, week.games), (3, 2));
        assert_eq!(week.bars[0].parts, [0, HOUR / 2]);
        assert_eq!(week.bars[6].parts, [2 * HOUR, HOUR]);
        assert_eq!(week.average_ms, HOUR / 2);
        assert_eq!(week.tracking_since, None);
        let names: Vec<_> = week.top.iter().map(|game| &*game.name).collect();
        assert_eq!(names, ["Game 2", "Game 1"]);
        assert_eq!((week.top[0].percent, week.top[1].percent), (57, 43));
    }

    #[test]
    fn after_three_games_the_rest_is_grouped_and_stays_in_the_total() {
        let sessions: Vec<_> = (1..=5)
            .map(|game| played(game, "2026-12-13T10:00:00Z", (6 - game as u64) * HOUR))
            .collect();
        let week = stats(&sessions, Period::Week, "2026-12-14", "2026-12-01");
        assert_eq!((week.top.len(), week.games), (3, 5));
        assert_eq!(week.top[0].percent, 33); // 5 h of 15 h, not of 12 h
        let others = week.others.unwrap();
        assert_eq!((others.games, others.duration_ms), (2, 3 * HOUR));
        assert_eq!(others.percent, 20);
        assert_eq!(week.bars[5].parts, [5 * HOUR, 4 * HOUR, 3 * HOUR, 3 * HOUR]);
    }

    #[test]
    fn shares_never_contradict_each_other() {
        let is = |parts: &[u64], expected: &[u64], others: u64| {
            let shares = shares(parts);
            assert_eq!(shares, expected, "{parts:?}");
            assert_eq!(share_of_others(&shares), others, "{parts:?}");
        };
        // An exact share never changes, however many games are under 1 %.
        is(&[900, 50, 30, 5, 5, 5, 5], &[90, 5, 3, 0, 0, 0, 0], 2);
        let mut crowd = vec![400, 300, 200];
        crowd.extend([5; 20]);
        let mut expected = vec![40, 30, 20];
        expected.extend([0; 20]);
        is(&crowd, &expected, 10);
        // "60 %, 39 %, < 1 %": what is written still fits in 100.
        is(&[599, 399, 2], &[60, 39, 0], 1);
        is(&[997, 3], &[99, 0], 1);
        is(&[505, 495], &[51, 49], 0);
        // Under one half, nothing is gained.
        is(&[1, 1, 1], &[33, 33, 33], 1);
        // The same time has the same share after the third place.
        is(&[5, 5, 5, 5, 1], &[24, 24, 24, 24, 4], 28);
        is(&[5, 0], &[100, 0], 0);
        is(&[0, 0], &[0, 0], 100);
        let mut seed = 7_u64;
        for size in (1..=40).cycle().take(4_000) {
            let mut parts: Vec<_> = (0..size)
                .map(|_| {
                    seed = seed * 16_807 % 2_147_483_647;
                    1 + seed % [3, 1_000, 1_000_000][size % 3]
                })
                .collect();
            parts.sort_by_key(|part| Reverse(*part));
            let total: u64 = parts.iter().sum();
            let shares = shares(&parts);
            let mut tiny = 0;
            for (part, share) in parts.iter().zip(&shares) {
                let (exact, whole) = (part * 100, share * total);
                if exact < total {
                    assert_eq!(*share, 0);
                    tiny += part;
                } else if exact % total == 0 {
                    assert_eq!(whole, exact, "{parts:?} {shares:?}");
                } else {
                    // Never a full point away, and never up by more than a half.
                    assert!(whole < exact + total && exact < whole + total);
                    assert!(whole <= exact || (whole - exact) * 2 <= total);
                }
            }
            // The real weight of those under 1 % keeps its room.
            let written: u64 = shares.iter().sum();
            assert!(written + (tiny * 100).div_ceil(total) <= 100, "{parts:?}");
            for (pair, share) in parts.windows(2).zip(shares.windows(2)) {
                assert!(share[0] >= share[1], "{parts:?} {shares:?}");
                assert!(pair[0] != pair[1] || share[0] == share[1], "{parts:?}");
            }
            // The others together are never less than their own shares.
            let others = share_of_others(&shares);
            assert!(others >= shares.iter().skip(TOP).sum());
            assert_eq!(others + shares.iter().take(TOP).sum::<u64>(), 100);
        }
    }

    #[test]
    fn a_month_is_whole_and_averages_the_days_already_started() {
        let sessions = [played(1, "2028-02-10T10:00:00Z", 10 * HOUR)];
        let month = stats(&sessions, Period::Month, "2028-02-20", "2027-01-01");
        assert_eq!(
            (month.from, month.to, month.bars.len()),
            (day("2028-02-01"), day("2028-02-29"), 29)
        );
        assert_eq!(month.average_ms, HOUR / 2);

        // The tracking started on the 11th: ten days, not twenty.
        let partial = stats(&[], Period::Month, "2028-02-20", "2028-02-11");
        assert_eq!(partial.tracking_since, Some(day("2028-02-11")));
        let sessions = [played(1, "2028-02-12T10:00:00Z", 10 * HOUR)];
        let partial = stats(&sessions, Period::Month, "2028-02-20", "2028-02-11");
        assert_eq!(partial.average_ms, HOUR);
    }

    #[test]
    fn new_year_night_is_one_session_in_each_year() {
        let sessions = [played(1, "2026-12-31T22:50:00Z", HOUR / 2)];
        for (year, ms, month) in [(2026, HOUR / 6, 11), (2027, HOUR / 3, 0)] {
            let year = stats(&sessions, Period::Year { year }, "2027-01-01", "2026-06-01");
            assert_eq!((year.total_ms, year.sessions), (ms, 1));
            assert_eq!((year.unit, year.bars.len()), (Unit::Month, 12));
            assert_eq!(year.bars[month].total_ms, ms);
            assert_eq!(year.years, [2026, 2027]);
        }
        // Across New Year, the last seven days hold the whole session.
        let week = stats(&sessions, Period::Week, "2027-01-01", "2026-06-01");
        assert_eq!((week.total_ms, week.sessions), (HOUR / 2, 1));
    }

    #[test]
    fn clock_changes_do_not_move_a_bar() {
        // 02:30 to 04:30 on the wall in March is one hour of play.
        let sessions = [
            played(1, "2026-03-29T00:30:00Z", HOUR),
            played(1, "2026-03-31T21:30:00Z", HOUR), // 23:30 to 00:30
        ];
        let month = stats(&sessions, Period::Month, "2026-03-31", "2026-01-01");
        assert_eq!(month.bars[28].total_ms, HOUR);
        assert_eq!(month.bars[30].total_ms, HOUR / 2);
        assert_eq!(month.bars.len(), 31);
    }

    #[test]
    fn an_empty_period_knows_whether_older_sessions_exist() {
        let empty = stats(&[], Period::Week, "2026-12-13", "2026-12-13");
        assert!(!empty.ever_played);
        assert_eq!((empty.total_ms, empty.average_ms, empty.games), (0, 0, 0));
        assert_eq!(empty.tracking_since, Some(day("2026-12-13")));
        assert_eq!(empty.bars.len(), 7);

        let old = [played(1, "2026-11-01T10:00:00Z", HOUR)];
        let quiet = stats(&old, Period::Week, "2026-12-13", "2026-11-01");
        assert!(quiet.ever_played && quiet.top.is_empty() && quiet.others.is_none());

        // Too short to count: still nothing.
        let short = [played(1, "2026-12-13T10:00:00Z", 29_000)];
        assert!(!stats(&short, Period::Week, "2026-12-13", "2026-12-01").ever_played);
    }

    #[test]
    fn a_running_session_counts_before_thirty_seconds() {
        let mut running = played(1, "2026-12-13T10:00:00Z", 4_000);
        running.closed = false;
        let week = stats(&[running], Period::Week, "2026-12-13", "2026-12-13");
        assert_eq!((week.total_ms, week.sessions), (4_000, 1));
        assert_eq!(week.top[0].percent, 100);
    }

    #[test]
    fn an_impossible_year_is_the_current_one() {
        for year in [i32::MIN, 0, 2027, i32::MAX] {
            let stats = stats(&[], Period::Year { year }, "2026-12-13", "2026-12-01");
            assert_eq!(stats.from, day("2026-01-01"));
        }
    }

    #[test]
    fn the_page_gets_plain_dates_and_names() {
        let sent = serde_json::to_value(stats(&[], Period::Week, "2026-12-13", "2026-12-09"));
        let sent = sent.unwrap();
        assert_eq!(sent["from"], "2026-12-07");
        assert_eq!(sent["trackingSince"], "2026-12-09");
        assert_eq!(sent["unit"], "day");
        let asked: Period = serde_json::from_str(r#"{"kind":"year","year":2025}"#).unwrap();
        assert_eq!(asked, Period::Year { year: 2025 });
    }
}

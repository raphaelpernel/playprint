//! What the Rewind and the shared card say about one period. The hidden games
//! leave before anything is added up, then the totals are those of Aperçu.

use std::collections::{BTreeSet, HashMap};

use chrono::{Datelike, Days, Months, NaiveDate, TimeZone};
use serde::Serialize;

use crate::engine::GameId;
use crate::report::{Report, SessionRecord, report_between};
use crate::stats::{Others, Period, Unit, bar_of, days_of, period_stats, ranking, shares};
use crate::store::CardChoice;

/// Parts of a month in `texture`.
const QUARTERS: usize = 4;
/// Below, a busiest day or a longest session says nothing.
const ENOUGH: usize = 3;

/// What a card is made from, read once: nothing moves while the player chooses
/// what to show, neither a running session nor the day at midnight.
pub(crate) struct Reading {
    /// Which one it is, as the page numbers them. The Rewind keeps none.
    pub opening: u64,
    pub sessions: Vec<SessionRecord>,
    pub names: HashMap<GameId, String>,
    pub today: NaiveDate,
}

/// What the share screen opens on.
#[derive(Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OpenCard {
    /// The figures stop here until the card is opened again.
    pub taken_utc_ms: i64,
    /// Of every period, as `Overview::total_ms`: another one means newer time.
    pub total_ms: u64,
    /// The game whose session was going on and is counted in the period. Another
    /// one may be played since: this is about the card.
    pub running: Option<GameId>,
    /// Every game of the period, hidden or not, to choose from. Never drawn.
    pub games: Vec<RankedGame>,
    /// Those of other periods too.
    pub hidden: BTreeSet<GameId>,
    pub choice: CardChoice,
}

/// All that the Rewind shows, read at one instant. It is private: no game is left
/// out, and the figures of a year are those of Aperçu.
#[derive(Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Rewind {
    pub today: NaiveDate,
    /// As in Aperçu: also what is dated after today, which no year here can show.
    pub total_ms: u64,
    /// The years with some play, oldest first.
    pub years: Vec<ShareFigures>,
    /// The games that the shared card will leave out, of any period.
    pub hidden: BTreeSet<GameId>,
    pub choice: CardChoice,
}

#[derive(Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShareFigures {
    /// First and last day, both included.
    pub from: NaiveDate,
    pub to: NaiveDate,
    /// Set when the tracking started after `from`.
    pub tracking_since: Option<NaiveDate>,
    pub total_ms: u64,
    /// A session over midnight counts once.
    pub sessions: usize,
    pub days_played: usize,
    /// All that was not played on the two longest days. The strengthened drawing of
    /// two days leaves little by little while it grows.
    pub outside_two_days_ms: u64,
    /// All of them, the most played first.
    pub games: Vec<RankedGame>,
    /// The games after the first three.
    pub others: Option<Others>,
    pub unit: Unit,
    /// 12 months, 7 days, or the days of the month.
    pub zones: Vec<Zone>,
    /// The hours of a year by quarter of month, else nothing.
    pub texture: Vec<u64>,
    pub fact: Option<Fact>,
    /// Why there is nothing to show, if so.
    pub empty: Option<Empty>,
}

#[derive(Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RankedGame {
    pub id: GameId,
    pub name: String,
    pub duration_ms: u64,
    pub sessions: usize,
    /// See `shares` in `stats.rs`, the rule of Aperçu too.
    pub percent: u64,
}

#[derive(Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Zone {
    /// The day, or the first day of the month.
    pub start: NaiveDate,
    pub total_ms: u64,
    /// In the order of the ranking.
    pub games: Vec<u64>,
}

/// Something true that the player can check in the history of the games. A day
/// and a duration, never an hour.
#[derive(Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Fact {
    pub kind: FactKind,
    /// The busiest day, or the day the longest session began.
    pub day: NaiveDate,
    pub duration_ms: u64,
    /// The game of the session, or the most played one of the day.
    pub game: GameId,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum FactKind {
    Day,
    Session,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Empty {
    /// No session ever counted.
    Never,
    /// None in this period.
    Nothing,
    /// Every game played in this period is hidden.
    Hidden,
}

/// `since` is the day the tracking started without the hidden games, if it did:
/// `Store::tracking_since_without`, with the same `hidden`. The date of Aperçu
/// would say when a hidden game was added or played.
pub fn share_figures<Tz: TimeZone>(
    sessions: &[SessionRecord],
    hidden: &BTreeSet<GameId>,
    period: Period,
    today: NaiveDate,
    since: Option<NaiveDate>,
    timezone: &Tz,
    name: impl Fn(GameId) -> String,
) -> ShareFigures {
    let visible: Vec<_> = sessions
        .iter()
        .filter(|session| !hidden.contains(&session.game))
        .cloned()
        .collect();
    let days = days_of(period, today);
    let stats = period_stats(&visible, period, today, since, timezone, &name);
    let report = report_between(&visible, timezone, days.clone());

    let ranking = ranking(&report);
    let times: Vec<_> = ranking.iter().map(|(_, all)| all.duration_ms).collect();
    let games: Vec<_> = ranking
        .into_iter()
        .zip(shares(&times))
        .map(|((id, total), percent)| RankedGame {
            id,
            name: name(id),
            duration_ms: total.duration_ms,
            sessions: total.sessions,
            percent,
        })
        .collect();

    let mut zones: Vec<_> = stats
        .bars
        .iter()
        .map(|bar| Zone {
            start: bar.start,
            total_ms: bar.total_ms,
            games: vec![0; games.len()],
        })
        .collect();
    for ((day, game), ms) in &report.by_day_game {
        let zone = zones.get_mut(bar_of(*day, stats.from, stats.unit));
        let rank = games.iter().position(|ranked| ranked.id == *game);
        if let (Some(zone), Some(rank)) = (zone, rank) {
            zone.games[rank] += ms;
        }
    }

    let empty = (report.total_ms == 0).then(|| {
        if report_between(sessions, timezone, days.clone()).total_ms > 0 {
            Empty::Hidden
        } else if stats.ever_played || crate::report::report(sessions, timezone).total_ms > 0 {
            Empty::Nothing
        } else {
            Empty::Never
        }
    });
    ShareFigures {
        from: stats.from,
        to: stats.to,
        tracking_since: stats.tracking_since,
        total_ms: stats.total_ms,
        sessions: stats.sessions,
        outside_two_days_ms: outside_two_days(&report),
        days_played: report.by_day.values().filter(|ms| **ms > 0).count(),
        fact: busiest_day(&report, &games)
            .or_else(|| longest_session(&visible, timezone, stats.from, stats.to)),
        games,
        others: stats.others,
        unit: stats.unit,
        zones,
        texture: texture(&report, stats.unit),
        empty,
    }
}

fn outside_two_days(report: &Report) -> u64 {
    let mut days: Vec<_> = report.by_day.values().copied().collect();
    days.sort_unstable();
    days.iter().rev().skip(2).sum()
}

/// The busiest day, when at least three were played and none equals it.
fn busiest_day(report: &Report, games: &[RankedGame]) -> Option<Fact> {
    let day = report.busiest_day?;
    let duration_ms = report.by_day[&day];
    let equals = report.by_day.values().filter(|ms| **ms == duration_ms);
    if report.by_day.len() < ENOUGH || equals.count() > 1 {
        return None;
    }
    let of_day = |game: GameId| report.by_day_game.get(&(day, game)).copied().unwrap_or(0);
    let game = games
        .iter()
        .rev()
        .max_by_key(|game| of_day(game.id))
        .map(|game| game.id)?;
    Some(Fact {
        kind: FactKind::Day,
        day,
        duration_ms,
        game,
    })
}

/// The longest session, when there are at least three and none equals it. Nothing
/// when the period cuts it: its real length would not be said.
fn longest_session<Tz: TimeZone>(
    sessions: &[SessionRecord],
    timezone: &Tz,
    from: NaiveDate,
    to: NaiveDate,
) -> Option<Fact> {
    let mut inside: Vec<_> = sessions
        .iter()
        .map(|session| {
            (
                session,
                report_between(std::slice::from_ref(session), timezone, from..=to),
            )
        })
        .filter(|(_, part)| part.total_ms > 0)
        .collect();
    inside.sort_by_key(|(session, _)| std::cmp::Reverse(session.duration_ms()));
    let [(session, part), (second, _), _, ..] = &inside[..] else {
        return None;
    };
    let duration_ms = session.duration_ms();
    if second.duration_ms() == duration_ms || part.total_ms != duration_ms {
        return None;
    }
    Some(Fact {
        kind: FactKind::Session,
        day: *part.by_day.keys().next()?,
        duration_ms,
        game: session.game,
    })
}

fn texture(report: &Report, unit: Unit) -> Vec<u64> {
    if unit == Unit::Day {
        return Vec::new();
    }
    let mut parts = vec![0; 12 * QUARTERS];
    for (day, ms) in &report.by_day {
        let first = *day - Days::new(u64::from(day.day0()));
        let length = (first + Months::new(1) - first).num_days() as usize;
        parts[day.month0() as usize * QUARTERS + day.day0() as usize * QUARTERS / length] += ms;
    }
    parts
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

    fn figures(
        sessions: &[SessionRecord],
        hidden: &[GameId],
        period: Period,
        today: &str,
    ) -> ShareFigures {
        let since = Some(day("2025-10-04"));
        let name = |game| format!("Game {game}");
        let hidden = hidden.iter().copied().collect();
        let figures = share_figures(sessions, &hidden, period, day(today), since, &Paris, name);

        // The same as Aperçu over the games that are left.
        let left: Vec<_> = sessions
            .iter()
            .filter(|session| !hidden.contains(&session.game))
            .cloned()
            .collect();
        let stats = period_stats(&left, period, day(today), since, &Paris, name);
        assert_eq!(figures.total_ms, stats.total_ms);
        assert_eq!(figures.sessions, stats.sessions);
        assert_eq!(figures.games.len(), stats.games);
        assert_eq!(figures.others, stats.others);
        assert_eq!((figures.from, figures.to), (stats.from, stats.to));
        for (game, top) in figures.games.iter().zip(&stats.top) {
            assert_eq!(
                (game.id, game.duration_ms, game.percent),
                (top.id, top.duration_ms, top.percent)
            );
        }
        // Every way to add up gives the same total.
        let of_games: u64 = figures.games.iter().map(|game| game.duration_ms).sum();
        assert_eq!(of_games, figures.total_ms);
        assert_eq!(figures.zones.len(), stats.bars.len());
        for (zone, bar) in figures.zones.iter().zip(&stats.bars) {
            assert_eq!((zone.start, zone.total_ms), (bar.start, bar.total_ms));
            assert_eq!(zone.games.iter().sum::<u64>(), zone.total_ms);
        }
        for (rank, game) in figures.games.iter().enumerate() {
            let zones: u64 = figures.zones.iter().map(|zone| zone.games[rank]).sum();
            assert_eq!(zones, game.duration_ms);
        }
        if figures.unit == Unit::Month {
            assert_eq!(figures.texture.iter().sum::<u64>(), figures.total_ms);
        }
        let rest = figures.games.iter().skip(3).map(|game| game.percent);
        assert!(rest.sum::<u64>() <= figures.others.as_ref().map_or(0, |rest| rest.percent));
        figures
    }

    const YEAR: Period = Period::Year { year: 2026 };

    #[test]
    fn a_hidden_game_is_nowhere_in_the_figures() {
        let mut sessions: Vec<_> = (1..=6)
            .map(|game| {
                played(
                    game,
                    &format!("2026-12-{:02}T10:00:00Z", 6 + game),
                    game as u64 * HOUR,
                )
            })
            .collect();
        sessions.push(played(6, "2026-12-13T20:00:00Z", 9 * HOUR));
        let all = figures(&sessions, &[], Period::Week, "2026-12-13");
        assert_eq!((all.games.len(), all.fact.as_ref().unwrap().game), (6, 6));
        let sent = figures(&sessions, &[6], Period::Week, "2026-12-13");
        assert_eq!(sent.total_ms, 15 * HOUR);
        assert_eq!((sent.sessions, sent.days_played), (5, 5));
        assert_eq!(sent.others.as_ref().unwrap().games, 2);
        let fact = sent.fact.as_ref().unwrap();
        assert_eq!((fact.game, fact.day), (5, day("2026-12-11")));
        let sent = serde_json::to_string(&sent).unwrap();
        assert!(!sent.contains("Game 6") && !sent.contains("\"id\":6"));
    }

    #[test]
    fn equal_times_have_equal_shares_in_the_whole_list() {
        let sessions: Vec<_> = [5, 5, 5, 5, 1]
            .into_iter()
            .zip(1..)
            .map(|(hours, game)| {
                played(
                    game,
                    &format!("2026-12-{:02}T10:00:00Z", 6 + game),
                    hours * HOUR,
                )
            })
            .collect();
        let week = figures(&sessions, &[], Period::Week, "2026-12-13");
        let list: Vec<_> = week.games.iter().map(|game| game.percent).collect();
        assert_eq!(list, [24, 24, 24, 24, 4]);
        assert_eq!(week.others.unwrap().percent, 28);
    }

    #[test]
    fn the_first_session_over_new_year_is_shared_and_counted_once() {
        let night = [played(1, "2026-12-31T22:50:00Z", HOUR / 2)];
        let old = figures(&night, &[], YEAR, "2027-01-01");
        assert_eq!(
            (old.total_ms, old.sessions, old.days_played),
            (HOUR / 6, 1, 1)
        );
        assert_eq!(old.zones[11].games, [HOUR / 6]);
        assert_eq!(old.texture[47], HOUR / 6);
        let new = figures(&night, &[], Period::Year { year: 2027 }, "2027-01-01");
        assert_eq!((new.zones[0].total_ms, new.sessions), (HOUR / 3, 1));
        let week = figures(&night, &[], Period::Week, "2027-01-01");
        assert_eq!((week.sessions, week.days_played), (1, 2));
        assert_eq!(
            (week.zones[5].total_ms, week.zones[6].total_ms),
            (HOUR / 6, HOUR / 3)
        );
    }

    #[test]
    fn a_month_has_one_zone_a_day_whatever_its_length() {
        for (today, zones) in [
            ("2026-02-10", 28),
            ("2028-02-10", 29),
            ("2026-04-10", 30),
            ("2026-03-10", 31),
        ] {
            assert_eq!(figures(&[], &[], Period::Month, today).zones.len(), zones);
        }
        // The last night of March, after the clocks changed on the 29th.
        let sessions = [
            played(1, "2026-03-29T00:30:00Z", HOUR),
            played(1, "2026-03-31T21:30:00Z", HOUR),
        ];
        let month = figures(&sessions, &[], Period::Month, "2026-03-31");
        assert_eq!(
            (month.zones[28].total_ms, month.zones[30].total_ms),
            (HOUR, HOUR / 2)
        );
        assert_eq!((month.sessions, month.days_played), (2, 2));
        let autumn = [played(1, "2026-10-24T22:00:00Z", 25 * HOUR)];
        let month = figures(&autumn, &[], Period::Month, "2026-10-31");
        assert_eq!(month.zones[24].total_ms, 25 * HOUR);
        assert_eq!(month.days_played, 1);
    }

    #[test]
    fn the_fact_is_the_busiest_day_then_the_longest_session_then_nothing() {
        let fact = |sessions: &[SessionRecord]| figures(sessions, &[], YEAR, "2026-12-31").fact;
        let mut sessions = vec![
            played(1, "2026-12-07T10:00:00Z", HOUR),
            played(2, "2026-12-08T10:00:00Z", 2 * HOUR),
        ];
        assert_eq!(fact(&sessions), None); // two days, two sessions
        sessions.push(played(1, "2026-12-08T20:00:00Z", 3 * HOUR));
        let session = fact(&sessions).unwrap(); // three sessions over two days
        assert_eq!(
            (session.kind, session.duration_ms),
            (FactKind::Session, 3 * HOUR)
        );
        sessions.push(played(2, "2026-12-09T10:00:00Z", HOUR));
        let busiest = fact(&sessions).unwrap();
        assert_eq!(
            (busiest.kind, busiest.day, busiest.duration_ms, busiest.game),
            (FactKind::Day, day("2026-12-08"), 5 * HOUR, 1)
        );
        // Another day as long: no day is the busiest one, one session is the longest.
        sessions.push(played(2, "2026-12-10T10:00:00Z", 5 * HOUR));
        let tied = fact(&sessions).unwrap();
        assert_eq!(
            (tied.kind, tied.day),
            (FactKind::Session, day("2026-12-10"))
        );
        let equal: Vec<_> = (7..=9)
            .map(|date| played(1, &format!("2026-12-{date:02}T10:00:00Z"), HOUR))
            .collect();
        assert_eq!(fact(&equal), None);
    }

    #[test]
    fn a_session_cut_by_the_period_is_not_called_the_longest() {
        let sessions = [
            played(1, "2026-12-31T20:00:00Z", 5 * HOUR),
            played(1, "2026-12-30T10:00:00Z", HOUR),
            played(1, "2026-12-30T14:00:00Z", HOUR / 2),
        ];
        assert_eq!(figures(&sessions, &[], YEAR, "2026-12-31").fact, None);
        let week = figures(&sessions, &[], Period::Week, "2027-01-01");
        assert_eq!(week.fact.unwrap().duration_ms, 3 * HOUR); // three days: the busiest
    }

    #[test]
    fn nothing_to_show_says_why() {
        let sessions = [played(1, "2026-12-07T10:00:00Z", HOUR)];
        let reason = |sessions: &[SessionRecord], hidden: &[GameId], today| {
            figures(sessions, hidden, Period::Week, today).empty
        };
        assert_eq!(reason(&sessions, &[], "2026-12-10"), None);
        assert_eq!(reason(&sessions, &[1], "2026-12-10"), Some(Empty::Hidden));
        assert_eq!(reason(&sessions, &[], "2026-12-30"), Some(Empty::Nothing));
        assert_eq!(reason(&sessions, &[1], "2026-12-30"), Some(Empty::Nothing));
        assert_eq!(reason(&[], &[], "2026-12-10"), Some(Empty::Never));
    }

    #[test]
    fn the_time_outside_two_days_starts_from_nothing() {
        let mut sessions = vec![
            played(1, "2026-12-07T10:00:00Z", 2 * HOUR),
            played(2, "2026-12-20T10:00:00Z", 3 * HOUR),
        ];
        let outside = |sessions: &[SessionRecord], period| {
            figures(sessions, &[], period, "2026-12-31").outside_two_days_ms
        };
        assert_eq!(outside(&sessions, YEAR), 0);
        // Its first second counts while it runs.
        let mut running = played(1, "2026-12-31T10:00:00Z", 1_000);
        running.closed = false;
        sessions.push(running);
        assert_eq!(outside(&sessions, YEAR), 1_000);
        assert_eq!(outside(&sessions, Period::Month), 1_000);
        sessions.push(played(1, "2026-12-30T10:00:00Z", 4 * HOUR));
        assert_eq!(outside(&sessions, YEAR), 2 * HOUR + 1_000);
        assert_eq!(outside(&[], YEAR), 0);
    }

    #[test]
    fn three_seconds_of_a_running_session_are_enough() {
        let mut running = played(1, "2026-12-13T10:00:00Z", 3_000);
        running.closed = false;
        let week = figures(&[running], &[], Period::Week, "2026-12-13");
        assert_eq!(
            (week.total_ms, week.games[0].percent, week.empty),
            (3_000, 100, None)
        );
    }

    #[test]
    fn the_page_gets_the_names_it_expects() {
        let sessions = [played(1, "2026-12-07T10:00:00Z", HOUR)];
        let sent = serde_json::to_value(figures(&sessions, &[1], YEAR, "2026-12-13")).unwrap();
        assert_eq!(
            (&sent["empty"], &sent["unit"]),
            (&"hidden".into(), &"month".into())
        );
        assert_eq!(
            (&sent["daysPlayed"], &sent["fact"]),
            (&0.into(), &().into())
        );
        assert_eq!(sent["zones"][11]["start"], "2026-12-01");
        assert_eq!(serde_json::to_value(FactKind::Session).unwrap(), "session");
    }
}

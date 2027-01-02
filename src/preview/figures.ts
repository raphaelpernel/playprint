import { TOP, type ShareFigures } from "../share/figures";
import { idOf, shareOfOthers, sharesOf, type Played } from "./history";

const MINUTE = 60_000;
const DAY = 86_400_000;
const iso = (utc: number) => new Date(utc).toISOString().slice(0, 10);

/** The days of a period, and when the tracking started. */
export interface Span {
  from: string;
  to: string;
  unit: "day" | "month";
  since?: string;
}

/** Invented figures of the shape `share.rs` sends. In the app that module does the
 *  work: this only has to be plausible. */
export function figuresOf(
  { from, to, unit, since = "2025-10-04" }: Span,
  history: Played[],
  hidden: string[] = [],
): ShareFigures {
  const played = history.filter(({ day }) => day >= from && day <= to);
  // `share.rs` has no game without time either.
  const inside = played.filter(({ game, minutes }) => minutes > 0 && !hidden.includes(game));
  const totals = new Map<string, { ms: number; sessions: number }>();
  const days = new Map<string, number>();
  for (const { day, game, minutes, sessions = 1 } of inside) {
    const total = totals.get(game) ?? { ms: 0, sessions: 0 };
    totals.set(game, { ms: total.ms + minutes * MINUTE, sessions: total.sessions + sessions });
    days.set(day, (days.get(day) ?? 0) + minutes * MINUTE);
  }
  const ranking = [...totals].sort((a, b) => b[1].ms - a[1].ms);
  const rank = new Map(ranking.map(([name], index) => [name, index]));
  const totalMs = ranking.reduce((sum, [, { ms }]) => sum + ms, 0);
  const rest = ranking.slice(TOP);
  const restMs = rest.reduce((sum, [, { ms }]) => sum + ms, 0);
  const shares = sharesOf(ranking.map(([, { ms }]) => ms));

  const starts: string[] = [];
  for (let day = Date.parse(from); day <= Date.parse(to); day += DAY) {
    if (unit === "day" || iso(day).endsWith("-01")) starts.push(iso(day));
  }
  const zones = starts.map((start) => ({ start, totalMs: 0, games: ranking.map(() => 0) }));
  const texture = unit === "month" ? Array.from({ length: 48 }, () => 0) : [];
  for (const { day, game, minutes } of inside) {
    const [year = 0, month = 1, date = 1] = day.split("-").map(Number);
    const zone = zones[unit === "month" ? month - 1 : starts.indexOf(day)];
    const at = rank.get(game) ?? 0;
    if (zone) {
      zone.totalMs += minutes * MINUTE;
      zone.games[at] = (zone.games[at] ?? 0) + minutes * MINUTE;
    }
    if (unit === "month") {
      const length = new Date(Date.UTC(year, month, 0)).getUTCDate();
      const part = (month - 1) * 4 + Math.floor(((date - 1) * 4) / length);
      texture[part] = (texture[part] ?? 0) + minutes * MINUTE;
    }
  }
  const [busiest] = [...days].sort((a, b) => b[1] - a[1]);
  const ofDay = inside.filter(({ day }) => day === busiest?.[0]);
  const main = ofDay.sort((a, b) => b.minutes - a.minutes)[0];
  return {
    from,
    to,
    trackingSince: since > from && since <= to ? since : null,
    totalMs,
    sessions: ranking.reduce((sum, [, { sessions }]) => sum + sessions, 0),
    daysPlayed: days.size,
    outsideTwoDaysMs: [...days.values()].sort((a, b) => b - a).slice(2).reduce((sum, ms) => sum + ms, 0),
    games: ranking.map(([name, { ms, sessions }], index) => ({
      id: idOf(name),
      name,
      durationMs: ms,
      sessions,
      percent: shares[index] ?? 0,
    })),
    others: rest.length
      ? { games: rest.length, durationMs: restMs, percent: shareOfOthers(shares) }
      : null,
    unit,
    zones,
    texture,
    fact:
      busiest && main && days.size >= 3
        ? { kind: "day", day: busiest[0], durationMs: busiest[1], game: idOf(main.game) }
        : null,
    empty: totalMs > 0 ? null : played.length > 0 ? "hidden" : history.length > 0 ? "nothing" : "never",
  };
}

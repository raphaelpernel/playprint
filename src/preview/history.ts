import type { Overview, Period, Stats } from "../api";

/** Invented play time. In the app, `stats.rs` does this work: here it only has
 *  to give the page plausible figures of the same shape. */
export interface Played {
  day: string;
  game: string;
  minutes: number;
  /** Zero for time that belongs to a session of the day before. */
  sessions?: number;
}

export const TODAY = "2026-12-13";

const MINUTE = 60_000;
const DAY = 86_400_000;
const time = (day: string) => Date.parse(`${day}T00:00:00Z`);
const iso = (utc: number) => new Date(utc).toISOString().slice(0, 10);

function daysOf(period: Period): [string, string] {
  const year = Number(TODAY.slice(0, 4));
  if (period.kind === "week") return [iso(time(TODAY) - 6 * DAY), TODAY];
  if (period.kind === "month") {
    const month = Number(TODAY.slice(5, 7));
    return [`${TODAY.slice(0, 7)}-01`, iso(Date.UTC(year, month, 0))];
  }
  return [`${period.year}-01-01`, `${period.year}-12-31`];
}

export function statsOf(history: Played[], period: Period, since: string): Stats {
  const [from, to] = daysOf(period);
  const inside = history.filter(({ day }) => day >= from && day <= to);
  const totals = new Map<string, { ms: number; sessions: number }>();
  for (const { game, minutes, sessions = 1 } of inside) {
    const total = totals.get(game) ?? { ms: 0, sessions: 0 };
    total.ms += minutes * MINUTE;
    total.sessions += sessions;
    totals.set(game, total);
  }
  const ranking = [...totals].sort((a, b) => b[1].ms - a[1].ms);
  const totalMs = ranking.reduce((sum, [, { ms }]) => sum + ms, 0);
  const percent = (ms: number) => Math.round((ms * 100) / Math.max(totalMs, 1));
  const top = ranking.slice(0, 3).map(([name, { ms, sessions }], id) => ({
    id,
    name,
    durationMs: ms,
    sessions,
    percent: percent(ms),
  }));
  const rest = ranking.slice(3);
  const restMs = rest.reduce((sum, [, { ms }]) => sum + ms, 0);

  const unit = period.kind === "year" ? "month" : "day";
  const starts: string[] = [];
  for (let day = time(from); day <= time(to); day += DAY) {
    if (unit === "day" || iso(day).endsWith("-01")) starts.push(iso(day));
  }
  const bars = starts.map((start) => {
    const key = unit === "day" ? start : start.slice(0, 7);
    const parts = Array.from({ length: top.length + (rest.length ? 1 : 0) }, () => 0);
    for (const { day, game, minutes } of inside) {
      if (!day.startsWith(key)) continue;
      const rank = top.findIndex(({ name }) => name === game);
      const part = rank < 0 ? top.length : rank;
      parts[part] = (parts[part] ?? 0) + minutes * MINUTE;
    }
    return { start, totalMs: parts.reduce((sum, part) => sum + part, 0), parts };
  });

  const start = since > from ? since : from;
  const end = to < TODAY ? to : TODAY;
  const days = Math.max(1, (time(end) - time(start)) / DAY + 1);
  const firstYear = Number(since.slice(0, 4));
  const lastYear = Number(TODAY.slice(0, 4));
  return {
    from,
    to,
    trackingSince: since > from && since <= to ? since : null,
    years: Array.from({ length: lastYear - firstYear + 1 }, (_, i) => firstYear + i),
    totalMs,
    sessions: ranking.reduce((sum, [, { sessions }]) => sum + sessions, 0),
    games: ranking.length,
    averageMs: Math.floor(totalMs / days),
    top,
    others: rest.length
      ? { games: rest.length, durationMs: restMs, percent: percent(restMs) }
      : null,
    unit,
    bars,
    everPlayed: history.length > 0,
  };
}

/** The games and the last sessions that go with a history. */
export function overviewOf(history: Played[], live?: { game: string; ms: number }): Overview {
  const names = [...new Set(history.map(({ game }) => game))];
  const sources = ["steam", "epic", "battlenet", null] as const;
  const games: Overview["games"] = names.map((name, index) => {
    const own = history.filter(({ game }) => game === name);
    const source = sources[index % sources.length] ?? null;
    return {
      id: index,
      name,
      path: `C:\\Jeux\\${name}\\jeu.exe`,
      ignored: false,
      totalMs: own.reduce((sum, { minutes }) => sum + minutes * MINUTE, 0),
      sessions: own.reduce((sum, { sessions = 1 }) => sum + sessions, 0),
      source,
      sourceId: source && String(index),
      state: "ready",
    };
  });
  const recent: Overview["recent"] = [...history]
    .sort((a, b) => (a.day < b.day ? 1 : -1))
    .slice(0, 9)
    .map(({ day, game, minutes }, index) => {
      const startUtcMs = time(day) + 18 * 60 * MINUTE;
      const durationMs = minutes * MINUTE;
      return {
        id: index,
        game,
        startUtcMs,
        endUtcMs: startUtcMs + durationMs,
        durationMs,
        open: false,
        counted: true,
      };
    });
  if (live) {
    const endUtcMs = time(TODAY) + 21 * 60 * MINUTE;
    recent.unshift({
      id: 99,
      game: live.game,
      startUtcMs: endUtcMs - live.ms,
      endUtcMs,
      durationMs: live.ms,
      open: true,
      counted: true,
    });
  }
  return {
    status: { kind: "waiting", suspended: null },
    paused: false,
    deniedUtcMs: null,
    totalMs: games.reduce((sum, game) => sum + game.totalMs, 0),
    games,
    sources: [
      { source: "steam", state: "ready", found: 4, unread: 0, network: 0 },
      { source: "epic", state: "ready", found: 1, unread: 0, network: 0 },
      { source: "battlenet", state: "missing", found: 0, unread: 0, network: 0 },
    ],
    detecting: false,
    recent,
  };
}

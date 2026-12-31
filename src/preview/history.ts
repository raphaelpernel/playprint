import type { History, Overview, Period, Session, Span, Stats } from "../api";

/** Invented play time. In the app, `stats.rs` does this work: here it only has
 *  to give the page plausible figures of the same shape. */
export interface Played {
  day: string;
  game: string;
  minutes: number;
  /** Zero for time that belongs to a session of the day before. */
  sessions?: number;
  /** When it started, in hours, else at an hour drawn from its place. */
  hour?: number;
  /** Minutes away from the game, after each equal part of the session. */
  breaks?: number[];
}

const ids = new Map<string, number>();
/** The same number for a title everywhere, also after a deletion. */
export function idOf(name: string): number {
  const id = ids.get(name) ?? 100 + ids.size;
  ids.set(name, id);
  return id;
}

export const TODAY = "2026-12-13";

const MINUTE = 60_000;
const COUNTED = 30_000;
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

/** Like `shares` in `stats.rs`: rounded down, then the points left go to those that
 *  lost the most, never to one of two equals, nor to a "< 1 %", which keeps one. */
export function sharesOf(times: number[]): number[] {
  const total = times.reduce((sum, ms) => sum + ms, 0);
  const exact = times.map((ms) => (ms * 100) / Math.max(total, 1));
  const shares = exact.map(Math.floor);
  const tiny = times.some((ms, index) => ms > 0 && shares[index] === 0) ? 1 : 0;
  let spare = total ? 100 - tiny - shares.reduce((sum, share) => sum + share, 0) : 0;
  const lost = (ms: number) => ((ms * 100) / total) % 1;
  const lacking = [...new Set(times.filter((_, index) => shares[index]))].sort(
    (a, b) => lost(b) - lost(a) || b - a,
  );
  for (const ms of lacking) {
    const equals = times.flatMap((other, index) => (other === ms ? [index] : []));
    if (equals.length > spare) break;
    spare -= equals.length;
    for (const index of equals) shares[index] = (shares[index] ?? 0) + 1;
  }
  return shares;
}

export function shareOfOthers(restMs: number, totalMs: number, shares: number[]): number {
  const sum = (some: number[]) => some.reduce((all, share) => all + share, 0);
  const real = Math.floor((restMs * 100) / Math.max(totalMs, 1));
  return Math.max(sum(shares.slice(3)), Math.min(real, 100 - sum(shares.slice(0, 3))));
}

export function statsOf(history: Played[], period: Period, since: string): Stats {
  const [from, to] = daysOf(period);
  const inside = history.filter(
    ({ day, minutes }) => day >= from && day <= to && minutes * MINUTE >= COUNTED,
  );
  const totals = new Map<string, { ms: number; sessions: number }>();
  for (const { game, minutes, sessions = 1 } of inside) {
    const total = totals.get(game) ?? { ms: 0, sessions: 0 };
    total.ms += minutes * MINUTE;
    total.sessions += sessions;
    totals.set(game, total);
  }
  const ranking = [...totals].sort((a, b) => b[1].ms - a[1].ms);
  const totalMs = ranking.reduce((sum, [, { ms }]) => sum + ms, 0);
  const percents = sharesOf(ranking.map(([, { ms }]) => ms));
  const top = ranking.slice(0, 3).map(([name, { ms, sessions }], rank) => ({
    id: idOf(name),
    name,
    durationMs: ms,
    sessions,
    percent: percents[rank] ?? 0,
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
      ? { games: rest.length, durationMs: restMs, percent: shareOfOthers(restMs, totalMs, percents) }
      : null,
    unit,
    bars,
    everPlayed: history.length > 0,
  };
}

/** The hours of a session, on the clock of this PC, as in the app. */
export function sessionOf(played: Played, id: number): Session {
  const { day, minutes, hour = 9 + ((id * 7) % 13) + (id % 4) * 0.25, breaks = [] } = played;
  const [year = 0, month = 0, date = 0] = day.split("-").map(Number);
  let at = new Date(year, month - 1, date).getTime() + hour * 60 * MINUTE;
  const startUtcMs = at;
  const part = (minutes * MINUTE) / (breaks.length + 1);
  const segments = [...breaks, 0].map((away) => {
    const startUtcMs = at;
    const endUtcMs = at + part;
    at = endUtcMs + away * MINUTE;
    return { startUtcMs, endUtcMs, durationMs: part };
  });
  return {
    id,
    startUtcMs,
    endUtcMs: at,
    durationMs: minutes * MINUTE,
    counted: minutes * MINUTE >= COUNTED,
    segments,
  };
}

/** Like `history.rs`: the last one first, and a page that always exists. */
export function historyOf(
  history: (Played | undefined)[],
  game: number,
  span: Span,
  offset: number,
  limit: number,
): History {
  const own = history.flatMap((played, id) =>
    played && idOf(played.game) === game && played.sessions !== 0
      ? [{ day: played.day, session: sessionOf(played, id) }]
      : [],
  );
  const [from, to] = span.kind === "all" ? ["", "9"] : daysOf(span);
  const inside = own
    .filter(({ day }) => day >= from && day <= to)
    .map(({ session }) => session)
    .sort((a, b) => b.startUtcMs - a.startUtcMs);
  const last = Math.max(0, Math.floor((inside.length - 1) / limit) * limit);
  const start = Math.min(offset, last);
  return {
    total: inside.length,
    uncounted: inside.filter(({ counted }) => !counted).length,
    offset: start,
    years: [...new Set(own.map(({ day }) => Number(day.slice(0, 4))))].sort((a, b) => b - a),
    rows: inside.slice(start, start + limit),
  };
}

/** The session in progress is in the history for the totals, but not finished. */
export const isLive = ({ day, game }: Played, playing: string) =>
  day === TODAY && game === playing;

/** The games and the last sessions that go with a history. */
export function overviewOf(
  history: Played[],
  live?: { game: string; ms: number },
  stores: Record<string, Overview["games"][number]["source"]> = {},
): Overview {
  const own = new Map<string, Played[]>();
  for (const one of history) {
    const before = own.get(one.game);
    if (before) before.push(one);
    else own.set(one.game, [one]);
  }
  const today = new Date(`${TODAY}T00:00:00`).getTime();
  const sources = ["steam", "epic", "battlenet", null] as const;
  const games: Overview["games"] = [...own].map(([name, played], index) => {
    const known = stores[name];
    const source = known === undefined ? (sources[index % sources.length] ?? null) : known;
    const kept = played.filter(({ minutes }) => minutes * MINUTE >= COUNTED);
    const last = kept.reduce((day, one) => (one.day > day ? one.day : day), "");
    return {
      id: idOf(name),
      name,
      path: `C:\\Jeux\\${name}\\jeu.exe`,
      ignored: false,
      totalMs: kept.reduce((sum, { minutes }) => sum + minutes * MINUTE, 0),
      sessions: kept.reduce((sum, { sessions = 1 }) => sum + sessions, 0),
      lastPlayedUtcMs: last ? new Date(`${last}T20:00:00`).getTime() : null,
      source,
      sourceId: source && String(index),
      state: "ready",
    };
  });
  const recent: Overview["recent"] = history
    .map((played, id) => ({ played, ...sessionOf(played, id) }))
    .filter(({ played }) => !live || !isLive(played, live.game))
    .sort((a, b) => b.startUtcMs - a.startUtcMs)
    .slice(0, 9)
    .map(({ played, id, startUtcMs, endUtcMs, durationMs, counted }) => ({
      id,
      gameId: idOf(played.game),
      game: played.game,
      startUtcMs,
      endUtcMs,
      durationMs,
      open: false,
      counted,
    }));
  if (live) {
    const startUtcMs = today + 21 * 60 * MINUTE;
    recent.unshift({
      id: -1,
      gameId: idOf(live.game),
      game: live.game,
      startUtcMs,
      endUtcMs: startUtcMs + live.ms,
      durationMs: live.ms,
      open: true,
      counted: true,
    });
  }
  return {
    today: TODAY,
    status: { kind: "waiting", suspended: null },
    active: true,
    firstLaunch: null,
    nickname: null,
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

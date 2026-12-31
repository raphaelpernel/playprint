/** What `share.rs` says about a period. Dates are local days, as "2026-12-31". */
export interface ShareFigures {
  from: string;
  to: string;
  /** Set when the tracking started after `from`. */
  trackingSince: string | null;
  totalMs: number;
  sessions: number;
  daysPlayed: number;
  /** All that was not played on the two longest days. */
  outsideTwoDaysMs: number;
  /** All of them, the most played first. */
  games: RankedGame[];
  /** The games after the first three. */
  others: { games: number; durationMs: number; percent: number } | null;
  unit: "day" | "month";
  /** 12 months, 7 days, or the days of a month. */
  zones: Zone[];
  /** The hours of a year by quarter of month, else nothing. */
  texture: number[];
  fact: Fact | null;
  empty: "never" | "nothing" | "hidden" | null;
}

export interface RankedGame {
  id: number;
  name: string;
  durationMs: number;
  sessions: number;
  percent: number;
}

export interface Zone {
  start: string;
  totalMs: number;
  /** In the order of the ranking. */
  games: number[];
}

export interface Fact {
  kind: "day" | "session";
  /** The busiest day, or the day the longest session began. */
  day: string;
  durationMs: number;
  /** The game of the session, or the most played one of the day. */
  game: number;
}

/** The games with a place, a colour and a cover of their own. */
export const TOP = 3;

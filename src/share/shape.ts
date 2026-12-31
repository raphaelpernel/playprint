import type { ShareFigures } from "./figures";
import { linesOf, type Line } from "./lines";

/** The empreinte in numbers: the symbol of Playprint in contour lines, which the
 *  hours of each zone push away from its centre. Everything is in the units of
 *  the symbol, and an angle is a `clock`: 0 at the top, 1 after a full turn,
 *  clockwise. No randomness, no date: the same figures give the same drawing.
 *
 *  At the middle of a zone, the drawing says the hours of that zone and nothing
 *  else: more hours are never drawn smaller, and an empty zone has no colour and
 *  no swell. Everything soft happens between two middles, and stays between them. */

export const LINES = 19;
/** The first lines always show: without play, it still reads as the symbol. */
export const CORE = 1;

// The rounded triangle around the symbol: its corners, then their radius. Each
// line is the same triangle grown from its centre by a factor that only depends
// on the angle. `DOUBLE` is the distance that doubles it.
const CORNER = 17.7;
const ROUND = 9;
const DOUBLE = 24;
const TAU = Math.PI * 2;

const START = 4.5;
const GAP = 1.55;
/** The gap keeps this part of itself where nothing was played. */
const TIGHT = 0.62;
const SWELL = 27;
const TEXTURE = 8;
/** From a zone to the next, the last line climbs at most this many times the width
 *  of a zone: 31 days would be the points of a star. When it would climb more, the
 *  whole drawing gets flatter, by one factor: a longer day stays the larger one. */
const STEEP = 1;
/** Where the last line goes on average, to say how wide a zone is. */
const AROUND = 2 * Math.PI * 60;
/** How far the last line goes between nothing and a full zone. */
const RISE = SWELL + (LINES - 1) * GAP * (1 - TIGHT);
/** Part of what the zones lose that every line gets back, played or not. */
const BACK = 0.3;

/** Under these hours a zone is not drawn as a full one: an hour in a year must
 *  not look like a full month. */
const FULL = { month: 12 * 3_600_000, day: 4 * 3_600_000 };
/** What a zone shows once it was played for `FEW`, however full the others are. */
const LEAST = 0.3;
/** A session that starts must not make the drawing jump: a zone, and all that it
 *  changes around it, comes little by little during this time. When the whole
 *  period is that short, this part of the most played zone is enough. */
const FEW = 5 * 60_000;
const OF_MOST = 0.3;

export const clamp = (value: number) => Math.min(1, Math.max(0, value));

export interface Print {
  zones: number;
  /** How present each zone is: 0 where nothing was played, 1 after some minutes. */
  there: number[];
  /** How far each zone reaches, 0 to 1. */
  level: number[];
  /** Level where nothing was played. */
  rest: number;
  /** By zone, then by line from the inside. None where nothing was played. */
  lines: Line[][];
  /** 1 when almost nothing was played: that little stands out, on a base in dashes.
   *  Goes down to 0 while a third day, and a second zone, come. */
  strong: number;
  /** How high the zones rise: see `STEEP`. */
  height: number;
  /** The hours of a year by quarter of month, the most played one being 1. */
  texture: number[];
  /** Every line goes through these angles, so what is apart at each of them never
   *  meets between two of them. */
  points: readonly Point[];
  /** Where each of them stands between the zones. */
  spots: Spot[];
}

/** What the drawing says of a period: also of one without any play. */
export type Hours = Pick<
  ShareFigures,
  "zones" | "unit" | "texture" | "totalMs" | "outsideTwoDaysMs"
>;

export function prepare({ zones, unit, texture, totalMs, outsideTwoDaysMs }: Hours): Print {
  const most = Math.max(...zones.map((zone) => zone.totalMs), 0);
  /** From nothing, 0, to long enough to matter, 1. */
  const begun = (ms: number) => eased(clamp(ms / Math.max(1, Math.min(FEW, most * OF_MOST))));
  const there = zones.map((zone) => begun(zone.totalMs));
  const strong = 1 - Math.min(begun(outsideTwoDaysMs), begun(totalMs - most));
  const rest = LEAST * strong;
  const full = Math.max(FULL[unit], most);
  const level = zones.map((zone, index) => {
    const start = there[index] ?? 0;
    const usual = LEAST * start + (1 - LEAST) * (zone.totalMs / full) ** 1.4;
    const raised = LEAST + 0.4 * start + 0.3 * (zone.totalMs / Math.max(most, 1));
    return usual + (raised - usual) * strong;
  });
  const climbs = level.map((here, zone) => Math.abs(here - (level[(zone + 1) % level.length] ?? here)));
  const highest = (STEEP * AROUND) / zones.length / RISE;
  const busiest = Math.max(...texture, 1);
  const print: Omit<Print, "points" | "spots"> = {
    zones: zones.length,
    there,
    level,
    rest,
    lines: zones.map(({ games }) => linesOf(games, LINES)),
    strong,
    height: Math.min(1, highest / Math.max(...climbs, 1e-9)),
    texture: texture.map((ms) => (ms / busiest) * (1 - strong)),
  };
  const points = zones.length > 12 ? FINE : WIDE;
  return { ...print, points, spots: points.map(({ clock }) => spotAt(print, clock)) };
}

/** An angle between the middles of two zones, with all that never changes there. */
export interface Spot {
  zone: number;
  next: number;
  /** 0 at the middle of `zone`, 1 at that of `next`. */
  part: number;
  /** The same, leaving one and reaching the other gently. */
  eased: number;
  /** What the slopes at both middles weigh. */
  leaving: number;
  reaching: number;
  /** How much less was played in this quarter of month than around it: 0 or
   *  under. It only digs, so a month is never drawn above its hours. */
  texture: number;
}

export const eased = (part: number) => part * part * (3 - 2 * part);

export function spotAt({ zones, texture }: Pick<Print, "zones" | "texture">, clock: number): Spot {
  const at = clock * zones - 0.5;
  const before = Math.floor(at);
  const part = at - before;
  const less = texture.length ? flowing(texture, clock, 0.55) - flowing(texture, clock, 2.4) : 0;
  return {
    zone: (before + zones) % zones,
    next: (before + 1) % zones,
    part,
    eased: eased(part),
    leaving: part * (1 - part) ** 2,
    reaching: part * part * (part - 1),
    texture: Math.min(0, less) * Math.sin(part * Math.PI) ** 2,
  };
}

/** The value at an angle, each part flowing into the next ones. */
function flowing(values: readonly number[], clock: number, spread: number): number {
  const count = values.length;
  const at = clock * count - 0.5;
  const reach = Math.ceil(spread * 3) + 1;
  let sum = 0;
  let weights = 0;
  for (let near = Math.floor(at) - reach; near <= Math.floor(at) + reach + 1; near++) {
    const weight = Math.exp(-((at - near) ** 2) / (2 * spread * spread));
    sum += weight * (values[((near % count) + count) % count] ?? 0);
    weights += weight;
  }
  return sum / weights;
}

export interface Point {
  x: number;
  y: number;
  clock: number;
}

/** The first triangle, in points spread evenly. */
export function outline(count: number): Point[] {
  const corner = (index: number) => [
    CORNER * Math.cos((index * TAU) / 3),
    CORNER * Math.sin((index * TAU) / 3),
  ] as const;
  const pieces = [0, 1, 2].flatMap((index) => {
    const [ax, ay] = corner(index);
    const [bx, by] = corner(index + 1);
    const normal = ((index + 0.5) * TAU) / 3;
    return [
      {
        length: (TAU / 3) * ROUND,
        at: (part: number) => [ax, ay, normal + ((part - 1) * TAU) / 3] as const,
      },
      {
        length: Math.hypot(bx - ax, by - ay),
        at: (part: number) => [ax + (bx - ax) * part, ay + (by - ay) * part, normal] as const,
      },
    ];
  });
  const whole = pieces.reduce((sum, { length }) => sum + length, 0);
  return Array.from({ length: count }, (_, index) => {
    let along = (index / count) * whole;
    let piece = pieces[0];
    for (const next of pieces) {
      piece = next;
      if (along <= next.length) break;
      along -= next.length;
    }
    const [cx, cy, angle] = piece?.at(along / piece.length) ?? [0, 0, 0];
    const [x, y] = [cx + ROUND * Math.cos(angle), cy + ROUND * Math.sin(angle)];
    return { x, y, clock: clockOf(x, y) };
  });
}

const clockOf = (x: number, y: number) => ((Math.atan2(y, x) + TAU / 4 + TAU) % TAU) / TAU;

/** The days of a month are narrow: they need more points than a week or a year. */
export const MOST = 480;
const FINE = outline(MOST);
const WIDE = outline(300);
/** The length of that triangle. */
const LONG = TAU * ROUND + 3 * Math.sqrt(3) * CORNER;

export interface Flow {
  /** How far the lines go, 0 to 1. */
  swell: number;
  /** 1 where something was played, 0 where nothing was. */
  presence: number;
  texture: number;
}

/** How much of each zone is drawn: they come one after the other. */
export const shownOf = ({ zones }: Print, progress: number) =>
  Array.from({ length: zones }, (_, zone) => clamp(progress * zones - zone));

/** The drawing at one moment: what the points then only have to mix. */
export interface Moment {
  swell: number[];
  /** How fast the swell changes at the middle of each zone. Flat at a top and at
   *  a bottom, and never enough to go past the next middle. */
  slope: number[];
  presence: number[];
}

export function momentOf({ zones, level, rest, there }: Print, shown: readonly number[]): Moment {
  const swell = level.map((value, zone) => rest + (value - rest) * (shown[zone] ?? 0));
  const slope = swell.map((here, zone) => {
    const before = here - (swell[(zone + zones - 1) % zones] ?? 0);
    const after = (swell[(zone + 1) % zones] ?? 0) - here;
    return before * after > 0 ? (2 * before * after) / (before + after) : 0;
  });
  return { swell, slope, presence: there.map((part, zone) => part * (shown[zone] ?? 0)) };
}

export function flowOf({ swell, slope, presence }: Moment, spot: Spot): Flow {
  const { zone, next, eased, leaving, reaching, texture } = spot;
  const [from = 0, to = 0] = [swell[zone], swell[next]];
  const there = (presence[zone] ?? 0) * (1 - eased) + (presence[next] ?? 0) * eased;
  return {
    swell:
      from + (to - from) * eased + (slope[zone] ?? 0) * leaving + (slope[next] ?? 0) * reaching,
    presence: there,
    texture: texture * there,
  };
}

export const flowAt = (print: Print, clock: number, shown: readonly number[]) =>
  flowOf(momentOf(print, shown), spotAt(print, clock));

/** What only depends on the line, worked out once: this runs for every point. */
const REACH = Array.from({ length: LINES }, (_, line) => {
  const out = line / (LINES - 1);
  return {
    swell: SWELL * out ** 1.15 + line * GAP * (1 - TIGHT),     texture: TEXTURE * out ** 1.6,
  };
});

/** The factor that grows the triangle into line `line`. It grows with `line`
 *  whatever the flow is. */
export function growth(line: number, height: number, { swell, texture }: Flow): number {
  const reach = REACH[line] ?? { swell: 0, texture: 0 };
  const away =
    START +
    line * GAP * TIGHT +
    (swell * height + BACK * (1 - height)) * reach.swell +
    texture * reach.texture;
  return 1 + away / DOUBLE;
}

/** How long a line is on the strengthened base, in units: always the same, so that
 *  its dashes stay where they are whatever is played. */
export const baseLength = (line: number) =>
  LONG * growth(line, 1, { swell: LEAST, presence: 0, texture: 0 });

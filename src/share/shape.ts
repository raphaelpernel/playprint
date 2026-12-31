import type { ShareFigures } from "./figures";
import { linesOf, type Line } from "./lines";

/** The empreinte in numbers: the symbol of Playprint in contour lines, which the
 *  hours of each zone push away from its centre. Everything is in the units of
 *  the symbol, and an angle is a `clock`: 0 at the top, 1 after a full turn,
 *  clockwise. No randomness, no date: the same figures give the same drawing. */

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
const WAVE = 1.1;
const WAVES = 7;
const TWIST = 0.2;

/** Under these hours a zone is not drawn as a full one: an hour in a year must
 *  not look like a full month. */
const FULL = { month: 12 * 3_600_000, day: 4 * 3_600_000 };
/** What a few seconds already show. */
const LEAST = 0.3;

const HALF_ZONE = 0.5;
export const clamp = (value: number) => Math.min(1, Math.max(0, value));

export interface Print {
  zones: number;
  played: boolean[];
  /** How far each zone reaches, 0 to 1. */
  level: number[];
  /** Level where nothing was played. */
  rest: number;
  /** By zone, then by line from the inside. An empty zone repeats the nearest
   *  played one, where its colour fades out. */
  lines: Line[][];
  /** Almost nothing was played: that little stands out, on a base in dashes. */
  strong: boolean;
  /** How far a zone flows into its neighbours, in zones. */
  flow: number;
  texture: number[];
}

export function prepare({ zones, unit, texture, daysPlayed }: ShareFigures): Print {
  const played = zones.map(({ totalMs }) => totalMs > 0);
  const most = Math.max(...zones.map(({ totalMs }) => totalMs), 0);
  const strong = daysPlayed <= 2 || played.filter(Boolean).length === 1;
  const rest = strong ? LEAST : 0;
  const full = Math.max(FULL[unit], most);
  const level = zones.map(({ totalMs }) => {
    if (totalMs === 0) return rest;
    if (strong) return 0.7 + 0.3 * (totalMs / most);
    return LEAST + (1 - LEAST) * (totalMs / full) ** 1.4;
  });
  const own = zones.map(({ games }) => linesOf(games, LINES));
  const lines = own.map((_, zone) => {
    for (let away = 0; away <= zones.length / 2; away++) {
      for (const at of [zone - away, zone + away]) {
        const near = (at + zones.length) % zones.length;
        if (played[near]) return own[near] ?? [];
      }
    }
    return [];
  });
  const flow = strong
    ? Math.max(0.55, zones.length * 0.045)
    : zones.length > 20
      ? 0.75
      : 0.4;
  const busiest = Math.max(...texture, 1);
  return {
    zones: zones.length,
    played,
    level,
    rest,
    lines,
    strong,
    flow,
    texture: strong ? [] : texture.map((ms) => ms / busiest),
  };
}

/** The value at an angle, each zone flowing into the next ones. */
export function flowing(values: readonly number[], clock: number, spread: number): number {
  const count = values.length;
  const at = clock * count - HALF_ZONE;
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

/** The same for the little of a strengthened drawing: a zone keeps its full value
 *  at its middle, however empty the ones around it are. */
export function standing(values: readonly number[], clock: number, spread: number): number {
  const count = values.length;
  const at = clock * count - HALF_ZONE;
  return (
    1 -
    values.reduce((left, value, zone) => {
      const straight = Math.abs(at - zone);
      const away = Math.min(straight, count - straight);
      return left * (1 - value * Math.exp(-(away ** 2) / (2 * spread * spread)));
    }, 1)
  );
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

export function flowAt(print: Print, clock: number, shown: readonly number[]): Flow {
  const { level, rest, played, flow, strong, texture } = print;
  const there = played.map((yes, zone) => (yes ? (shown[zone] ?? 0) : 0));
  if (strong) {
    const raised = level.map((value, zone) => ((value - rest) / (1 - rest)) * (shown[zone] ?? 0));
    return {
      swell: rest + (1 - rest) * standing(raised, clock, flow),
      presence: clamp(standing(there, clock, flow * 0.8) * 1.25),
      texture: 0,
    };
  }
  const levels = level.map((value, zone) => value * (shown[zone] ?? 0));
  const presence = clamp(flowing(there, clock, flow * 0.8) * 1.15);
  return {
    swell: flowing(levels, clock, flow),
    presence,
    texture:
      texture.length > 0
        ? (flowing(texture, clock, 0.55) - flowing(texture, clock, 2.4)) * presence
        : 0,
  };
}

/** What only depends on the line, worked out once: this runs for every point. */
const REACH = Array.from({ length: LINES }, (_, line) => {
  const out = line / (LINES - 1);
  return { out, swell: SWELL * out ** 1.15, texture: TEXTURE * out ** 1.6 };
});

/** The factor that grows the triangle into line `line`. It grows with `line` at
 *  every angle, so two lines never meet: the test goes through every case. */
export function growth(line: number, clock: number, { swell, texture }: Flow): number {
  const reach = REACH[line] ?? { out: 0, swell: 0, texture: 0 };
  const away =
    START +
    line * GAP * (TIGHT + (1 - TIGHT) * swell) +
    swell * reach.swell +
    texture * reach.texture +
    swell * WAVE * reach.out * Math.sin(clock * TAU * WAVES + line * TWIST);
  return 1 + away / DOUBLE;
}

import { SYMBOL } from "../shell/symbol";
import { mix, toCss, toLab, type CardColours, type Lab } from "./colours";
import { TOP } from "./figures";
import {
  clamp,
  CORE,
  flowAt,
  growth,
  LINES,
  outline,
  shownOf,
  type Flow,
  type Print,
} from "./shape";

export interface Placed {
  /** The centre of the triangle, in pixels. */
  x: number;
  y: number;
  /** Pixels for one unit of the symbol. */
  scale: number;
  colours: Pick<CardColours, "symbol" | "games" | "quiet">;
  /** How much of the period is drawn, 0 to 1, zone after zone. */
  progress?: number;
  /** One game stands out: its place in the ranking, and how much, 0 to 1. */
  focus?: { game: number; strength: number };
}

const POINTS = outline(480);
/** A line where nothing was played, then what the hours add, in units. */
const WIDTH = 0.52;
const WIDER = 0.42;
/** Part of a zone over which its colours turn into the next ones: a day of a week
 *  is wide enough to keep more of its own. */
const turnOf = (zones: number) => (zones <= 7 ? 0.5 : 0.75);
const DASH = 2.5;
const SPACE = 1.7;

const eased = (part: number) => part * part * (3 - 2 * part);

/** How present a line is without play: the first ones, then one in two. */
function atRest(line: number, strong: boolean): number {
  if (line <= CORE) return strong ? 1 : 0.9;
  if (line % 2 === 1) return 0;
  return strong ? 0.85 : 0.6;
}

/** Draws the empreinte. Each line is one closed shape, filled with a single
 *  gradient that turns around the centre: its colour only depends on the angle,
 *  so it changes without a step, a gap or a tooth. */
export function drawEmpreinte(ctx: CanvasRenderingContext2D, print: Print, placed: Placed) {
  const { x, y, scale, focus, progress = 1 } = placed;
  const shown = shownOf(print, progress);
  const flows = POINTS.map(({ clock }) => flowAt(print, clock, shown));
  const strength = clamp(focus?.strength ?? 0);

  // Where the colours are said, evenly around: the gradient fills in between.
  const turning = turnOf(print.zones);
  const steps = print.zones * Math.max(5, Math.ceil(84 / print.zones));
  const stops = Array.from({ length: steps + 1 }, (_, step) => {
    const clock = step / steps;
    const at = clock * print.zones - 0.5;
    const zone = Math.floor(at);
    return {
      clock,
      zone: (zone + print.zones) % print.zones,
      next: (zone + 1) % print.zones,
      turn: eased(clamp((at - zone - (1 - turning) / 2) / turning)),
      presence: flowAt(print, clock, shown).presence,
    };
  });
  const quiet = toLab(placed.colours.quiet);
  const games = placed.colours.games.map(toLab);
  const bright = toLab(placed.colours.symbol);
  const toneOf = (zone: number, line: number): Lab =>
    games[print.lines[zone]?.[line]?.colour ?? TOP] ?? quiet;
  const isLit = (zone: number, line: number) =>
    focus && print.played[zone] && print.lines[zone]?.[line]?.games.includes(focus.game) ? 1 : 0;

  ctx.save();
  for (let line = 0; line < LINES; line++) {
    const rest = atRest(line, print.strong);
    const fill = ctx.createConicGradient(-Math.PI / 2, x, y);
    for (const { clock, zone, next, turn, presence } of stops) {
      let tone = mix(toneOf(zone, line), toneOf(next, line), turn);
      tone = mix(quiet, tone, clamp(presence * 1.3));
      let alpha = rest + (1 - rest) * presence;
      if (focus && strength > 0) {
        const lit = strength * presence * (isLit(zone, line) * (1 - turn) + isLit(next, line) * turn);
        // The others share one colour: the chosen one takes that of the symbol.
        if (focus.game >= TOP) tone = mix(tone, bright, lit);
        alpha *= 1 - 0.8 * strength;
        alpha += (1 - alpha) * lit;
      }
      fill.addColorStop(clock, toCss(tone, alpha));
    }
    ctx.fillStyle = fill;
    traceLine(ctx, print, flows, line, placed);
    ctx.fill("evenodd");
  }

  ctx.translate(x - 27.9 * 0.86 * scale, y - 32 * 0.86 * scale);
  ctx.scale(0.86 * scale, 0.86 * scale);
  ctx.lineCap = "round";
  ctx.lineJoin = "round";
  ctx.lineWidth = 4.6;
  ctx.strokeStyle = placed.colours.symbol;
  ctx.stroke(new Path2D(SYMBOL));
  ctx.restore();
}

/** The path of one line: its two sides, a little further apart where the hours
 *  are. What is left to fill in a strengthened drawing is in dashes. */
function traceLine(
  ctx: CanvasRenderingContext2D,
  print: Print,
  flows: readonly Flow[],
  line: number,
  { x, y, scale }: Placed,
) {
  const count = POINTS.length;
  const centre = POINTS.map((point, index) => {
    const factor = growth(line, point.clock, flows[index] ?? NONE) * scale;
    return [x + point.x * factor, y + point.y * factor] as const;
  });
  const at = (index: number) => centre[((index % count) + count) % count] ?? [x, y];
  const sides = centre.map(([px, py], index) => {
    const [ax, ay] = at(index - 1);
    const [bx, by] = at(index + 1);
    const long = Math.hypot(bx - ax, by - ay) || 1;
    const half = ((WIDTH + WIDER * (flows[index]?.swell ?? 0)) * scale) / 2;
    const [ox, oy] = [((by - ay) / long) * half, ((ax - bx) / long) * half];
    return [px + ox, py + oy, px - ox, py - oy] as const;
  });
  const side = (place: number) => {
    const part = place - Math.floor(place);
    const one = sides[Math.floor(place) % count] ?? [x, y, x, y];
    if (part === 0) return one;
    const other = sides[(Math.floor(place) + 1) % count] ?? one;
    return one.map((value, index) => value + ((other[index] ?? value) - value) * part);
  };
  /** Both ends may lie between two points. */
  const stretch = (from: number, to: number) => {
    const places = [from];
    for (let index = Math.floor(from) + 1; index < to; index++) places.push(index);
    places.push(to);
    const across = places.map(side);
    across.forEach(([ox = x, oy = y], index) => {
      if (index === 0) ctx.moveTo(ox, oy);
      else ctx.lineTo(ox, oy);
    });
    for (const [, , ix = x, iy = y] of across.reverse()) ctx.lineTo(ix, iy);
    ctx.closePath();
  };

  ctx.beginPath();
  const isDashed = (index: number) =>
    print.strong && line > CORE && (flows[index % count]?.presence ?? 0) < 0.2;
  const start = POINTS.findIndex((_, index) => isDashed(index) !== isDashed(index + 1));
  if (start < 0 && !isDashed(0)) {
    for (const inner of [false, true]) {
      sides.forEach(([ox, oy, ix, iy], index) => {
        const [px, py] = inner ? [ix, iy] : [ox, oy];
        if (index === 0) ctx.moveTo(px, py);
        else ctx.lineTo(px, py);
      });
      ctx.closePath();
    }
    return;
  }
  // From one end of a run of dashes to the other, in whole dashes.
  const first = Math.max(start, 0) + 1;
  for (let from = first; from < first + count; ) {
    const dashed = isDashed(from);
    let to = from;
    const along = [0];
    while (to < first + count && isDashed(to) === dashed) {
      const [ax, ay] = at(to);
      const [bx, by] = at(to + 1);
      along.push((along.at(-1) ?? 0) + Math.hypot(bx - ax, by - ay));
      to++;
    }
    if (!dashed) stretch(from, to);
    else {
      const long = along.at(-1) ?? 0;
      const dashes = Math.max(1, Math.round(long / ((DASH + SPACE) * scale)));
      const pitch = long / dashes;
      const drawn = (pitch * DASH) / (DASH + SPACE);
      const placeOf = (length: number) => {
        const after = along.findIndex((one) => one > length);
        if (after < 1) return after < 0 ? to : from;
        const [before, next] = [along[after - 1] ?? 0, along[after] ?? 0];
        return from + after - 1 + (length - before) / (next - before);
      };
      for (let dash = 0; dash < dashes; dash++) {
        const begin = dash * pitch + (pitch - drawn) / 2;
        stretch(placeOf(begin), placeOf(begin + drawn));
      }
    }
    from = to;
  }
}

const NONE: Flow = { swell: 0, presence: 0, texture: 0 };

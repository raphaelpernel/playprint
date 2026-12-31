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
    // Most of a line keeps one colour: it is only worked out when it changes.
    let known: { tone: Lab; alpha: number; css: string } = { tone: quiet, alpha: 0, css: toCss(quiet, 0) };
    for (const { clock, zone, next, turn, presence } of stops) {
      const [one, other] = [toneOf(zone, line), toneOf(next, line)];
      let tone = one === other || turn === 0 ? one : turn === 1 ? other : mix(one, other, turn);
      if (presence * 1.3 < 1) tone = mix(quiet, tone, presence * 1.3);
      let alpha = rest + (1 - rest) * presence;
      if (focus && strength > 0) {
        const lit = strength * presence * (isLit(zone, line) * (1 - turn) + isLit(next, line) * turn);
        // The others share one colour: the chosen one takes that of the symbol.
        if (focus.game >= TOP) tone = mix(tone, bright, lit);
        alpha *= 1 - 0.8 * strength;
        alpha += (1 - alpha) * lit;
      }
      if (known.tone !== tone || known.alpha !== alpha) {
        known = { tone, alpha, css: toCss(tone, alpha) };
      }
      fill.addColorStop(clock, known.css);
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
  const [cx, cy, half] = [0, 1, 2].map(() => new Float64Array(count)) as Three;
  POINTS.forEach((point, index) => {
    const flow = flows[index] ?? NONE;
    const factor = growth(line, point.clock, flow) * scale;
    cx[index] = x + point.x * factor;
    cy[index] = y + point.y * factor;
    half[index] = ((WIDTH + WIDER * flow.swell) * scale) / 2;
  });
  /** Outer x and y, then inner x and y, one point after the other. */
  const sides = new Float64Array(count * 4);
  for (let index = 0; index < count; index++) {
    const [before, after] = [(index + count - 1) % count, (index + 1) % count];
    const dx = (cx[after] ?? 0) - (cx[before] ?? 0);
    const dy = (cy[after] ?? 0) - (cy[before] ?? 0);
    const part = (half[index] ?? 0) / (Math.hypot(dx, dy) || 1);
    const [px, py] = [cx[index] ?? 0, cy[index] ?? 0];
    sides[index * 4] = px + dy * part;
    sides[index * 4 + 1] = py - dx * part;
    sides[index * 4 + 2] = px - dy * part;
    sides[index * 4 + 3] = py + dx * part;
  }
  /** One number of a side, between two points if need be. */
  const side = (place: number, at: number) => {
    const floor = Math.floor(place);
    const part = place - floor;
    const one = sides[(floor % count) * 4 + at] ?? 0;
    return part === 0 ? one : one + ((sides[((floor + 1) % count) * 4 + at] ?? 0) - one) * part;
  };
  /** Both ends may lie between two points. */
  const stretch = (from: number, to: number) => {
    const [first, last] = [Math.floor(from) + 1, Math.ceil(to) - 1];
    ctx.moveTo(side(from, 0), side(from, 1));
    for (let index = first; index <= last; index++) ctx.lineTo(side(index, 0), side(index, 1));
    ctx.lineTo(side(to, 0), side(to, 1));
    ctx.lineTo(side(to, 2), side(to, 3));
    for (let index = last; index >= first; index--) ctx.lineTo(side(index, 2), side(index, 3));
    ctx.lineTo(side(from, 2), side(from, 3));
    ctx.closePath();
  };

  ctx.beginPath();
  const isDashed = (index: number) =>
    print.strong && line > CORE && (flows[index % count]?.presence ?? 0) < 0.2;
  const start = POINTS.findIndex((_, index) => isDashed(index) !== isDashed(index + 1));
  if (start < 0 && !isDashed(0)) {
    for (const inner of [0, 2]) {
      ctx.moveTo(sides[inner] ?? 0, sides[inner + 1] ?? 0);
      for (let at = 4 + inner; at < sides.length; at += 4) {
        ctx.lineTo(sides[at] ?? 0, sides[at + 1] ?? 0);
      }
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
      const [here, there] = [to % count, (to + 1) % count];
      const [dx, dy] = [(cx[there] ?? 0) - (cx[here] ?? 0), (cy[there] ?? 0) - (cy[here] ?? 0)];
      along.push((along.at(-1) ?? 0) + Math.hypot(dx, dy));
      to++;
    }
    if (!dashed) stretch(from, to);
    else {
      const long = along.at(-1) ?? 0;
      const dashes = Math.max(1, Math.round(long / ((DASH + SPACE) * scale)));
      const pitch = long / dashes;
      const drawn = (pitch * DASH) / (DASH + SPACE);
      // Only asked for lengths that grow: it goes on from where it was.
      let after = 1;
      const placeOf = (length: number) => {
        while (after < along.length - 1 && (along[after] ?? 0) < length) after++;
        const [before, next] = [along[after - 1] ?? 0, along[after] ?? 0];
        return from + after - 1 + Math.min(1, (length - before) / (next - before || 1));
      };
      for (let dash = 0; dash < dashes; dash++) {
        const begin = dash * pitch + (pitch - drawn) / 2;
        stretch(placeOf(begin), placeOf(begin + drawn));
      }
    }
    from = to;
  }
}

type Three = [Float64Array, Float64Array, Float64Array];
const NONE: Flow = { swell: 0, presence: 0, texture: 0 };

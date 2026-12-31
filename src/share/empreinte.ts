import { SYMBOL } from "../shell/symbol";
import { mix, toCss, toLab, toRgb, type CardColours, type Lab } from "./colours";
import { TOP } from "./figures";
import {
  baseLength,
  clamp,
  CORE,
  eased,
  flowOf,
  growth,
  LINES,
  momentOf,
  MOST,
  shownOf,
  type Flow,
  type Moment,
  type Print,
} from "./shape";

export type Focus = { game: number } | { zone: number };

export interface Placed {
  /** The centre of the triangle, in pixels. */
  x: number;
  y: number;
  /** Pixels for one unit of the symbol. */
  scale: number;
  colours: Pick<CardColours, "symbol" | "games" | "quiet">;
  /** How much of the period is drawn, 0 to 1, zone after zone. */
  progress?: number;
  /** One game stands out, by its place in the ranking, or one zone with all its
   *  games, and how much, 0 to 1. */
  focus?: Focus & { strength: number };
}

/** A line where nothing was played, then what the hours add, in units. */
const WIDTH = 0.52;
const WIDER = 0.42;
/** On each side, a line takes at most this part of the way to the next one: on
 *  steep sides it gets thinner, and never touches. */
const HALF = 0.36;
/** Part of a zone over which its colours turn into the next ones: a day of a week
 *  is wide enough to keep more of its own. */
const turnOf = (zones: number) => (zones <= 7 ? 0.5 : 0.75);
const DASH = 2.5;
const SPACE = 1.7;

/** The gaps close towards a zone that is this present. */
const CLOSED = 0.2;

/** How present a line is without play: the first ones, then one in two. */
function atRest(line: number, strong: number): number {
  if (line <= CORE) return 0.9 + 0.1 * strong;
  return line % 2 === 1 ? 0 : 0.6 + 0.25 * strong;
}

/** Draws the empreinte. Each line is one closed shape, filled with a single
 *  gradient that turns around the centre: its colour only depends on the angle,
 *  so it changes without a step, a gap or a tooth.
 *
 *  Keep `print` and `colours` the same objects from a frame to the next: the
 *  shapes and the colours are kept with them, and a frame that only changes the
 *  light of a game uses them again. */
export function drawEmpreinte(ctx: CanvasRenderingContext2D, print: Print, placed: Placed) {
  const { x, y, scale, colours, focus, progress = 1 } = placed;
  const drawing = finished(print, placed, progress);
  const { paths, fills } = drawing;
  const stops =
    focus && "zone" in focus
      ? (drawing.everyStop ??= drawing.sectors.reduce<Stop[][]>(
          (all, sector) => all.map((line, at) => line.concat(sector.lines[at] ?? [])),
          Array.from({ length: LINES }, () => []),
        ))
      : drawing.stops;
  const strength = focus ? clamp(focus.strength) : 0;
  const { bright } = labsOf(colours);
  const isLit = (games: number[], zone: number) =>
    focus !== undefined && ("game" in focus ? games.includes(focus.game) : focus.zone === zone);

  ctx.save();
  const dim = 1 - 0.8 * strength;
  for (let line = 0; line < LINES; line++) {
    const path = paths[line];
    if (!path) continue;
    const lit = strength === 0 ? [] : print.lines.map((of, zone) => {
      const drawn = of[line];
      return drawn && isLit(drawn.games, zone) ? 1 : 0;
    });
    if (!focus || strength === 0 || !lit.includes(1)) {
      // Nothing of what stands out here: the same colours, only paler.
      const fill = (fills[line] ??= ctx.createConicGradient(-Math.PI / 2, x, y));
      if (!filled.has(fill)) {
        filled.add(fill);
        for (const { clock, rgb, alpha } of stops[line] ?? []) fill.addColorStop(clock, toCss(rgb, alpha));
      }
      ctx.globalAlpha = dim;
      ctx.fillStyle = fill;
    } else {
      const fill = ctx.createConicGradient(-Math.PI / 2, x, y);
      for (const { clock, zone, next, turn, presence, tone, rgb, alpha } of stops[line] ?? []) {
        const light =
          strength * presence * ((lit[zone] ?? 0) * (1 - turn) + (lit[next] ?? 0) * turn);
        // The others share one colour: the chosen one takes that of the symbol.
        const isOther = "game" in focus && focus.game >= TOP;
        const shone = isOther && light > 0 ? toRgb(mix(tone, bright, light)) : rgb;
        fill.addColorStop(clock, toCss(shone, alpha * dim + (1 - alpha * dim) * light));
      }
      ctx.globalAlpha = 1;
      ctx.fillStyle = fill;
    }
    ctx.fill(path, "evenodd");
  }
  ctx.globalAlpha = 1;

  ctx.translate(x - 27.9 * 0.86 * scale, y - 32 * 0.86 * scale);
  ctx.scale(0.86 * scale, 0.86 * scale);
  ctx.lineCap = "round";
  ctx.lineJoin = "round";
  ctx.lineWidth = 4.6;
  ctx.strokeStyle = colours.symbol;
  ctx.stroke((symbol ??= new Path2D(SYMBOL)));
  ctx.restore();
}

let symbol: Path2D | undefined;

/** The colours that already have their stops. */
const filled = new WeakSet<CanvasGradient>();

/** A place around the centre where a line says its colour. */
interface Stop {
  clock: number;
  zone: number;
  next: number;
  turn: number;
  presence: number;
  tone: Lab;
  /** `tone`, ready to be written. */
  rgb: string;
  /** Without any game standing out. */
  alpha: number;
}

/** What one moment of the drawing is made of, whichever game stands out. */
interface Finished {
  shape: string;
  paths: Path2D[];
  colours: Placed["colours"];
  progress: number;
  sectors: Sector[];
  stops: Stop[][];
  /** With both ends of every zone too, for one of them to stand out. */
  everyStop?: Stop[][];
  /** The lines without any game standing out, ready to be painted. */
  fills: CanvasGradient[];
}

const kept = new WeakMap<Print, Finished>();

function finished(print: Print, { x, y, scale, colours }: Placed, progress: number): Finished {
  const known = kept.get(print);
  const shape = `${x} ${y} ${scale} ${progress}`;
  const sameShape = known?.shape === shape;
  const sameStops = known?.progress === progress && known.colours === colours;
  if (known && sameShape && sameStops) return known;
  const moment = momentOf(print, shownOf(print, progress));
  const sectors = known && sameStops ? known.sectors : sectorsOf(print, moment, colours, known);
  const made: Finished = {
    shape,
    paths: known && sameShape ? known.paths : tracePaths(print, moment, x, y, scale),
    colours,
    progress,
    sectors,
    stops: known && sameStops ? known.stops : joined(print, sectors),
    fills: [],
  };
  kept.set(print, made);
  return made;
}

interface Labs {
  quiet: Lab;
  bright: Lab;
  games: Lab[];
}
const labs = new WeakMap<Placed["colours"], Labs>();

/** Always the same objects for the same colours: they are compared as such. */
function labsOf(colours: Placed["colours"]): Labs {
  const known = labs.get(colours) ?? {
    quiet: toLab(colours.quiet),
    bright: toLab(colours.symbol),
    games: colours.games.map(toLab),
  };
  labs.set(colours, known);
  return known;
}

/** The colours of every line from the middle of a zone to the middle of the next.
 *  They only depend on how much of both zones is drawn. The turn starts between the
 *  last zone and the first one: that sector is cut in two. */
interface Sector {
  from: number;
  to: number;
  lines: Stop[][];
}

/** Those that did not change since the last frame are used again. */
function sectorsOf(
  print: Print,
  moment: Moment,
  colours: Placed["colours"],
  known: Finished | undefined,
): Sector[] {
  const { zones, lines, strong } = print;
  const { quiet, games } = labsOf(colours);
  const turning = turnOf(zones);
  /** Steps in a half of a sector, so that both its ends and its cut are one. */
  const half = Math.max(2, Math.ceil(42 / zones));
  return Array.from({ length: zones + 1 }, (_, index) => {
    const [zone, next] = [(index + zones - 1) % zones, index % zones];
    const [from, to] = [moment.presence[zone] ?? 0, moment.presence[next] ?? 0];
    const before = known?.colours === colours ? known.sectors[index] : undefined;
    if (before?.from === from && before.to === to) return before;
    const [first, last] = [index === 0 ? half : 0, index === zones ? half : half * 2];
    // At both ends, the colour is that of the zone there and of no other: two sectors
    // meet without a seam. Between them, each zone weighs as much as it is present:
    // beside an empty one there is one colour, which fades out, and a zone that is
    // hardly there hardly changes it.
    const equal = Math.min(from, to) / (Math.max(from, to) || 1);
    const steps = Array.from({ length: last - first + 1 }, (_, at) => {
      const part = (first + at) / (half * 2);
      const there = eased(part);
      const presence = from * (1 - there) + to * there;
      const usual = eased(clamp((part - (1 - turning) / 2) / turning));
      const weighed = presence > 0 ? (to * there) / presence : usual;
      return {
        clock: clamp((index - 0.5 + part) / zones),
        turn: usual * equal + weighed * (1 - equal),
        presence,
      };
    });
    const toneOf = (at: number, line: number) => games[lines[at]?.[line]?.colour ?? TOP] ?? quiet;
    return {
      from,
      to,
      lines: Array.from({ length: LINES }, (_, line) => {
        const rest = atRest(line, strong);
        const [one, other] = [toneOf(zone, line), toneOf(next, line)];
        let known = { tone: quiet, rgb: toRgb(quiet) };
        return steps.map(({ clock, turn, presence }): Stop => {
          let tone = one === other || turn === 0 ? one : turn === 1 ? other : mix(one, other, turn);
          if (presence * 1.3 < 1) tone = presence === 0 ? quiet : mix(quiet, tone, presence * 1.3);
          if (known.tone !== tone) known = { tone, rgb: toRgb(tone) };
          const alpha = rest + (1 - rest) * presence;
          return { clock, zone, next, turn, presence, tone, rgb: known.rgb, alpha };
        });
      }),
    };
  });
}

/** Every line all around: where it keeps one colour, only both ends are said. */
function joined({ zones, lines }: Print, sectors: Sector[]): Stop[][] {
  const same = lines.map((of, zone) => {
    const after = lines[(zone + 1) % zones] ?? [];
    return of.map(
      ({ colour, games }, line) =>
        after[line]?.colour === colour && String(after[line].games) === String(games),
    );
  });
  return Array.from({ length: LINES }, (_, line) => {
    const stops: Stop[] = [];
    let steady = false;
    for (const sector of sectors) {
      for (const stop of sector.lines[line] ?? []) {
        const last = stops.at(-1);
        const still =
          last?.tone === stop.tone &&
          last.presence === stop.presence &&
          (stop.presence === 0 ||
            same[stop.zone]?.[line] === true ||
            (last.turn === stop.turn && last.zone === stop.zone));
        if (still && steady) stops.pop();
        steady = still;
        stops.push(stop);
      }
    }
    return stops;
  });
}

/** One number for each line at each point, used again from a frame to the next. */
const factors = new Float64Array(MOST * LINES);
const inner = new Float64Array(MOST * LINES);
const outer = new Float64Array(MOST * LINES);

/** The shapes of all the lines. Both sides of a line are on the ray of each point,
 *  in order from the centre, with room left between two lines: they cannot cross. */
function tracePaths(print: Print, moment: Moment, x: number, y: number, scale: number): Path2D[] {
  const { points, spots, height } = print;
  const count = points.length;
  const flows = spots.map((spot) => flowOf(moment, spot));
  flows.forEach((flow, at) => {
    for (let line = 0; line < LINES; line++) factors[line * count + at] = growth(line, height, flow);
  });
  points.forEach((here, at) => {
    const before = at === 0 ? count - 1 : at - 1;
    const after = at === count - 1 ? 0 : at + 1;
    const from = points[before] ?? here;
    const to = points[after] ?? here;
    const wide = (WIDTH + WIDER * (flows[at]?.swell ?? 0)) / 2;
    for (let line = 0; line < LINES; line++) {
      const row = line * count;
      const factor = factors[row + at] ?? 0;
      const back = factors[row + before] ?? 0;
      const on = factors[row + after] ?? 0;
      const dx = to.x * on - from.x * back;
      const dy = to.y * on - from.y * back;
      // As wide across the line as asked, so wider along the ray when it leans.
      const asked = (wide * Math.sqrt(dx * dx + dy * dy)) / Math.abs(here.x * dy - here.y * dx);
      const under = line === 0 ? 1 : (factors[row - count + at] ?? 0);
      const above = line === LINES - 1 ? Infinity : (factors[row + count + at] ?? 0);
      const half = Math.min(asked, HALF * Math.min(factor - under, above - factor)) * scale;
      inner[row + at] = factor * scale - half;
      outer[row + at] = factor * scale + half;
    }
  });
  return Array.from({ length: LINES }, (_, line) => traceLine(print, flows, line, x, y));
}

/** The path of one line: its two sides, a little further apart where the hours are.
 *  Where almost nothing was played, gaps cut it in dashes: always at the same places,
 *  and closing little by little where something is played. */
function traceLine(
  print: Print,
  flows: readonly Flow[],
  line: number,
  x: number,
  y: number,
) {
  const { points, strong } = print;
  const path = new Path2D();
  const count = points.length;
  const row = line * count;
  const put = (edge: Float64Array, place: number, first: boolean) => {
    const floor = Math.floor(place);
    const part = place - floor;
    const [at, next] = [floor % count, (floor + 1) % count];
    const [one, two] = [points[at], points[next]];
    if (!one || !two) return;
    const [here, there] = [edge[row + at] ?? 0, edge[row + next] ?? 0];
    const px = x + one.x * here + (two.x * there - one.x * here) * part;
    const py = y + one.y * here + (two.y * there - one.y * here) * part;
    if (first) path.moveTo(px, py);
    else path.lineTo(px, py);
  };
  /** Both ends may lie between two points. */
  const stretch = (from: number, to: number) => {
    const [first, last] = [Math.floor(from) + 1, Math.ceil(to) - 1];
    put(outer, from, true);
    for (let at = first; at <= last; at++) put(outer, at, false);
    put(outer, to, false);
    put(inner, to, false);
    for (let at = last; at >= first; at--) put(inner, at, false);
    put(inner, from, false);
    path.closePath();
  };

  const gaps: { from: number; to: number }[] = [];
  if (strong > 0 && line > CORE) {
    const dashes = Math.round(baseLength(line) / (DASH + SPACE));
    const pitch = count / dashes;
    for (let dash = 0; dash < dashes; dash++) {
      const middle = (dash + 0.5) * pitch;
      const presence = flows[Math.floor(middle)]?.presence ?? 0;
      const half =
        (pitch / 2) * (SPACE / (DASH + SPACE)) * strong * clamp(1 - presence / CLOSED);
      if (half > 0) gaps.push({ from: middle - half, to: middle + half });
    }
  }
  const [first] = gaps;
  if (first) {
    gaps.forEach(({ to }, index) => stretch(to, gaps[index + 1]?.from ?? first.from + count));
    return path;
  }
  for (const edge of [outer, inner]) {
    for (let at = 0; at < count; at++) put(edge, at, at === 0);
    path.closePath();
  }
  return path;
}

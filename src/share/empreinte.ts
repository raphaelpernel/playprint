import { SYMBOL } from "../shell/symbol";
import { mix, toCss, toLab, toRgb, type CardColours, type Lab } from "./colours";
import { TOP } from "./figures";
import {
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

/** How present a line is without play: the first ones, then one in two. */
function atRest(line: number, strong: boolean): number {
  if (line <= CORE) return strong ? 1 : 0.9;
  if (line % 2 === 1) return 0;
  return strong ? 0.85 : 0.6;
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
  const { paths, stops, fills } = finished(print, placed, progress);
  const strength = focus ? clamp(focus.strength) : 0;
  const { bright } = labsOf(colours);

  ctx.save();
  for (let line = 0; line < LINES; line++) {
    const path = paths[line];
    if (!path) continue;
    const lit = print.lines.map((of) => (focus && of[line]?.games.includes(focus.game) ? 1 : 0));
    const dim = 1 - 0.8 * strength;
    if (!focus || strength === 0 || !lit.includes(1)) {
      // Nothing of the chosen game here: the same colours, only paler.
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
        const shone = focus.game >= TOP && light > 0 ? toRgb(mix(tone, bright, light)) : rgb;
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
  ctx.stroke(new Path2D(SYMBOL));
  ctx.restore();
}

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
  const { zones, lines, played, strong } = print;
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
    const steps = Array.from({ length: last - first + 1 }, (_, at) => {
      const part = (first + at) / (half * 2);
      const there = eased(part);
      return {
        clock: clamp((index - 0.5 + part) / zones),
        turn: eased(clamp((part - (1 - turning) / 2) / turning)),
        presence: from * (1 - there) + to * there,
      };
    });
    const toneOf = (at: number, line: number) => games[lines[at]?.[line]?.colour ?? TOP] ?? quiet;
    return {
      from,
      to,
      lines: Array.from({ length: LINES }, (_, line) => {
        const rest = atRest(line, strong);
        // Beside an empty zone there is one colour, which fades out.
        const one = toneOf(played[zone] ? zone : next, line);
        const other = toneOf(played[next] ? next : zone, line);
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
  return Array.from({ length: LINES }, (_, line) => traceLine(print, flows, line, x, y, scale));
}

/** The path of one line: its two sides, a little further apart where the hours
 *  are. What is left to fill in a strengthened drawing is in dashes. */
function traceLine(print: Print, flows: readonly Flow[], line: number, x: number, y: number, scale: number) {
  const path = new Path2D();
  const count = print.points.length;
  const row = line * count;
  const isDashed = (index: number) =>
    print.strong && line > CORE && (flows[index % count]?.presence ?? 0) < 0.2;
  const start = print.points.findIndex((_, index) => isDashed(index) !== isDashed(index + 1));
  if (start < 0 && !isDashed(0)) {
    for (const edge of [outer, inner]) {
      print.points.forEach((point, index) => {
        const away = edge[row + index] ?? 0;
        if (index === 0) path.moveTo(x + point.x * away, y + point.y * away);
        else path.lineTo(x + point.x * away, y + point.y * away);
      });
      path.closePath();
    }
    return path;
  }
  /** Outer x and y, then inner x and y, one point after the other. */
  const sides = new Float64Array(count * 4);
  print.points.forEach((point, index) => {
    const [out, into] = [outer[row + index] ?? 0, inner[row + index] ?? 0];
    sides[index * 4] = x + point.x * out;
    sides[index * 4 + 1] = y + point.y * out;
    sides[index * 4 + 2] = x + point.x * into;
    sides[index * 4 + 3] = y + point.y * into;
  });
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
    path.moveTo(side(from, 0), side(from, 1));
    for (let index = first; index <= last; index++) path.lineTo(side(index, 0), side(index, 1));
    path.lineTo(side(to, 0), side(to, 1));
    path.lineTo(side(to, 2), side(to, 3));
    for (let index = last; index >= first; index--) path.lineTo(side(index, 2), side(index, 3));
    path.lineTo(side(from, 2), side(from, 3));
    path.closePath();
  };

  // From one end of a run of dashes to the other, in whole dashes.
  const first = Math.max(start, 0) + 1;
  for (let from = first; from < first + count; ) {
    const dashed = isDashed(from);
    let to = from;
    const along = [0];
    while (to < first + count && isDashed(to) === dashed) {
      const [here, there] = [to % count, (to + 1) % count];
      along.push((along.at(-1) ?? 0) + Math.hypot(side(there, 0) - side(here, 0), side(there, 1) - side(here, 1)));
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
  return path;
}

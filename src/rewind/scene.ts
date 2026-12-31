import { barLabel } from "../format";
import type { CardColours } from "../share/colours";
import { drawEmpreinte, type Focus } from "../share/empreinte";
import {
  eased,
  flowOf,
  growth,
  LINES,
  momentOf,
  prepare,
  shownOf,
  type Hours,
  type Print,
  type Spot,
} from "../share/shape";
import { Run } from "./run";

export const GROW_MS = 1400;
const LIGHT_MS = 180;
/** Of the names of the months, in pixels of the page. */
const LETTERS = 14;
/** Free around each name. */
const ASIDE = 4;
/** Around the drawing, for these names. */
const ROOM = { side: 44, top: 26 };
/** How far a whole year goes from the centre, in units of the symbol: to the left, to
 *  the right, and to the top as to the foot. */
const REACH = { left: 63, right: 94, high: 86 };

export interface Place {
  x: number;
  y: number;
  scale: number;
}

/** As large as it can be, in the middle of its place. */
export function placeOf(width: number, height: number): Place {
  const scale = Math.max(
    0.1,
    Math.min(
      (width - 2 * ROOM.side) / (REACH.left + REACH.right),
      (height - 2 * ROOM.top) / (2 * REACH.high),
    ),
  );
  return { x: width / 2 + ((REACH.left - REACH.right) / 2) * scale, y: height / 2, scale };
}

/** The middle of a name, and half of the room it takes. */
export interface Label {
  text: string;
  zone: number;
  x: number;
  y: number;
  halfWidth: number;
  halfHeight: number;
}

/** Where the middle of each zone is among the points, which never changes. */
const middles = new WeakMap<Print, number[]>();
function middlesOf(print: Print): number[] {
  const known =
    middles.get(print) ??
    Array.from({ length: print.zones }, (_, zone) => {
      const clock = (zone + 0.5) / print.zones;
      const away = print.points.map((point) => Math.abs(point.clock - clock));
      return away.indexOf(Math.min(...away));
    });
  middles.set(print, known);
  return known;
}

/** Of a finished drawing: they no longer move, whatever stands out in it. */
const settled = new WeakMap<Print, { shape: string; labels: Label[] }>();

/** The names of the months, each as close to the last line as it can be without
 *  touching it: it slides away from the centre until its room is free. */
export function labelsOf(print: Print, year: Hours, place: Place, progress = 1): Label[] {
  if (progress < 1) return lookFor(print, year, place, progress);
  const shape = `${place.x} ${place.y} ${place.scale}`;
  const known = settled.get(print);
  if (known?.shape === shape) return known.labels;
  const labels = lookFor(print, year, place, 1);
  settled.set(print, { shape, labels });
  return labels;
}

function lookFor(print: Print, year: Hours, { x, y, scale }: Place, progress: number): Label[] {
  const moment = momentOf(print, shownOf(print, progress));
  const line = print.points.map((point, at) => {
    const out = growth(LINES - 1, print.height, flowOf(moment, print.spots[at] as Spot)) * scale;
    return { x: point.x * out, y: point.y * out };
  });
  return middlesOf(print).map((middle, zone) => {
    const text = namesOf(year)[zone] ?? "";
    const halfWidth = (text.length * LETTERS * 0.62) / 2 + ASIDE;
    const halfHeight = LETTERS / 2 + ASIDE;
    const point = line[middle] ?? { x: 1, y: 0 };
    const far = Math.hypot(point.x, point.y);
    const [towardsX, towardsY] = [point.x / far, point.y / far];
    // How far aside of the way of the name a point can be and still be in its room.
    const wide = halfWidth * Math.abs(towardsY) + halfHeight * Math.abs(towardsX);
    let away = far;
    for (const one of line) {
      // Most points are far from that way: this runs for each of them, twelve times.
      if (Math.abs(one.x * towardsY - one.y * towardsX) >= wide) continue;
      if (one.x * towardsX + one.y * towardsY <= 0) continue;
      // Up to there, the room of the name holds this point of the line.
      away = Math.max(away, Math.min(until(one.x, towardsX, halfWidth), until(one.y, towardsY, halfHeight)));
    }
    return { text, zone, x: x + towardsX * away, y: y + towardsY * away, halfWidth, halfHeight };
  });
}

const until = (at: number, towards: number, half: number) =>
  Math.abs(towards) < 1e-6 ? Infinity : at / towards + half / Math.abs(towards);

const names = new WeakMap<Hours, string[]>();
function namesOf(year: Hours): string[] {
  const known =
    names.get(year) ?? year.zones.map(({ start }) => barLabel(start, year.unit, year.zones.length));
  names.set(year, known);
  return known;
}

export interface Painted {
  year: Hours;
  print: Print;
  colours: CardColours;
  /** Of the page; `ratio` gives those of the canvas. */
  width: number;
  height: number;
  ratio: number;
  progress: number;
  focus?: (Focus & { strength: number }) | undefined;
}

/** The months that a choice lights. */
export const monthsOf = ({ zones }: Pick<Hours, "zones">, focus: Focus): number[] =>
  "zone" in focus
    ? [focus.zone]
    : zones.flatMap(({ games }, zone) => ((games[focus.game] ?? 0) > 0 ? [zone] : []));

/** One frame. Keep `print` and `colours` the same objects: see `drawEmpreinte`. */
export function paintScene(ctx: CanvasRenderingContext2D, painted: Painted) {
  const { year, print, colours, width, height, ratio, progress, focus } = painted;
  const place = placeOf(width, height);
  ctx.fillStyle = colours.back;
  ctx.fillRect(0, 0, width * ratio, height * ratio);
  drawEmpreinte(ctx, print, {
    x: place.x * ratio,
    y: place.y * ratio,
    scale: place.scale * ratio,
    colours,
    progress,
    ...(focus && { focus }),
  });
  // The month that is being drawn, then those of what was chosen.
  const strong = focus?.strength
    ? monthsOf(year, focus)
    : progress < 1
      ? [Math.floor(progress * print.zones)]
      : [];
  ctx.textBaseline = "middle";
  ctx.textAlign = "center";
  for (const { text, zone, x, y } of labelsOf(print, year, place, progress)) {
    const isStrong = strong.includes(zone);
    ctx.font = `${isStrong ? 700 : 400} ${LETTERS * ratio}px Inter, "Segoe UI", sans-serif`;
    ctx.fillStyle = isStrong ? colours.text : colours.muted;
    ctx.fillText(text, x * ratio, y * ratio);
  }
}

/** A frame costs what it paints: a large or very sharp drawing gives up a little of its
 *  sharpness while it moves, and has it all once still. */
const MOVING_PIXELS = 550_000;
export const movingRatio = (width: number, height: number, ratio: number) =>
  Math.min(ratio, Math.sqrt(MOVING_PIXELS / (width * height)));

/** What is on the canvas, and how it goes from one state to the next. */
export class Scene {
  private readonly growing = new Run();
  private readonly lighting = new Run();
  private canvas: HTMLCanvasElement | null = null;
  private drawn: Pick<Painted, "year" | "print" | "colours"> | undefined;
  private size = { width: 0, height: 0, ratio: 1 };
  private progress = 1;
  /** Out of sight. */
  private away = false;
  private focus: (Focus & { strength: number }) | undefined;

  attach(canvas: HTMLCanvasElement | null) {
    this.canvas = canvas;
    if (!canvas) this.settle();
  }

  /** Out of sight, until `show`: what moved stops there, and nothing more is painted. */
  leave() {
    this.away = true;
    this.settle();
  }

  private settle() {
    this.growing.stop();
    this.lighting.stop();
    this.progress = 1;
    this.focus = undefined;
  }

  /** Another year starts whole: `grow` draws it little by little. */
  show(year: Hours, colours: CardColours) {
    this.away = false;
    if (this.drawn?.year !== year) this.settle();
    const print = this.drawn?.year === year ? this.drawn.print : prepare(year);
    this.drawn = { year, print, colours };
    this.paint();
  }

  resize(width: number, height: number, ratio: number) {
    // Nothing is painted out of sight.
    if (width < 1 || height < 1) return;
    this.size = { width, height, ratio };
    this.paint();
  }

  grow(still: boolean) {
    this.growing.start(still ? 0 : GROW_MS, (part) => {
      this.progress = eased(part);
      this.paint();
    });
  }

  /** False when it was already whole. */
  finish = () => this.growing.finish();

  light(focus: Focus | undefined, still: boolean) {
    const [before, from] = [this.focus, this.focus?.strength ?? 0];
    if (!focus && !before) return;
    this.lighting.start(still ? 0 : LIGHT_MS, (part) => {
      // From one game to the next, the others stay pale.
      if (focus) this.focus = { ...focus, strength: from + (1 - from) * eased(part) };
      else if (before) this.focus = part < 1 ? { ...before, strength: from * (1 - part) } : undefined;
      // The drawing paints it too, while it grows.
      if (!this.growing.running) this.paint();
    });
  }

  paint() {
    const { canvas, drawn, size } = this;
    const ctx = canvas?.getContext("2d");
    if (this.away || !canvas || !ctx || !drawn || size.width === 0) return;
    const { width, height } = size;
    const moves = this.growing.running || this.lighting.running;
    const ratio = moves ? movingRatio(width, height, size.ratio) : size.ratio;
    const [across, down] = [Math.round(width * ratio), Math.round(height * ratio)];
    // Even the same size would empty it.
    if (canvas.width !== across) canvas.width = across;
    if (canvas.height !== down) canvas.height = down;
    paintScene(ctx, { ...drawn, width, height, ratio, progress: this.progress, focus: this.focus });
  }
}

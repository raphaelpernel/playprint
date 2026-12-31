// @vitest-environment jsdom
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { CARDS, type CardCase } from "../preview/cards";
import { LINES, growth, flowOf, momentOf, prepare, shownOf, type Spot } from "../share/shape";
import { Run } from "./run";
import { labelsOf, monthsOf, placeOf } from "./scene";

const YEARS = Object.entries(CARDS).filter(([, { figures }]) => figures.unit === "month" && !figures.empty);
/** The place of the drawing at 1024 x 680, 1280 x 800 and 2560 x 1080. */
const PLACES = [[566, 528], [717, 648], [977, 928]] as const;

test.each(YEARS)("%s: the names of the months are whole, apart from the lines and each other", (_, { figures }) => {
  const print = prepare(figures);
  for (const [width, height] of PLACES) {
    const place = placeOf(width, height);
    for (const progress of [0, 0.3, 0.7, 1]) {
      const labels = labelsOf(print, figures, place, progress);
      expect(labels.map(({ text }) => text)).toEqual([
        "Janv", "Févr", "Mars", "Avr", "Mai", "Juin", "Juil", "Août", "Sept", "Oct", "Nov", "Déc",
      ]);
      const moment = momentOf(print, shownOf(print, progress));
      const line = print.points.map((point, at) => {
        const out = growth(LINES - 1, print.height, flowOf(moment, print.spots[at] as Spot)) * place.scale;
        return { x: place.x + point.x * out, y: place.y + point.y * out };
      });
      labels.forEach((label, index) => {
        const { x, y, halfWidth, halfHeight } = label;
        const name = `${label.text} ${width} ${progress}`;
        expect(x - halfWidth, name).toBeGreaterThanOrEqual(0);
        expect(x + halfWidth, name).toBeLessThanOrEqual(width);
        expect(y - halfHeight, name).toBeGreaterThanOrEqual(0);
        expect(y + halfHeight, name).toBeLessThanOrEqual(height);
        const inside = line.filter(
          (point) => Math.abs(point.x - x) < halfWidth - 0.01 && Math.abs(point.y - y) < halfHeight - 0.01,
        );
        expect(inside, name).toEqual([]);
        const over = labels
          .slice(index + 1)
          .filter(
            (other) =>
              Math.abs(other.x - x) < halfWidth + other.halfWidth - 8 &&
              Math.abs(other.y - y) < halfHeight + other.halfHeight - 8,
          );
        expect(over.map(({ text }) => text), name).toEqual([]);
      });
    }
  }
});

test("the names of a finished drawing are looked for once a size", () => {
  const { figures } = CARDS["year"] as CardCase;
  const print = prepare(figures);
  const [small, large] = [placeOf(717, 648), placeOf(977, 928)];
  const labels = labelsOf(print, figures, small);
  expect(labelsOf(print, figures, { ...small })).toBe(labels);
  const others = labelsOf(print, figures, large);
  expect(others).not.toEqual(labels);
  expect(labelsOf(print, figures, large)).toBe(others);
  expect(labelsOf(print, figures, small)).toEqual(labels);
  // While it draws itself, they move.
  expect(labelsOf(print, figures, small, 0.4)).not.toEqual(labels);
});

test("a game lights the months where it was played, an anecdote its own", () => {
  const { figures } = CARDS["year"] as CardCase;
  const months = figures.zones.flatMap(({ games }, month) => ((games[1] ?? 0) > 0 ? [month] : []));
  expect(monthsOf(figures, { game: 1 })).toEqual(months);
  expect(monthsOf(figures, { zone: 8 })).toEqual([8]);
});

let frames: FrameRequestCallback[];
let hidden: boolean;
beforeEach(() => {
  frames = [];
  hidden = false;
  vi.stubGlobal("requestAnimationFrame", (one: FrameRequestCallback) => frames.push(one));
  vi.stubGlobal("cancelAnimationFrame", (id: number) => void (frames[id - 1] = () => {}));
  vi.spyOn(document, "hidden", "get").mockImplementation(() => hidden);
});
afterEach(() => {
  vi.unstubAllGlobals();
  vi.restoreAllMocks();
});
const frame = (at: number) => frames.at(-1)?.(at);

test("a run goes to its end once, then asks for nothing", () => {
  const run = new Run();
  const parts: number[] = [];
  run.start(100, (part) => parts.push(part));
  frame(1000);
  frame(1050);
  expect(run.running).toBe(true);
  frame(1100);
  expect(parts).toEqual([0, 0, 0.5, 1]);
  expect(run.running).toBe(false);
  expect(run.finish()).toBe(false);
  expect(frames).toHaveLength(3);
});

test("a finished run is whole, a stopped one stays where it was", () => {
  const run = new Run();
  const parts: number[] = [];
  run.start(100, (part) => parts.push(part));
  expect(run.finish()).toBe(true);
  expect(parts).toEqual([0, 1]);
  run.start(100, (part) => parts.push(part));
  run.stop();
  frame(5000);
  expect(parts).toEqual([0, 1, 0]);
});

test("nothing runs in a window that nobody sees", () => {
  const run = new Run();
  const parts: number[] = [];
  run.start(100, (part) => parts.push(part));
  hidden = true;
  document.dispatchEvent(new Event("visibilitychange"));
  expect(parts).toEqual([0, 1]);
  expect(run.running).toBe(false);
  run.start(100, (part) => parts.push(part));
  expect(parts).toEqual([0, 1, 1]);
  expect(frames).toHaveLength(1);
});

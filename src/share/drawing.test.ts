import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { CARDS } from "../preview/cards";
import tokens from "../styles/tokens.css?raw";
import type { CardColours, CardTheme } from "./colours";
import { drawCard, HEIGHT, WIDTH } from "./drawCard";
import { drawEmpreinte } from "./empreinte";
import { flowAt, growth, LINES, outline, prepare, shownOf } from "./shape";

/** Every case of the preview that has a card. */
const CASES = Object.entries(CARDS).filter(([, { figures }]) => !figures.empty);
const MARGIN = 80;

function coloursOf(theme: CardTheme): CardColours {
  const role = (name: string) => {
    const [, light = "", dark = ""] =
      tokens.match(new RegExp(`--${name}: light-dark\\((#\\w+), (#\\w+)\\)`)) ?? [];
    return theme === "light" ? light : dark;
  };
  return {
    back: role("card"),
    text: role("card-text"),
    muted: role("card-muted"),
    unit: role("card-unit"),
    symbol: role("card-symbol"),
    tile: role("card-tile"),
    onTile: "#f6f8ff",
    edge: role("art-border"),
    games: [role("card-1"), role("card-2"), role("card-3"), role("card-others")],
    quiet: role("card-quiet"),
  };
}

interface Said {
  text: string;
  x: number;
  y: number;
  width: number;
  size: number;
}

const letters = new Intl.Segmenter("fr", { granularity: "grapheme" });

/** Stands for a canvas: writes down what is drawn. A letter is as wide as the
 *  widest ones of the two fonts on average, so real text is narrower. */
function recorder() {
  const calls: unknown[] = [];
  const said: Said[] = [];
  const points: [number, number][] = [];
  const stops: [number, string][][] = [];
  const state: Record<string, unknown> = { font: "", textAlign: "left" };
  const size = () => Number(/([\d.]+)px/.exec(String(state["font"]))?.[1]);
  const widthOf = (text: string) => [...letters.segment(text)].length * size() * 0.6;
  const own: Record<string, (...sent: never[]) => unknown> = {
    measureText: (text: string) => ({ width: widthOf(text), actualBoundingBoxLeft: 0 }),
    fillText: (text: string, x: number, y: number) => {
      calls.push(["fillText", text, x, y, state["font"], state["fillStyle"]]);
      if (state["textAlign"] === "left") said.push({ text, x, y, width: widthOf(text), size: size() });
    },
    createConicGradient: (...sent: number[]) => {
      const mine: [number, string][] = [];
      stops.push(mine);
      calls.push(["createConicGradient", ...sent]);
      return { addColorStop: (at: number, colour: string) => mine.push([at, colour]) };
    },
    moveTo: (x: number, y: number) => points.push([x, y]),
    lineTo: (x: number, y: number) => points.push([x, y]),
  };
  const ctx = new Proxy(state, {
    get: (_, name: string) =>
      own[name] ?? (name in state ? state[name] : (...sent: unknown[]) => void calls.push([name, ...sent])),
    set: (_, name: string, value) => {
      state[name] = value;
      return true;
    },
  }) as unknown as CanvasRenderingContext2D;
  return { ctx, calls, said, points, stops };
}

beforeEach(() => vi.stubGlobal("Path2D", function Path2D() {}));
afterEach(() => vi.unstubAllGlobals());

const draw = (name: string, theme: CardTheme = "dark") => {
  const found = CARDS[name];
  if (!found) throw new Error(name);
  const record = recorder();
  const pictures = new Map(found.figures.games.map(({ id }) => [id, null]));
  drawCard(record.ctx, { ...found, pictures, colours: coloursOf(theme) });
  return record;
};

test.each(CASES)("%s: every text is whole inside the margins and apart from the others", (name) => {
  const { said } = draw(name);
  expect(said.length).toBeGreaterThanOrEqual(4);
  for (const one of said) {
    expect(one.text, "never cut to nothing").not.toBe("");
    expect(one.x).toBeGreaterThanOrEqual(MARGIN);
    expect(one.x + one.width, one.text).toBeLessThanOrEqual(WIDTH - MARGIN + 0.01);
    expect(one.y, one.text).toBeLessThanOrEqual(HEIGHT - 56);
    // Seven pixels at least when the card is shown 400 wide.
    expect(one.size, one.text).toBeGreaterThanOrEqual(28);
  }
  for (const [index, one] of said.entries()) {
    for (const other of said.slice(index + 1)) {
      const beside = one.x + one.width <= other.x + 0.01 || other.x + other.width <= one.x + 0.01;
      // From the top of the capitals of one to the foot of the other.
      const above = one.y <= other.y - other.size * 0.72 || other.y <= one.y - one.size * 0.72;
      expect(beside || above, `${one.text} / ${other.text}`).toBe(true);
    }
  }
});

test.each(CASES)("%s: the drawing stays in its place, away from the words", (name) => {
  const { points } = draw(name);
  const [xs, ys] = [points.map(([x]) => x), points.map(([, y]) => y)];
  expect(Math.min(...xs)).toBeGreaterThanOrEqual(900);
  expect(Math.max(...xs)).toBeLessThanOrEqual(WIDTH - MARGIN);
  expect(Math.min(...ys)).toBeGreaterThanOrEqual(30);
  expect(Math.max(...ys)).toBeLessThanOrEqual(606);
});

test("a period played to the full everywhere fits as well", () => {
  const found = CARDS["thousands"];
  if (!found) throw new Error();
  const zones = found.figures.zones.map((zone) => ({ ...zone, totalMs: 1e9 }));
  const { ctx, points } = recorder();
  drawCard(ctx, { ...found, figures: { ...found.figures, zones }, pictures: new Map(), colours: coloursOf("dark") });
  expect(Math.max(...points.map(([x]) => x))).toBeLessThanOrEqual(WIDTH - MARGIN);
  expect(Math.min(...points.map(([, y]) => y))).toBeGreaterThanOrEqual(30);
});

test.each(CASES)("%s: two lines never meet, at any moment of the drawing", (_, { figures }) => {
  const print = prepare(figures);
  // Widest line of the drawing, in units.
  const widest = 0.94;
  let tightest = Infinity;
  for (const progress of [0, 0.3, 0.55, 1]) {
    const shown = shownOf(print, progress);
    for (const { x, y, clock } of outline(720)) {
      const flow = flowAt(print, clock, shown);
      const away = Math.hypot(x, y);
      for (let line = 1; line < LINES; line++) {
        const space = (growth(line, clock, flow) - growth(line - 1, clock, flow)) * away;
        tightest = Math.min(tightest, space);
      }
    }
  }
  expect(tightest).toBeGreaterThan(widest * 0.75);
});

test("the same figures give the same card, another theme only other colours", () => {
  const [one, again, light] = [draw("year"), draw("year"), draw("year", "light")];
  expect(again.calls).toEqual(one.calls);
  expect(again.points).toEqual(one.points);
  expect(again.stops).toEqual(one.stops);
  expect(light.points).toEqual(one.points);
  expect(light.stops).not.toEqual(one.stops);
});

test("a colour turns into the next one without a step", () => {
  for (const name of ["year", "week", "month", "forty"]) {
    for (const stops of draw(name, "light").stops) {
      const channels = stops.map(([, colour]) => (colour.match(/[\d.]+/g) ?? []).map(Number));
      channels.slice(1).forEach((colour, index) => {
        const before = channels[index] ?? [];
        [0, 1, 2].forEach((at) => {
          expect(Math.abs((colour[at] ?? 0) - (before[at] ?? 0))).toBeLessThanOrEqual(110);
        });
      });
      // The end meets the beginning.
      expect(stops.at(-1)?.[1]).toBe(stops[0]?.[1]);
    }
  }
});

const placed = { x: 0, y: 0, scale: 1, colours: coloursOf("dark") };
const alphaAt = (stops: [number, string][], clock: number) => {
  const nearest = stops.reduce((best, stop) =>
    Math.abs(stop[0] - clock) < Math.abs(best[0] - clock) ? stop : best,
  );
  return Number(/([\d.]+)\)$/.exec(nearest[1])?.[1]);
};

test("the drawing can stop after some zones", () => {
  const print = prepare(CARDS["year"]?.figures ?? never());
  const whole = recorder();
  const half = recorder();
  drawEmpreinte(whole.ctx, print, placed);
  drawEmpreinte(half.ctx, print, { ...placed, progress: 0.5 });
  // Line 9 is one of those that only show where something was played.
  const line = (stops: [number, string][][]) => stops[9] ?? [];
  expect(alphaAt(line(half.stops), 2.5 / 12)).toBe(1);
  expect(alphaAt(line(half.stops), 9.5 / 12)).toBe(0);
  expect(alphaAt(line(whole.stops), 9.5 / 12)).toBe(1);
});

test("one game lights its own zones only", () => {
  const figures = CARDS["forty"]?.figures ?? never();
  const print = prepare(figures);
  for (const game of [0, 5, 39]) {
    const { ctx, stops } = recorder();
    drawEmpreinte(ctx, print, { ...placed, focus: { game, strength: 1 } });
    figures.zones.forEach(({ games }, zone) => {
      const brightest = Math.max(...stops.map((line) => alphaAt(line, (zone + 0.5) / 12)));
      if ((games[game] ?? 0) > 0) expect(brightest).toBeGreaterThan(0.95);
      else expect(brightest).toBeLessThan(0.3);
    });
  }
});

test("almost nothing played gives the strengthened drawing", () => {
  const strong = CASES.filter(([, { figures }]) => prepare(figures).strong).map(([name]) => name);
  expect(strong).toEqual(["zone", "two", "twoMonth", "twoWeek", "seconds"]);
});

function never(): never {
  throw new Error("No such case");
}

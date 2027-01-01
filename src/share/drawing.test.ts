import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { CARDS } from "../preview/cards";
import tokens from "../styles/tokens.css?raw";
import type { CardColours, CardTheme } from "./colours";
import { drawCard, EMPREINTE, HEIGHT, WIDTH } from "./drawCard";
import { drawEmpreinte } from "./empreinte";
import type { ShareFigures } from "./figures";
import { flowAt, growth, LINES, prepare, shownOf, type Print } from "./shape";

// Slow rather than stuck when the PC is busy.
vi.setConfig({ testTimeout: 30_000 });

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

type Point = [number, number];

/** Stands for a shape of the canvas: its closed pieces. */
class Traced {
  pieces: Point[][] = [];
  moveTo(x: number, y: number) {
    this.pieces.push([[x, y]]);
  }
  lineTo(x: number, y: number) {
    this.pieces.at(-1)?.push([x, y]);
  }
  closePath() {}
}

const letters = new Intl.Segmenter("fr", { granularity: "grapheme" });

/** Stands for a canvas: writes down what is drawn. A letter is as wide as the
 *  widest ones of the two fonts on average, so real text is narrower. */
function recorder() {
  const calls: unknown[] = [];
  const said: Said[] = [];
  const lines: Traced[] = [];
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
      return { mine, sent, addColorStop: (at: number, colour: string) => mine.push([at, colour]) };
    },
    // A line, and its colours as they are painted.
    fill: (line: Traced) => {
      lines.push(line);
      const { mine } = state["fillStyle"] as { mine: [number, string][] };
      const dim = Number(state["globalAlpha"]);
      stops.push(
        mine.map(([at, colour]) => [
          at,
          colour.replace(/[\d.]+\)$/, (alpha) => `${(parseFloat(alpha) * dim).toFixed(3)})`),
        ]),
      );
    },
  };
  const ctx = new Proxy(state, {
    get: (_, name: string) =>
      own[name] ?? (name in state ? state[name] : (...sent: unknown[]) => void calls.push([name, ...sent])),
    set: (_, name: string, value) => {
      state[name] = value;
      return true;
    },
  }) as unknown as CanvasRenderingContext2D;
  return { ctx, calls, said, lines, stops };
}

beforeEach(() => vi.stubGlobal("Path2D", Traced));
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

const pointsOf = (lines: Traced[]) => lines.flatMap(({ pieces }) => pieces.flat());

const PARTS = 360;

/** The sides of a line as x, y, x, y, those around the same angle together: the
 *  ones of a part of the turn go from `starts[part]` to the next start. */
function sidesOf({ pieces }: Traced, x: number, y: number) {
  const all = pieces.reduce((sum, piece) => sum + piece.length, 0);
  const [raw, parts] = [new Float64Array(all * 4), new Uint16Array(all)];
  const starts = new Uint32Array(PARTS + 1);
  let at = 0;
  for (const piece of pieces) {
    let from = piece.at(-1) ?? never();
    for (const to of piece) {
      raw.set(from, at * 4);
      raw.set(to, at * 4 + 2);
      const angle = Math.atan2((from[1] + to[1]) / 2 - y, (from[0] + to[0]) / 2 - x);
      const part = Math.floor((angle / (2 * Math.PI) + 1) * PARTS) % PARTS;
      parts[at++] = part;
      starts[part + 1] = (starts[part + 1] ?? 0) + 1;
      from = to;
    }
  }
  for (let part = 0; part < PARTS; part++) starts[part + 1] = (starts[part + 1] ?? 0) + (starts[part] ?? 0);
  const [sides, next] = [new Float64Array(all * 4), starts.slice()];
  parts.forEach((part, index) => {
    const place = next[part] ?? 0;
    next[part] = place + 1;
    sides.set(raw.subarray(index * 4, index * 4 + 4), place * 4);
  });
  return { sides, starts };
}

/** How many times two lines of the drawing cross or touch: every side of one is
 *  compared with the sides of the next one around the same angle. */
function crossings(lines: Traced[], { x, y }: { x: number; y: number }): number {
  let found = 0;
  const all = lines.map((line) => sidesOf(line, x, y));
  all.slice(1).forEach((outer, index) => {
    const inner = all[index] ?? never();
    const [p, q] = [inner.sides, outer.sides];
    for (let part = 0; part < PARTS; part++) {
      for (const near of [(part + PARTS - 1) % PARTS, part, (part + 1) % PARTS]) {
        const last = (outer.starts[near + 1] ?? 0) * 4;
        for (let i = (inner.starts[part] ?? 0) * 4; i < (inner.starts[part + 1] ?? 0) * 4; i += 4) {
          const [ax, ay, bx, by] = [p[i] ?? 0, p[i + 1] ?? 0, p[i + 2] ?? 0, p[i + 3] ?? 0];
          for (let j = (outer.starts[near] ?? 0) * 4; j < last; j += 4) {
            const cx = q[j] ?? 0;
            const cy = q[j + 1] ?? 0;
            const dx = q[j + 2] ?? 0;
            const dy = q[j + 3] ?? 0;
            const one = (bx - ax) * (cy - ay) - (by - ay) * (cx - ax);
            const two = (bx - ax) * (dy - ay) - (by - ay) * (dx - ax);
            if (one * two > 0) continue;
            const three = (dx - cx) * (ay - cy) - (dy - cy) * (ax - cx);
            const four = (dx - cx) * (by - cy) - (dy - cy) * (bx - cx);
            if (three * four <= 0) found++;
          }
        }
      }
    }
  });
  return found;
}

test("the comparison sees two lines that cross", () => {
  const ring = (radius: number, wave: number) => {
    const line = new Traced();
    line.pieces = [
      Array.from({ length: 480 }, (_, at): Point => {
        const angle = (at / 480) * 2 * Math.PI;
        const away = radius + wave * Math.sin(angle * 5);
        return [away * Math.cos(angle), away * Math.sin(angle)];
      }),
    ];
    return line;
  };
  expect(crossings([ring(10, 0), ring(11, 0.9)], { x: 0, y: 0 })).toBe(0);
  expect(crossings([ring(10, 0), ring(11, 1.2)], { x: 0, y: 0 })).toBe(10);
});

/** Hours by zone, and by quarter of month for a year, with nothing plausible. */
function hoursOf(hours: number[], quarters: number[] = []): ShareFigures {
  const year = CARDS["year"]?.figures ?? never();
  const ms = (hour: number) => Math.round(hour * 3_600_000);
  return {
    ...year,
    unit: hours.length === 12 ? "month" : "day",
    totalMs: hours.reduce((sum, hour) => sum + ms(hour), 0),
    daysPlayed: 5,
    outsideTwoDaysMs: [...hours].sort((a, b) => b - a).slice(2).reduce((sum, hour) => sum + ms(hour), 0),
    zones: hours.map((hour, zone) => ({
      start: "",
      totalMs: ms(hour),
      games: [0, 1, 2, 3, 4].map((game) => ms((hour * ((zone + game) % 5)) / 10)),
    })),
    texture: hours.length === 12 ? quarters.map(ms) : [],
  };
}

let seed = 11;
const chance = () => (seed = (seed * 16807) % 2147483647) / 2147483647;
/** Whole, isolated, in blocks, one enormous: what a period can look like. */
const HISTORIES = [7, 12, 28, 29, 30, 31].flatMap((zones) =>
  Array.from({ length: 24 }, (_, turn) => {
    const some = [1, 0.5, 0.25, 0.1][turn % 4] ?? 1;
    const quarters = Array.from({ length: zones * 4 }, (_, quarter) => {
      const block = turn % 3 === 1 ? Math.floor(quarter / 8) % 2 : 1;
      if (!block || chance() > some) return 0;
      return turn % 5 === 0 ? 24 : turn % 5 === 1 ? 24 * chance() ** 6 : 24 * chance();
    });
    const hours = Array.from({ length: zones }, (_, zone) =>
      quarters.slice(zone * 4, zone * 4 + 4).reduce((sum, hour) => sum + hour, 0),
    );
    if (turn === 0) hours.forEach((_, zone) => (hours[zone] = zone % 2 ? 0 : 24));
    return hoursOf(hours, quarters);
  }),
);
/** 28 and 29 March, 1 and 2 April, 6 h each. */
const EXTREME = hoursOf(
  Array.from({ length: 12 }, (_, month) => (month === 2 || month === 3 ? 12 : 0)),
  Array.from({ length: 48 }, (_, quarter) => (quarter === 11 || quarter === 12 ? 12 : 0)),
);
const DRAWN: [string, ShareFigures[]][] = [
  ["the cases of the preview", CASES.map(([, { figures }]) => figures)],
  ["four days around two months", [EXTREME]],
  ...[7, 12, 28, 29, 30, 31].map((zones): [string, ShareFigures[]] => [
    `invented periods of ${zones} zones`,
    HISTORIES.filter((figures) => figures.zones.length === zones),
  ]),
];

test.each(DRAWN)("%s: lines never touch, and stay in their place away from the words", (_, all) => {
  for (const [index, figures] of all.entries()) {
    const print = prepare(figures);
    for (const progress of index % 4 ? [1] : [0.55, 1]) {
      const { ctx, lines } = recorder();
      drawEmpreinte(ctx, print, { ...placed, ...EMPREINTE, progress });
      expect(lines).toHaveLength(LINES);
      expect(crossings(lines, EMPREINTE), `period ${index}`).toBe(0);
      let [left, right, top, foot] = [Infinity, -Infinity, Infinity, -Infinity];
      for (const [x, y] of pointsOf(lines)) {
        [left, right] = [Math.min(left, x), Math.max(right, x)];
        [top, foot] = [Math.min(top, y), Math.max(foot, y)];
      }
      expect(left).toBeGreaterThanOrEqual(900);
      expect(right).toBeLessThanOrEqual(WIDTH - MARGIN);
      expect(top).toBeGreaterThanOrEqual(30);
      expect(foot).toBeLessThanOrEqual(606);
    }
  }
});

test("a full period everywhere fits as well", () => {
  for (const zones of [7, 12, 31]) {
    const { ctx, lines } = recorder();
    const full = hoursOf(Array.from({ length: zones }, () => 24), Array.from({ length: 48 }, () => 6));
    drawEmpreinte(ctx, prepare(full), { ...placed, ...EMPREINTE });
    expect(Math.max(...pointsOf(lines).map(([x]) => x))).toBeLessThanOrEqual(WIDTH - MARGIN);
    expect(Math.min(...pointsOf(lines).map(([, y]) => y))).toBeGreaterThanOrEqual(30);
  }
});

test.each(DRAWN)("%s: each zone is as large as its own hours say", (_, all) => {
  // One question for each period, not for each angle: there are thousands.
  const wrong = all.flatMap((figures, index) => contradictions(figures).map((one) => `${index}: ${one}`));
  expect(wrong).toEqual([]);
});

/** Where the drawing says something else than the hours. */
function contradictions(figures: ShareFigures): string[] {
  const print = prepare(figures);
  const { zones } = figures;
  const shown = shownOf(print, 1);
  const at = (place: number) => flowAt(print, ((place + 0.5) / zones.length) % 1, shown);
  const middles = zones.map(({ totalMs }, zone) => ({ zone, totalMs, ...at(zone) }));
  const wrong: string[] = [];
  const most = Math.max(...zones.map(({ totalMs }) => totalMs));
  const same = (one: number, other: number) => Math.abs(one - other) < 1e-9;
  const within = (value: number, one: number, other: number) =>
    value > Math.min(one, other) - 1e-9 && value < Math.max(one, other) + 1e-9;
  for (const { zone, totalMs, swell, presence, texture } of middles) {
    if (!same(texture, 0)) wrong.push(`${zone}: texture in the middle`);
    // Whole after some minutes, or a good part of the most played zone.
    const enough = totalMs >= Math.min(300_000, most * 0.3);
    if (totalMs === 0 ? !same(presence, 0) : enough ? !same(presence, 1) : presence <= 0) {
      wrong.push(`${zone}: colour`);
    }
    if (totalMs === 0 ? !same(swell, print.rest) : swell < print.rest + (enough ? 0.05 : 0)) {
      wrong.push(`${zone}: swell`);
    }
  }
  const sorted = [...middles].sort((a, b) => a.totalMs - b.totalMs);
  sorted.slice(1).forEach(({ zone, totalMs, swell }, index) => {
    const smaller = sorted[index] ?? never();
    if (totalMs === smaller.totalMs ? !same(swell, smaller.swell) : swell < smaller.swell - 1e-9) {
      wrong.push(`${zone} against ${smaller.zone}`);
    }
  });
  middles.forEach((one, zone) => {
    const other = middles[(zone + 1) % zones.length] ?? never();
    for (const part of [0.1, 0.3, 0.5, 0.7, 0.9]) {
      const { swell, presence, texture } = at(zone + part);
      if (!within(swell, one.swell, other.swell)) wrong.push(`${zone} + ${part}: swell`);
      if (!within(presence, one.presence, other.presence)) wrong.push(`${zone} + ${part}: colour`);
      if (texture > 1e-9) wrong.push(`${zone} + ${part}: texture`);
    }
  });
  return wrong;
}

test("a day of 3 h is never larger than one of 4 h, wherever they are", () => {
  const hours = Array.from({ length: 31 }, () => 0);
  [hours[0], hours[2], hours[10], hours[11], hours[12]] = [4, 4, 3, 3, 3];
  const print = prepare(hoursOf(hours));
  const day = (number: number) => flowAt(print, (number - 0.5) / 31, shownOf(print, 1));
  expect(day(1).swell).toBeGreaterThan(day(12).swell);
  expect(day(1).swell).toBeCloseTo(day(3).swell, 9);
  expect(day(11).swell).toBeCloseTo(day(12).swell, 9);
  expect(day(2)).toMatchObject({ swell: 0, presence: 0 });
});

/** Hours at places, nothing elsewhere. */
const played = (zones: number, hours: Record<number, number>) =>
  Array.from({ length: zones }, (_, zone) => hours[zone] ?? 0);
const SECOND = 1 / 3600;
const MINUTE = 1 / 60;
/** What was there before a session starts in the empty zone 5. */
const STARTS: [string, number[]][] = [
  ["isolated days", played(31, { 0: 4, 2: 4, 10: 3, 11: 3, 12: 3 })],
  ["a steady month", Array.from({ length: 31 }, (_, day) => (day === 5 ? 0 : 3))],
  ["a third day", played(31, { 9: 4, 20: 2 })],
  ["a second month", played(12, { 2: 30 })],
  ["a year", Array.from({ length: 12 }, (_, month) => (month === 5 ? 0 : 20 + month))],
  ["a week", played(7, { 0: 2, 1: 1, 6: 3 })],
];

/** The same, some time after the session has started. */
function after(hours: number[], time: number) {
  const now = hours.map((hour, zone) => (zone === 5 ? time : hour));
  const quarters = now.flatMap((hour) => [hour / 4, hour / 4, hour / 4, hour / 4]);
  const print = prepare(hoursOf(now, quarters));
  const { ctx, lines, stops } = recorder();
  drawEmpreinte(ctx, print, { ...placed, ...EMPREINTE });
  return { print, now, lines, stops };
}

/** How far the drawing moves at most, in pixels, and how much its colours change. */
function change(one: ReturnType<typeof after>, other: ReturnType<typeof after>) {
  let moved = 0;
  const all = shownOf(one.print, 1);
  for (const { x, y, clock } of one.print.points) {
    const [from, to] = [flowAt(one.print, clock, all), flowAt(other.print, clock, all)];
    for (const line of [0, 9, LINES - 1]) {
      const by = growth(line, one.print.height, from) - growth(line, other.print.height, to);
      moved = Math.max(moved, Math.abs(by) * Math.hypot(x, y) * EMPREINTE.scale);
    }
  }
  let faded = 0;
  one.stops.forEach((stops, line) => {
    for (let clock = 0; clock <= 1; clock += 1 / 124) {
      const [from, to] = [colourAt(stops, clock), colourAt(other.stops[line] ?? [], clock)];
      from.forEach((value, at) => (faded = Math.max(faded, Math.abs(value - (to[at] ?? 0)))));
    }
  });
  // The gaps of the dashes also open and close little by little.
  const area = ({ lines }: ReturnType<typeof after>) =>
    lines.map(({ pieces }) => Math.abs(pieces.reduce((sum, piece, index) => {
      const own = piece.reduce((all, [x, y], at) => {
        const [nextX, nextY] = piece[(at + 1) % piece.length] ?? [0, 0];
        return all + (x * nextY - y * nextX) / 2;
      }, 0);
      // Two whole rings: the inner one is a hole.
      return sum + (pieces.length === 2 && index === 1 && piece.length > 200 ? -own : own);
    }, 0)));
  const [before, now] = [area(one), area(other)];
  const filled = Math.max(...before.map((value, line) => Math.abs(1 - (now[line] ?? 0) / value)));
  return { moved, faded, filled };
}

/** Red, green and blue as they are seen: times how opaque they are, then that. */
function colourAt(stops: [number, string][], clock: number): number[] {
  const read = (stop: [number, string] | undefined) => {
    const [r = 0, g = 0, b = 0, a = 0] = (stop?.[1].match(/[\d.]+/g) ?? []).map(Number);
    return [r * a, g * a, b * a, a * 255];
  };
  const next = Math.max(1, stops.findIndex(([at]) => at >= clock));
  const [from, to] = [stops[next - 1], stops[next]];
  const part = (clock - (from?.[0] ?? 0)) / ((to?.[0] ?? 0) - (from?.[0] ?? 0) || 1);
  const [one, other] = [read(from), read(to)];
  return one.map((value, at) => value + ((other[at] ?? 0) - value) * part);
}

test.each(STARTS)("%s: a session that starts does not make the drawing jump", (_, hours) => {
  const nothing = after(hours, 0);
  const second = change(nothing, after(hours, SECOND));
  expect(second.moved).toBeLessThan(0.1);
  expect(second.faded).toBeLessThan(2);
  expect(second.filled).toBeLessThan(0.01);
  // Then little by little: no step in the ten first minutes.
  let before = nothing;
  for (let time = 5; time <= 600; time += 5) {
    const now = after(hours, time * SECOND);
    const { moved, filled } = change(before, now);
    expect(moved, `${time} s`).toBeLessThan(2);
    expect(filled, `${time} s`).toBeLessThan(0.06);
    before = now;
  }
});

test.each(STARTS)("%s: order and ties hold from the first second, ten minutes are seen", (_, hours) => {
  const swells = [0, SECOND, MINUTE, 10 * MINUTE].map((time) => {
    const { print, now } = after(hours, time);
    const flows = now.map((_, zone) => flowAt(print, (zone + 0.5) / now.length, shownOf(print, 1)));
    for (const [zone, hour] of now.entries()) {
      for (const [other, less] of now.entries()) {
        const [one, two] = [flows[zone] ?? never(), flows[other] ?? never()];
        if (hour > less) expect(one.swell).toBeGreaterThan(two.swell);
        if (hour === less) expect(one.swell).toBeCloseTo(two.swell, 9);
        if (hour >= less) expect(one.presence).toBeGreaterThanOrEqual(two.presence);
      }
    }
    return { ...(flows[5] ?? never()), rest: print.rest };
  });
  expect(swells[0]).toMatchObject({ presence: 0 });
  expect(swells[2]?.presence).toBeGreaterThan(0.05);
  expect(swells[3]?.presence).toBe(1);
  expect((swells[3]?.swell ?? 0) - (swells[3]?.rest ?? 0)).toBeGreaterThan(0.25);
});

/** Where the middle of a zone shows two colours, or another one than if the whole
 *  period was that zone: its colour and its light are its own. */
function seams(print: Print, zones: number[], more: Partial<Parameters<typeof drawEmpreinte>[2]>) {
  const paint = (of: Print) => {
    const { ctx, stops } = recorder();
    drawEmpreinte(ctx, of, { ...placed, ...more });
    return stops;
  };
  const drawn = paint(print);
  return zones.flatMap((zone) => {
    const all = <T,>(values: T[]) => values.map(() => values[zone] ?? never());
    const alone = paint({ ...print, there: all(print.there), lines: all(print.lines) });
    const middle = (zone + 0.5) / print.zones;
    return drawn.flatMap((stops, line) => {
      const here = stops.filter(([clock]) => Math.abs(clock - middle) < 1e-9);
      // Where a colour does not change, only its two ends are said.
      const after = stops.findIndex(([clock]) => clock > middle);
      const said = here.length ? here : stops.slice(after - 1, after + 1);
      const own = alone[line]?.[0]?.[1] ?? never();
      // The colour to the letter, how opaque it is to the last rounding.
      const [tone, alpha] = [own.replace(/[\d.]+\)$/, ""), Number(/([\d.]+)\)$/.exec(own)?.[1])];
      const close = (colour: string) =>
        colour.startsWith(tone) && Math.abs(Number(/([\d.]+)\)$/.exec(colour)?.[1]) - alpha) < 0.0015;
      return said.every(([, colour]) => colour === said[0]?.[1] && close(colour))
        ? []
        : [`zone ${zone}, line ${line}: ${said.map(([, colour]) => colour).join(" then ")}, not ${own}`];
    });
  });
}

test.each(["sunday0", "sunday60", "sunday150", "sunday600"])("%s: no seam at the middle of a day", (name) => {
  const { figures } = CARDS[name] ?? never();
  const print = prepare(figures);
  for (const theme of ["light", "dark"] as const) {
    const colours = coloursOf(theme);
    for (const game of [-1, 0, 1, 2]) {
      const focus = game < 0 ? {} : { focus: { game, strength: 0.7 } };
      expect(seams(print, [0, 1, 2, 3, 4, 5, 6], { colours, ...focus })).toEqual([]);
    }
  }
});

test.each([7, 12, 28, 29, 30, 31])("invented periods of %i zones: no seam at the middle of a zone", (zones) => {
  const themes = [coloursOf("light"), coloursOf("dark")];
  const met = new Set<string>();
  HISTORIES.filter((figures) => figures.zones.length === zones).forEach((figures, index) => {
    // One zone at each stage of its first minutes, wherever it is.
    const zone = (index * 5) % zones;
    const hours = figures.zones.map(({ totalMs }) => totalMs / 3_600_000);
    hours[zone] = [0, SECOND, MINUTE, 2.5 * MINUTE, 4 * MINUTE, 10 * MINUTE][index % 6] ?? 0;
    const print = prepare(hoursOf(hours, figures.texture.map((ms) => ms / 3_600_000)));
    const presence = print.there[zone] ?? 0;
    met.add(presence === 0 ? "none" : presence < 1 ? "partial" : "full");
    const near = [(zone + zones - 1) % zones, zone, (zone + 1) % zones];
    for (const colours of themes) {
      for (const more of [{}, { focus: { game: index % 5, strength: 1 } }]) {
        expect(seams(print, near, { colours, ...more }), `period ${index}`).toEqual([]);
      }
    }
  });
  expect(met.size).toBe(3);
});

test("isolated days are hills, not the points of a star", () => {
  for (const zones of [28, 31]) {
    const { ctx, lines } = recorder();
    const print = prepare(hoursOf(Array.from({ length: zones }, (_, zone) => (zone % 2 ? 0 : 6))));
    drawEmpreinte(ctx, print, { ...placed, scale: 1 });
    const [last = []] = lines.at(-1)?.pieces ?? [];
    const away = last.map(([x, y]) => Math.hypot(x, y));
    // How much further a day goes than an empty one, against how wide it is.
    const day = 480 / zones;
    const climbs = away.map((here, index) => Math.abs(here - (away[Math.round(index + day) % 480] ?? here)));
    const width = (2 * Math.PI * Math.max(...away)) / zones;
    expect(Math.max(...climbs)).toBeLessThan(width * 1.4);
  }
});

test("a frame that only changes the light uses the same shapes again", () => {
  const { figures } = CARDS["year"] ?? never();
  const print = prepare(figures);
  const frame = (more: Partial<Parameters<typeof drawEmpreinte>[2]>, of = print) => {
    const record = recorder();
    drawEmpreinte(record.ctx, of, { ...placed, ...more });
    return record;
  };
  const first = frame({});
  const lit = frame({ focus: { game: 1, strength: 0.6 } });
  lit.lines.forEach((line, index) => expect(line).toBe(first.lines[index]));
  expect(lit.stops).not.toEqual(first.stops);
  // Nothing is kept that should not be.
  for (const more of [{ progress: 0.4 }, { scale: 2 }, { colours: coloursOf("light") }, {}]) {
    const [again, fresh] = [frame(more), frame(more, prepare(figures))];
    expect(again.lines).toEqual(fresh.lines);
    expect(again.stops).toEqual(fresh.stops);
  }
});

test("the same figures give the same card, another theme only other colours", () => {
  const [one, again, light] = [draw("year"), draw("year"), draw("year", "light")];
  expect(again.calls).toEqual(one.calls);
  expect(again.lines).toEqual(one.lines);
  expect(again.stops).toEqual(one.stops);
  expect(light.lines).toEqual(one.lines);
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
  const alpha = (stop: [number, string] | undefined) => Number(/([\d.]+)\)$/.exec(stop?.[1] ?? "")?.[1]);
  const after = stops.findIndex(([at]) => at >= clock);
  const [from, to] = [stops[Math.max(0, after - 1)], stops[after]];
  const part = (clock - (from?.[0] ?? 0)) / ((to?.[0] ?? 0) - (from?.[0] ?? 0) || 1);
  return alpha(from) + (alpha(to) - alpha(from)) * part;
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

test("one zone keeps its colours while the others fade", () => {
  const figures = CARDS["year"]?.figures ?? never();
  const print = prepare(figures);
  const paint = (more: Partial<Parameters<typeof drawEmpreinte>[2]>) => {
    const { ctx, stops } = recorder();
    drawEmpreinte(ctx, print, { ...placed, ...more });
    return stops;
  };
  const [plain, lit] = [paint({}), paint({ focus: { zone: 4, strength: 1 } })];
  figures.zones.forEach((_, zone) => {
    const middle = (zone + 0.5) / 12;
    lit.forEach((stops, line) => {
      if (zone === 4) expect(colourAt(stops, middle)).toEqual(colourAt(plain[line] ?? [], middle));
      else expect(alphaAt(stops, middle)).toBeLessThan(0.3);
    });
  });
});

test("almost nothing played gives the strengthened drawing", () => {
  const strong = CASES.filter(([, { figures }]) => prepare(figures).strong === 1).map(([name]) => name);
  expect(strong).toEqual(["zone", "two", "sunday0", "twoMonth", "twoWeek", "seconds"]);
});

function never(): never {
  throw new Error("No such case");
}

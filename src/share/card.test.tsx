// @vitest-environment jsdom
import { act } from "react";
import { createRoot, type Root } from "react-dom/client";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { CARDS } from "../preview/cards";
import { Card } from "./Card";
import { cardFile, type CardRequest } from "./file";
import { loadCover } from "./pictures";

/** An address says how it answers. */
class FakeImage {
  naturalWidth = 0;
  naturalHeight = 0;
  crossOrigin: string | null = null;
  onload = () => undefined;
  onerror = () => undefined;
  address = "";
  set src(address: string) {
    this.address = address;
    if (address === "good") {
      [this.naturalWidth, this.naturalHeight] = [600, 900];
      setTimeout(() => this.onload(), 10);
    } else if (address === "hollow") setTimeout(() => this.onload(), 10);
    else if (address === "broken") setTimeout(() => this.onerror(), 10);
  }
}

let root: Root;
let place: HTMLElement;
beforeEach(() => {
  vi.useFakeTimers();
  vi.stubGlobal("Image", FakeImage);
  vi.stubGlobal("IS_REACT_ACT_ENVIRONMENT", true);
  Object.defineProperty(document, "fonts", { configurable: true, value: { load: async () => [{}] } });
  // jsdom has no canvas: what is drawn is tested in `drawing.test.ts`.
  HTMLCanvasElement.prototype.getContext = () => null;
  place = document.body.appendChild(document.createElement("div"));
  root = createRoot(place);
});
afterEach(() => {
  act(() => root.unmount());
  place.remove();
  vi.useRealTimers();
  vi.unstubAllGlobals();
  vi.restoreAllMocks();
});

const request = (name: string): CardRequest => {
  const found = CARDS[name];
  if (!found) throw new Error(name);
  return { figures: found.figures, nickname: found.nickname, covers: found.covers, theme: "dark" };
};

test("the card says in words what it shows", () => {
  act(() => root.render(<Card request={request("week")} />));
  const canvas = place.querySelector("canvas");
  expect([canvas?.width, canvas?.height]).toEqual([1600, 900]);
  expect(canvas?.getAttribute("aria-label")?.replaceAll("\u00a0", " ")).toBe(
    "7 au 13 décembre 2026 : 18 h 42. Comète Zéro 9 h 24, Les Îles de Verre 6 h 08, Nocturne IV 3 h 10.",
  );
});

test.each([
  ["hidden", "Affiche au moins un jeu"],
  ["nothing", "Choisis une autre période"],
  ["never", "Lance un jeu"],
])("%s: the reason in place of an empty card, and no file", async (name, words) => {
  act(() => root.render(<Card request={request(name)} />));
  expect(place.querySelector("canvas")).toBeNull();
  expect(place.textContent).toContain(words);
  await expect(cardFile(request(name))).rejects.toThrow(words);
});

const settled = async (addresses: string[], after: number) => {
  let found: unknown = "waiting";
  void loadCover(addresses).then((picture) => (found = picture));
  await vi.advanceTimersByTimeAsync(after);
  return found;
};

test("a cover that cannot be shown leaves the place to the next one, then to the initials", async () => {
  expect(await settled(["broken", "good"], 50)).toMatchObject({ address: "good" });
  // Without it the canvas could not be saved.
  expect(await settled(["good"], 50)).toMatchObject({ crossOrigin: "anonymous" });
  expect(await settled(["broken", "hollow"], 50)).toBeNull();
  expect(await settled([], 0)).toBeNull();
});

test("a cover that never answers does not hold the card back", async () => {
  expect(await settled(["silent"], 4_900)).toBe("waiting");
  expect(await settled(["silent"], 5_100)).toBeNull();
});

const fonts = (load: () => Promise<unknown[]>) =>
  Object.defineProperty(document, "fonts", { configurable: true, value: { load } });
const FAILED = "Les polices de Playprint n’ont pas pu être chargées. Réessaie dans un instant.";

test.each<[string, () => Promise<unknown[]>, number]>([
  ["are not there", async () => [], 10],
  ["cannot be read", () => Promise.reject(new DOMException("A network error occurred.")), 10],
  ["never answer", () => new Promise(() => undefined), 5_100],
])("no file when the fonts of the app %s", async (_, load, after) => {
  fonts(load);
  let said = "waiting";
  cardFile({ ...request("week"), covers: () => [] }).then(
    () => (said = "a file"),
    (error: Error) => (said = error.message),
  );
  await vi.advanceTimersByTimeAsync(after);
  expect(said).toBe(FAILED);
});

test("the card is shown without waiting long for its fonts, then again with them", async () => {
  const drawn = vi.spyOn(HTMLCanvasElement.prototype, "getContext");
  let arrive: (faces: unknown[]) => void = () => undefined;
  const slow = new Promise<unknown[]>((resolve) => (arrive = resolve));
  fonts(() => slow);
  act(() => root.render(<Card request={{ ...request("week"), covers: () => [] }} />));
  await vi.advanceTimersByTimeAsync(900);
  expect(drawn).not.toHaveBeenCalled();
  await vi.advanceTimersByTimeAsync(200);
  expect(drawn).toHaveBeenCalledTimes(1);
  await vi.advanceTimersByTimeAsync(20_000);
  expect(drawn).toHaveBeenCalledTimes(1);
  arrive([{}]);
  await vi.advanceTimersByTimeAsync(0);
  expect(drawn).toHaveBeenCalledTimes(2);
});

/** A canvas that only knows what is written and which covers are on it. */
function screen() {
  let on: unknown[] = [];
  const ctx = new Proxy({} as Record<string, unknown>, {
    get: (state, name: string) => {
      if (name in state) return state[name];
      if (name === "measureText") return () => ({ width: 10, actualBoundingBoxLeft: 0 });
      if (name === "createConicGradient") return () => ({ addColorStop: () => undefined });
      if (name === "fillText") return (text: string) => on.push(text);
      if (name === "drawImage") return ({ address }: FakeImage) => on.push(address);
      if (name === "fillRect") {
        return (x: number, y: number, width: number, height: number) => {
          if (x === 0 && y === 0 && width === 1600 && height === 900) on = [];
        };
      }
      return () => undefined;
    },
  });
  vi.stubGlobal("Path2D", class { moveTo() {} lineTo() {} closePath() {} });
  HTMLCanvasElement.prototype.getContext = (() => ctx) as never;
  HTMLCanvasElement.prototype.toBlob = (done: BlobCallback) => done(null);
  return () => on;
}

const NAMES = ["Comète Zéro", "Les Îles de Verre", "Nocturne IV"];
/** The same week, without its first game. */
function afterHiding(of: CardRequest): CardRequest {
  const { figures } = of;
  const games = figures.games.slice(1);
  return { ...of, figures: { ...figures, games, totalMs: figures.totalMs - (figures.games[0]?.durationMs ?? 0) } };
}

test.each<[string, () => Promise<unknown[]>]>([
  ["are there", async () => [{}]],
  ["never answer", () => new Promise(() => undefined)],
])("a game just hidden leaves the screen at once when the fonts %s", async (_, load) => {
  const on = screen();
  fonts(load);
  const before: CardRequest = { ...request("week"), covers: () => ["good"] };
  act(() => root.render(<Card request={before} />));
  await vi.advanceTimersByTimeAsync(1_500);
  expect(on()).toEqual(expect.arrayContaining(NAMES));
  expect(on().filter((one) => one === "good")).toHaveLength(3);
  // Nothing is awaited after this: it is what the next paint shows.
  act(() => root.render(<Card request={afterHiding(before)} />));
  expect(on()).not.toContain(NAMES[0]);
  expect(on()).toEqual(expect.arrayContaining(NAMES.slice(1)));
  // The covers already there do not blink either.
  expect(on().filter((one) => one === "good")).toHaveLength(2);
});

test("a game hidden before anything was drawn is never drawn", async () => {
  const on = screen();
  fonts(() => new Promise(() => undefined));
  const before: CardRequest = { ...request("week"), covers: () => [] };
  act(() => root.render(<Card request={before} />));
  await vi.advanceTimersByTimeAsync(900);
  act(() => root.render(<Card request={afterHiding(before)} />));
  expect(on()).toEqual([]);
  await vi.advanceTimersByTimeAsync(200);
  expect(on()).not.toContain(NAMES[0]);
  expect(on()).toContain(NAMES[1]);
});

test("a file asked right after hiding a game does not have it", async () => {
  const on = screen();
  let arrive: (faces: unknown[]) => void = () => undefined;
  const slow = new Promise<unknown[]>((resolve) => (arrive = resolve));
  fonts(() => slow);
  const before: CardRequest = { ...request("week"), covers: () => [] };
  act(() => root.render(<Card request={before} />));
  const file = cardFile(afterHiding(before)).catch(() => undefined);
  act(() => root.render(<Card request={afterHiding(before)} />));
  arrive([{}]);
  await vi.advanceTimersByTimeAsync(10);
  await file;
  expect(on()).not.toContain(NAMES[0]);
  expect(on()).toContain(NAMES[1]);
});

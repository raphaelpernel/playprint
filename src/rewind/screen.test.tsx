// @vitest-environment jsdom
/** The Rewind in the real page, over a Rust that only answers what it needs. */
import { emit } from "@tauri-apps/api/event";
import { clearMocks, mockIPC, mockWindows } from "@tauri-apps/api/mocks";
import { act } from "react";
import { createRoot, type Root } from "react-dom/client";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import type { CardChoice, Overview, Period, Update } from "../api";
import { App } from "../App";
import { figuresOf } from "../preview/figures";
import { daysOf, idOf, overviewOf, statsOf, TODAY, type Played } from "../preview/history";
import { STATES } from "../preview/states";
import type { ShareFigures } from "../share/figures";
import { Scene } from "./scene";

const usual = STATES["rewindUsual"] as (typeof STATES)[string];
const twoDays = STATES["rewindTwoDays"] as (typeof STATES)[string];
const A = "Comète Zéro";
const B = "Les Îles de Verre";
let overview: Overview;
let history: Played[];
let today: string;
let hidden: number[];
let choice: CardChoice;
let sent: string[];
let still: boolean;
let answers: Record<string, (payload: Record<string, unknown>) => unknown>;
let root: Root;

const figures = (period: Period, without: number[] = []): ShareFigures => {
  const [from, to] = daysOf(period);
  return figuresOf(
    { from, to, unit: period.kind === "year" ? "month" : "day", since: usual.since },
    history,
    history.map(({ game }) => game).filter((game) => without.includes(idOf(game))),
  );
};
/** A year after today is not one that can be shown. */
const yearsOf = () =>
  [2025, 2026]
    .filter((year) => year <= Number(today.slice(0, 4)))
    .map((year) => figures({ kind: "year", year }))
    .filter(({ totalMs }) => totalMs > 0);
const rust: typeof answers = {
  overview: () => structuredClone(overview),
  stats: ({ period }) => statsOf(history, period as Period, usual.since),
  covers: () => [],
  settings: () => ({ theme: "light", coverDownload: false, version: "0.0.0" }),
  rewind: () => ({ today, totalMs: overviewOf(history).totalMs, years: yearsOf(), hidden: [...hidden], choice: { ...choice } }),
  open_card: ({ period }) => ({
    takenUtcMs: Date.parse(`${TODAY}T21:05:00`),
    totalMs: overview.totalMs,
    running: null,
    games: figures(period as Period).games,
    hidden: [...hidden],
    choice: { ...choice },
  }),
  share_figures: ({ period, hidden }) => figures(period as Period, hidden as number[]),
};

const settle = (ms = 0) =>
  act(async () => {
    for (let turn = 0; turn < 6; turn++) await new Promise((done) => setTimeout(done, 0));
    if (ms) await new Promise((done) => setTimeout(done, ms));
  });
const find = <T extends HTMLElement = HTMLElement>(selector: string) =>
  document.querySelector<T>(selector);
function need<T extends HTMLElement = HTMLElement>(selector: string) {
  const target = find<T>(selector);
  if (!target) throw new Error(`Nothing at ${selector}`);
  return target;
}
const click = async (selector: string) => {
  await act(async () => {
    need(selector).focus();
    need(selector).click();
  });
  await settle();
};
const key = async (name: string, more: KeyboardEventInit = {}) => {
  const event = new KeyboardEvent("keydown", { key: name, bubbles: true, cancelable: true, ...more });
  await act(async () => void (document.activeElement ?? document.body).dispatchEvent(event));
  await settle();
  return event;
};
const text = (selector = "body") => need(selector).textContent.replaceAll(/[\u00a0\u202f]/g, " ");
const view = () => find(".rewind")?.dataset["view"];
const said = () => text(".rewind > [role=status]");
const start = async () => {
  await act(async () => root.render(<App />));
  await settle();
};
const open = async () => {
  await start();
  await click("#nav-rewind");
};
const play = (played: Played[]) => {
  history = played;
  overview = { ...overviewOf(played), nickname: "Zoé" };
};
const chooseYear = async (place: string) => {
  const list = need<HTMLSelectElement>("#rewind-year");
  await act(async () => {
    list.focus();
    list.value = place;
    list.dispatchEvent(new Event("change", { bubbles: true }));
  });
  await settle();
};

beforeEach(() => {
  vi.stubGlobal("IS_REACT_ACT_ENVIRONMENT", true);
  vi.stubGlobal("ResizeObserver", class { observe() {} disconnect() {} });
  vi.stubGlobal("matchMedia", (query: string) =>
    Object.assign(new EventTarget(), { matches: query.includes("reduced-motion") && still }),
  );
  Element.prototype.scrollTo = function (this: Element, _x?: unknown, y?: number) {
    this.scrollTop = y ?? 0;
  } as typeof Element.prototype.scrollTo;
  // jsdom draws nothing: see `scene.test.ts`.
  HTMLCanvasElement.prototype.getContext = () => null;
  Object.defineProperty(document, "fonts", { configurable: true, value: { load: async () => [{}] } });
  play(usual.history);
  today = TODAY;
  hidden = [];
  choice = { covers: true, withNickname: true, nickname: null };
  sent = [];
  // Without movement, except where a test is about it.
  still = true;
  answers = {};
  mockWindows("main");
  mockIPC(
    (command, payload) => {
      sent.push(command);
      return (answers[command] ?? rust[command])?.((payload ?? {}) as Record<string, unknown>) ?? null;
    },
    { shouldMockEvents: true },
  );
  root = createRoot(document.body.appendChild(document.createElement("div")));
});
afterEach(async () => {
  await act(async () => root.unmount());
  document.body.innerHTML = "";
  clearMocks();
  vi.unstubAllGlobals();
  vi.restoreAllMocks();
});

test("the menu opens the current year, Fermer gives back the page and the focus", async () => {
  await start();
  await click("#nav-games");
  need(".content").scrollTop = 90;
  await click("#nav-rewind");
  expect(view()).toBe("year");
  expect(text("h1")).toBe("Ton année · 2026");
  expect(document.activeElement).toBe(find(".rewind-stage"));
  expect(need("#nav-rewind").getAttribute("aria-current")).toBe("page");
  await click("#rewind-close");
  expect(find(".rewind")).toBeNull();
  expect(text("h1")).toBe("Jeux");
  expect(need(".content").scrollTop).toBe(90);
  expect(document.activeElement).toBe(find("#nav-rewind"));
});

test("arrows and Espace go through the four views and stop at the last", async () => {
  await open();
  const seen = [view()];
  for (const name of ["ArrowRight", " ", "ArrowRight", "ArrowRight", " "]) {
    expect((await key(name)).defaultPrevented).toBe(true);
    seen.push(view());
  }
  expect(seen).toEqual(["year", "podium", "fact", "print", "print", "print"]);
  expect(find("#share-said")).toBeNull();
  await key("ArrowLeft");
  expect(view()).toBe("fact");
  await key("ArrowLeft");
  await key("ArrowLeft");
  await key("ArrowLeft");
  expect(view()).toBe("year");
  await key("Escape");
  expect(find(".rewind")).toBeNull();
  // Left: its keys no longer do anything.
  await key("ArrowRight");
  expect(find(".rewind")).toBeNull();
});

test("a held key, or one with Ctrl or Alt, does not run through the views", async () => {
  await open();
  await key("ArrowRight", { repeat: true });
  await key("ArrowRight", { altKey: true });
  await key("ArrowRight", { ctrlKey: true });
  expect(view()).toBe("year");
});

test("Espace on a button presses that button only", async () => {
  await open();
  need("#rewind-close").focus();
  expect((await key(" ")).defaultPrevented).toBe(false);
  expect(view()).toBe("year");
});

test("a click beside the buttons goes on, and the steps go anywhere", async () => {
  await open();
  await click(".rewind-words");
  expect(view()).toBe("podium");
  await click("#rewind-step-print");
  expect(view()).toBe("print");
  expect(need("#rewind-step-print").getAttribute("aria-current")).toBe("step");
  await click("#rewind-before");
  expect(view()).toBe("fact");
  await click("#rewind-card");
  expect(view()).toBe("print");
  // The button went away with the view: the focus is not lost.
  expect(document.activeElement).toBe(find(".rewind-stage"));
  expect(find("#rewind-card")).toBeNull();
});

test("the focus stays on Suivant until it becomes Partager", async () => {
  await open();
  for (let turn = 0; turn < 3; turn++) await click("#rewind-next");
  expect(document.activeElement).toBe(find("#rewind-next"));
  expect(text("#rewind-next")).toBe("Partager");
});

test("during the drawing, a key or a click ends it first; a button goes at once", async () => {
  still = false;
  await open();
  await key("ArrowRight");
  expect(view()).toBe("year");
  await key("ArrowRight");
  expect(view()).toBe("podium");
  // It was drawn once: nothing to end the next time.
  await key("ArrowLeft");
  await click(".rewind-words");
  expect(view()).toBe("podium");
  await click("#rewind-close");
  await click("#nav-rewind");
  await click("#rewind-next");
  expect(view()).toBe("podium");
});

test("another year draws itself too, and so does the card", async () => {
  still = false;
  await open();
  await key("ArrowRight");
  await chooseYear("0");
  need(".rewind-stage").focus();
  await key("ArrowRight");
  expect(view()).toBe("year");
  await click("#rewind-step-print");
  const drawing = need<HTMLCanvasElement>(".rewind-card > canvas:last-child");
  expect(drawing.hidden).toBe(false);
  await click(".rewind-last");
  expect(drawing.hidden).toBe(true);
  expect(view()).toBe("print");
});

test("with reduced motion, all is there at once", async () => {
  await open();
  expect(need(".rewind").dataset["still"]).toBe("true");
  await click("#rewind-step-print");
  expect(need(".rewind-card > canvas:last-child").hidden).toBe(true);
});

test("each view is said once, with what it shows", async () => {
  await open();
  const heard: string[] = [];
  const watch = new MutationObserver(() => heard.push(said()));
  watch.observe(need(".rewind > [role=status]"), { childList: true, characterData: true, subtree: true });
  expect(said()).toMatch(/^Étape 1 sur 4, Ton année\. 2026\. 498 h, 231 jours joués, 12 jeux\./);
  await key("ArrowRight");
  await act(() => emit("overview-changed"));
  await settle();
  await key("ArrowRight");
  await key("ArrowRight");
  watch.disconnect();
  expect(heard).toHaveLength(3);
  expect(heard[0]).toMatch(/^Étape 2 sur 4, Ton podium\. Comète Zéro, 177 h 22, 36 % de ton temps\..*Et 9 autres jeux/);
  expect(heard[1]).toMatch(/^Étape 3 sur 4, Ton anecdote\. Le /);
  expect(heard[2]).toBe("Étape 4 sur 4, Ton empreinte. La carte de 2026.");
});

test("without an anecdote there are three steps", async () => {
  play(twoDays.history);
  await open();
  expect(document.querySelectorAll(".rewind-steps button")).toHaveLength(3);
  expect(said()).toContain("Étape 1 sur 3");
  await key("ArrowRight");
  expect(text("h1")).toBe("Tes deux jeux");
  await key("ArrowRight");
  expect(view()).toBe("print");
});

test("a year is chosen among those with data, in the same view", async () => {
  await open();
  expect([...need<HTMLSelectElement>("#rewind-year").options].map(({ text }) => text)).toEqual(["2025", "2026"]);
  await click("#rewind-step-podium");
  await click("#rewind-game-0");
  await chooseYear("0");
  expect(view()).toBe("podium");
  expect(find('[aria-pressed="true"]')).toBeNull();
  expect((await key("ArrowRight")).defaultPrevented).toBe(false);
  expect(view()).toBe("podium");
  await click("#rewind-step-year");
  expect(text(".rewind-words")).toContain("Suivi depuis le 4 octobre.");
  expect(text("h1")).toBe("Ton année · 2025");
});

test("a year without an anecdote falls back on the podium", async () => {
  play([
    ...usual.history.filter(({ day }) => day >= "2026"),
    { day: "2025-11-02", game: A, minutes: 90 },
  ]);
  await open();
  await click("#rewind-step-fact");
  await chooseYear("0");
  expect(view()).toBe("podium");
  expect(text("h1")).toBe("Ton jeu");
});

test("on New Year's Day, the last year with play opens; alone, it has no list", async () => {
  play(usual.history.filter(({ day }) => day >= "2026"));
  today = "2027-01-01";
  await open();
  expect(text("h1")).toBe("Ton année · 2026");
  expect(find("#rewind-year")).toBeNull();
});

test("the figures do not move while a game goes on", async () => {
  await open();
  const before = text(".rewind-words");
  play([...history, { day: TODAY, game: B, minutes: 600 }]);
  await act(() => emit("overview-changed"));
  await settle();
  expect(text(".rewind-words")).toBe(before);
  await click("#rewind-step-podium");
  await click("#rewind-step-year");
  expect(text(".rewind-words")).toBe(before);
  expect(sent.filter((command) => command === "rewind")).toHaveLength(1);
});

test("a game says its months, and a second press lets it go", async () => {
  play([
    { day: "2026-03-02", game: A, minutes: 300 },
    { day: "2026-04-02", game: A, minutes: 300 },
    { day: "2026-05-02", game: A, minutes: 300 },
    { day: "2026-05-03", game: B, minutes: 30 },
  ]);
  await open();
  await click("#rewind-step-podium");
  expect(text(".podium-said")).toBe("Choisis un jeu pour voir quand tu y as joué.");
  await click("#rewind-game-0");
  expect(text(".podium-said")).toBe("Comète Zéro : tu y as joué de mars à mai.");
  await click("#rewind-game-1");
  expect(text(".podium-said")).toBe("Les Îles de Verre : tu y as joué en mai.");
  await click("#rewind-game-1");
  expect(text(".podium-said")).toBe("Choisis un jeu pour voir quand tu y as joué.");
});

test("the other games open in a list, that Échap closes before leaving", async () => {
  await open();
  await click("#rewind-step-podium");
  expect(text("#rewind-others")).toMatch(/^Et 9 autres jeux · 141 h 42/);
  await click("#rewind-others");
  expect(document.querySelectorAll("#rewind-tail li")).toHaveLength(9);
  await click("#rewind-tail li:last-child button");
  expect(view()).toBe("podium");
  expect(text(".podium-said")).toContain(" : tu y as joué ");
  await key("Escape");
  expect(need("#rewind-others").getAttribute("aria-expanded")).toBe("false");
  expect(document.activeElement).toBe(find("#rewind-others"));
  await key("Escape");
  expect(find(".rewind")).toBeNull();
});

/** The mouse, over a button: "move" only when it really moves, as in the browser. */
const mouse = async (name: "over" | "move" | "out", selector: string) => {
  const target = need(selector);
  await act(async () => {
    target.dispatchEvent(new MouseEvent(`pointer${name}`, { bubbles: true }));
    if (name === "move") return;
    target.dispatchEvent(new MouseEvent(name === "over" ? "pointerenter" : "pointerleave"));
  });
  await settle();
};
/** The game that the drawing was last asked to light. */
const watchLight = () => {
  const light = vi.spyOn(Scene.prototype, "light");
  return () => {
    const focus = light.mock.lastCall?.[0];
    return focus && "game" in focus ? focus.game : undefined;
  };
};

test("keyboard or mouse, the last action says which months are lit", async () => {
  const lit = watchLight();
  await open();
  await click("#rewind-step-podium");
  await mouse("over", "#rewind-game-0");
  // The page came under a mouse that did not move.
  expect(lit()).toBeUndefined();
  await mouse("move", "#rewind-game-0");
  expect(lit()).toBe(0);
  await click("#rewind-game-0");
  await click("#rewind-game-1");
  expect(text(".podium-said")).toContain(B);
  expect(lit()).toBe(1);
  await mouse("move", "#rewind-game-0");
  expect(lit()).toBe(0);
  await mouse("out", "#rewind-game-0");
  expect(lit()).toBe(1);
  // Let go by the keyboard, with the mouse still over another one.
  await mouse("move", "#rewind-game-0");
  await click("#rewind-game-1");
  expect(text(".podium-said")).toContain("Choisis un jeu");
  expect(lit()).toBeUndefined();
});

test("in the open list too, scrolling under a still mouse lights nothing", async () => {
  const lit = watchLight();
  await open();
  await click("#rewind-step-podium");
  await click("#rewind-others");
  await mouse("move", "#rewind-tail li:nth-child(2) button");
  expect(lit()).toBe(4);
  await click("#rewind-tail li:nth-child(6) button");
  expect(lit()).toBe(8);
  await mouse("out", "#rewind-tail li:nth-child(2) button");
  await mouse("over", "#rewind-tail li:nth-child(5) button");
  expect(lit()).toBe(8);
});

const ROW = "#rewind-tail li:nth-child(6) button";
/** All that can take a row from under a mouse that does not move. */
const WAYS: [string, () => Promise<unknown>][] = [
  ["Échap closes the list", () => key("Escape")],
  ["the button closes the list", () => click("#rewind-others")],
  ["the list closes and opens again", async () => {
    await click("#rewind-others");
    await click("#rewind-others");
  }],
  ["another view, and back", async () => {
    await key("ArrowRight");
    await key("ArrowLeft");
  }],
  ["the last view, and back", async () => {
    await click("#rewind-card");
    await click("#rewind-step-podium");
  }],
  ["another year", () => chooseYear("0")],
  ["another year, and back", async () => {
    await chooseYear("0");
    await chooseYear("1");
  }],
  ["another size of the window", () => act(async () => void dispatchEvent(new Event("resize")))],
  ["another window in front", () => act(async () => void dispatchEvent(new Event("blur")))],
  ["a window out of sight", () => act(async () => void document.dispatchEvent(new Event("visibilitychange")))],
  ["the Rewind closed, and back", async () => {
    await click("#rewind-close");
    await click("#nav-rewind");
    await click("#rewind-step-podium");
  }],
  ["the card shared, and back", async () => {
    await click("#rewind-card");
    await click("#rewind-next");
    await click("#back");
    await click("#rewind-step-podium");
  }],
];
test.each(WAYS.flatMap(([way, act]) => [
  { way, act, chosen: "a game of the list", first: "#rewind-tail li:nth-child(2) button" },
  { way, act, chosen: "a game of the podium", first: "#rewind-game-1" },
  { way, act, chosen: "none", first: undefined },
]))("the drawing follows the sentence: $way, chosen before: $chosen", async ({ act: go, first }) => {
  const lit = watchLight();
  await open();
  await click("#rewind-step-podium");
  await click("#rewind-others");
  if (first) await click(first);
  await mouse("move", ROW);
  expect(lit()).toBe(8);
  await go();
  expect(view()).toBe("podium");
  const list = find<HTMLSelectElement>("#rewind-year");
  const { games } = yearsOf()[Number(list?.value)] as ShareFigures;
  const game = games[lit() ?? -1];
  expect(text(".podium-said")).toMatch(game ? `${game.name} : tu y as joué ` : "Choisis un jeu pour voir");
});

test("the hidden drawing does nothing on the last view, and is right after it", async () => {
  still = false;
  const painted: unknown[] = [];
  const nothing = () => ({ addColorStop() {} });
  HTMLCanvasElement.prototype.getContext = function (this: HTMLCanvasElement) {
    const scene = this.closest<HTMLElement>(".rewind-scene");
    if (!scene) return null;
    return new Proxy({}, {
      get: (_, name) => (name === "fillRect" ? () => painted.push(scene.hidden) : nothing),
      set: () => true,
    });
  } as unknown as typeof HTMLCanvasElement.prototype.getContext;
  vi.stubGlobal("Path2D", class { moveTo() {} lineTo() {} closePath() {} });
  vi.spyOn(Element.prototype, "clientWidth", "get").mockReturnValue(700);
  vi.spyOn(Element.prototype, "clientHeight", "get").mockReturnValue(600);
  const show = vi.spyOn(Scene.prototype, "show");
  await open();
  await click("#rewind-step-fact");
  await settle(300);
  expect(painted).not.toHaveLength(0);
  for (const from of ["fact", "year"]) {
    await click(`#rewind-step-${from}`);
    // Also in the middle of what moves.
    painted.length = 0;
    show.mockClear();
    await click("#rewind-step-print");
    await chooseYear(from === "fact" ? "0" : "1");
    await settle(300);
    expect(painted).toEqual([]);
    expect(show).not.toHaveBeenCalled();
  }
  await click("#rewind-step-podium");
  expect(painted).not.toHaveLength(0);
  expect(painted).not.toContain(true);
  expect(show.mock.lastCall?.[0]).toMatchObject({ from: "2026-01-01" });
});

test("a click on the background goes on, over the whole window", async () => {
  await open();
  await click(".rewind");
  expect(view()).toBe("podium");
});

test.each([
  [[A], "1 jeu masqué ne sera pas sur l’image à partager, ni ses heures."],
  [[A, B], "2 jeux masqués ne seront pas sur l’image à partager, ni leurs heures."],
  [
    [...new Set(usual.history.map(({ game }) => game))],
    "Tous ces jeux sont masqués au partage : affiches-en un pour créer ton image.",
  ],
])("hidden games stay in the Rewind, and its end says so (%#)", async (games, line) => {
  hidden = games.map(idOf);
  await open();
  expect(text(".rewind-counts")).toContain("12 jeux");
  await click("#rewind-step-podium");
  expect(text("#rewind-game-0")).toContain(A);
  await click("#rewind-step-print");
  expect(text(".rewind-hidden")).toBe(line);
});

test("Partager opens the card of that year, and its way back the last view", async () => {
  await start();
  await click("#nav-settings");
  await click("#nav-rewind");
  await chooseYear("0");
  await click("#rewind-card");
  await click("#rewind-next");
  expect(find(".rewind")).toBeNull();
  expect(text("#back")).toBe("Rewind");
  expect(document.activeElement).toBe(find("#back"));
  expect(need("canvas").getAttribute("aria-label")).toContain("2025");
  await click("#back");
  expect(view()).toBe("print");
  expect(need<HTMLSelectElement>("#rewind-year").selectedOptions[0]?.text).toBe("2025");
  expect(document.activeElement).toBe(find("#rewind-next"));
  await key("Escape");
  expect(text("h1")).toBe("Réglages");
});

const UP_TO_DATE: Update = {
  phase: { kind: "upToDate" },
  checking: false,
  offer: null,
  postponed: false,
  cancelled: false,
  failure: null,
  outcome: null,
  automatic: true,
  waiting: false,
  lastCheckUtcMs: null,
};
const offer = { version: "9.1.0", notes: [] };
const updateTo = async (part: Partial<Update>) => {
  answers["update_state"] = () => ({ ...UP_TO_DATE, ...part });
  await act(() => emit("update-changed"));
  await settle();
};
const strip = () => find(".update-strip");
const UPDATES = /^(download|install|cancel|postpone|dismiss)_update$|^set_update_check$/;

const SAID: [string, Partial<Update>, string][] = [
  ["a new version", { phase: { kind: "available" }, offer }, "9.1.0 est disponible"],
  ["one that is ready", { phase: { kind: "ready" }, offer }, "prêt à être installé"],
  ["a download", { phase: { kind: "downloading", received: 1, total: 4 }, offer }, "Téléchargement"],
  ["a refusal", { phase: { kind: "ready" }, offer, failure: "Un jeu était ouvert." }, "Un jeu était ouvert."],
  ["the question", { phase: { kind: "idle" }, automatic: null }, "GitHub"],
  ["an update that was made", { outcome: { kind: "updated", version: "9.1.0" } }, "est à jour : version 9.1.0"],
  ["one that was not", { outcome: { kind: "notInstalled", version: "9.1.0" } }, "n’a pas été installé"],
];
test.each(SAID)("the Rewind plays without a word of %s, found again on leaving", async (_, part, words) => {
  await start();
  await updateTo(part);
  expect(text(".update-strip")).toContain(words);
  await click("#nav-rewind");
  expect(strip()).toBeNull();
  // Nor when it comes meanwhile, nor for a screen reader.
  await updateTo(part);
  const heard = () => [...document.querySelectorAll("[role=status]")].map((one) => one.textContent).join();
  for (const name of ["ArrowRight", " ", "Enter", "ArrowRight", " "]) {
    await key(name);
    expect(strip()).toBeNull();
    expect(heard()).not.toContain("Playprint 9.1.0");
  }
  expect(view()).toBe("print");
  await click(".rewind-last");
  await key("Escape");
  expect(find(".rewind")).toBeNull();
  expect(text(".update-strip")).toContain(words);
  expect(document.activeElement).toBe(find("#nav-rewind"));
  expect(sent.filter((command) => UPDATES.test(command))).toEqual([]);
});

test("a second click meant for the Rewind does not start the update that comes under it", async () => {
  await open();
  await updateTo({ phase: { kind: "ready" }, offer });
  await click("#rewind-card");
  await click("#rewind-next");
  expect(text("#back")).toBe("Rewind");
  expect(strip()?.hasAttribute("inert")).toBe(true);
  await settle(800);
  expect(strip()?.hasAttribute("inert")).toBe(false);
  await click("#update-now");
  expect(sent).toContain("install_update");
  // Back to the last view, and away again.
  await click("#back");
  expect(strip()).toBeNull();
  await click("#rewind-close");
  expect(strip()?.hasAttribute("inert")).toBe(true);
});

test("what an update refused is still said after the Rewind", async () => {
  await start();
  await updateTo({ phase: { kind: "ready" }, offer });
  answers["install_update"] = () => {
    throw "Une autre action est en cours.";
  };
  await click("#update-now");
  await click("#nav-rewind");
  await click("#rewind-close");
  expect(text(".update-strip")).toContain("Une autre action est en cours.");
});

test("without a year to play, the strip stays under the page", async () => {
  play([]);
  await open();
  await updateTo({ phase: { kind: "available" }, offer });
  expect(find(".rewind-empty")).not.toBeNull();
  expect(strip()?.hasAttribute("inert")).toBe(false);
});

test("after a restore or an erasure, the Rewind reads the data that came", async () => {
  const change = async (played: Played[]) => {
    play(played);
    await act(() => emit("overview-changed"));
    await settle();
  };
  await open();
  await chooseYear("0");
  await click("#rewind-close");
  await click("#nav-settings");
  await click("#erase-data");
  await click("#confirm-erase");
  await change([]);
  await click("#nav-rewind");
  expect(text(".rewind-empty")).toContain("Ton Rewind t’attend");
  await change([{ day: "2026-03-02", game: B, minutes: 300 }]);
  await click("#rewind-start");
  expect(text("h1")).toBe("Ton année · 2026");
  expect(text(".rewind-counts")).toContain("1 jeu");
  // Refused while the data is replaced, then asked again.
  await click("#rewind-close");
  answers["rewind"] = () => {
    throw "Une autre action sur tes données est en cours.";
  };
  await click("#nav-rewind");
  expect(text(".rewind-page")).toContain("Une autre action sur tes données est en cours.");
  delete answers["rewind"];
  await change([{ day: "2025-03-02", game: A, minutes: 90 }]);
  await click("#rewind-retry");
  expect(text("h1")).toBe("Ton année · 2025");
});

test("without any play, the page says how to get one, then offers it", async () => {
  play([]);
  await open();
  expect(find(".rewind")).toBeNull();
  expect(text(".rewind-empty")).toContain("Ton Rewind t’attend");
  play([{ day: TODAY, game: A, minutes: 47 }]);
  await act(() => emit("overview-changed"));
  await settle();
  await click("#rewind-start");
  expect(text("h1")).toBe("Ton année · 2026");
  expect(text(".rewind-counts")).toBe("1 jour joué1 jeu");
  expect(document.activeElement).toBe(find(".rewind-stage"));
});

test("hours of a year to come are said as such, until one can be shown", async () => {
  play([{ day: "2026-01-01", game: A, minutes: 90 }]);
  today = "2025-12-31";
  await open();
  expect(text(".rewind-empty")).toContain("Tes heures sont datées d’une année à venir");
  expect(text(".rewind-empty")).not.toContain("première session");
  expect(find(".rewind-empty button")).toBeNull();
  await act(() => emit("overview-changed"));
  await settle();
  expect(find(".rewind-empty button")).toBeNull();
  // Played since, at the corrected date.
  play([...history, { day: "2025-12-31", game: A, minutes: 47 }]);
  await act(() => emit("overview-changed"));
  await settle();
  expect(text(".rewind-empty h2")).toBe("Ton Rewind est prêt");
  await click("#rewind-start");
  expect(text("h1")).toBe("Ton année · 2025");
});

test("without the tracking, the page offers to activate it", async () => {
  play([]);
  overview = { ...overview, active: false, status: { kind: "inactive" } };
  await open();
  expect(text(".rewind-empty")).toContain("Active d’abord le suivi.");
  expect(find(".rewind-empty button")).not.toBeNull();
});

test("a refusal is said, and Réessayer asks again", async () => {
  answers["rewind"] = () => {
    throw "Les données locales ne sont pas accessibles (un autre programme les utilise).";
  };
  await open();
  expect(text(".rewind-page [role=alert], .rewind-page .notice")).toContain("un autre programme");
  answers = {};
  await click("#rewind-retry");
  expect(view()).toBe("year");
  expect(document.activeElement).toBe(find(".rewind-stage"));
});

test("figures that never come end in a refusal; a late answer is left out", async () => {
  let late: (value: unknown) => void = () => {};
  answers["rewind"] = () => new Promise((done) => (late = done));
  await start();
  vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout"] });
  await act(async () => need("#nav-rewind").click());
  expect(text(".rewind-coming")).toBe("Ton Rewind se prépare…");
  await act(async () => void vi.advanceTimersByTime(5000));
  vi.useRealTimers();
  await settle();
  expect(text(".rewind-page")).toContain("Les chiffres tardent à venir.");
  late(rust["rewind"]?.({}));
  await settle();
  expect(find(".rewind")).toBeNull();
});

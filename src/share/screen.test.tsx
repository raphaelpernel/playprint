// @vitest-environment jsdom
/** The share screen in the real page, over a Rust that only answers what it needs.
 *  Nothing reaches a clipboard, a window of Windows or a file. */
import { emit } from "@tauri-apps/api/event";
import { clearMocks, mockIPC, mockWindows } from "@tauri-apps/api/mocks";
import { act } from "react";
import { createRoot, type Root } from "react-dom/client";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import type { CardChoice, Overview, Period, Update } from "../api";
import { App } from "../App";
import { figuresOf } from "../preview/figures";
import { daysOf, idOf, statsOf, TODAY } from "../preview/history";
import { STATES } from "../preview/states";
import type { ShareFigures } from "./figures";

const file = vi.hoisted(() => ({ made: [] as unknown[] }));
vi.mock("./file", async (original) => ({
  ...(await original<object>()),
  cardFile: async (request: unknown) => {
    file.made.push(request);
    return { arrayBuffer: async () => new ArrayBuffer(4) };
  },
}));

const state = STATES["shareUsual"] as (typeof STATES)[string];
const A = idOf("Comète Zéro");
const B = idOf("Les Îles de Verre");
let overview: Overview;
let history: typeof state.history;
let hidden: number[];
/** The game that the reading of the card counts as in progress. */
let running: number | null;
let choice: CardChoice;
let sent: [string, Record<string, unknown>][];
/** Replaces the answer of a command. */
let answers: Record<string, (payload: Record<string, unknown>) => unknown>;
let root: Root;

const figures = (period: Period, without: number[]): ShareFigures => {
  const [from, to] = daysOf(period);
  return figuresOf(
    { from, to, unit: period.kind === "year" ? "month" : "day" },
    history.filter(({ minutes }) => minutes >= 0.5),
    history.map(({ game }) => game).filter((game) => without.includes(idOf(game))),
  );
};
const rust: typeof answers = {
  overview: () => structuredClone(overview),
  stats: ({ period }) => statsOf(history, period as Period, state.since),
  covers: () => [
    { gameId: A, cover: { width: 600, height: 900, version: 3 }, wide: null, chosen: true, damaged: false },
  ],
  settings: () => ({ theme: "light", coverDownload: false, version: "0.0.0" }),
  open_card: ({ period }) => ({
    takenUtcMs: Date.parse(`${TODAY}T21:05:00`),
    totalMs: overview.totalMs,
    running,
    games: figures(period as Period, []).games,
    hidden: [...hidden],
    choice: { ...choice },
  }),
  share_figures: ({ period, hidden }) => figures(period as Period, hidden as number[]),
  set_hidden_games: (payload) => void (hidden = payload["hidden"] as number[]),
  set_card_choice: (payload) => void (choice = payload["choice"] as CardChoice),
  "plugin:dialog|save": () => "D:\\Images\\carte.png",
  copy_image: () => "whole",
  save_image: () => "D:\\Images\\carte.png",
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
const write = async (selector: string, text: string) => {
  const input = need<HTMLInputElement>(selector);
  await act(async () => {
    Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value")?.set?.call(input, text);
    input.dispatchEvent(new InputEvent("input", { bubbles: true }));
  });
  await settle();
};
const text = (selector = "body") =>
  need(selector).textContent.replaceAll("\u00a0", " ");
const label = () => need("canvas").getAttribute("aria-label")?.replaceAll("\u00a0", " ");
const said = () => text("#share-said");
const calls = (command: string) => sent.filter(([name]) => name === command);
const lastRequest = () =>
  file.made.at(-1) as {
    figures: ShareFigures;
    nickname: string | null;
    covers: (game: number) => string[];
  };
const open = async () => {
  await act(async () => root.render(<App />));
  await settle();
  await click("#share");
};

beforeEach(() => {
  vi.stubGlobal("IS_REACT_ACT_ENVIRONMENT", true);
  vi.stubGlobal("ResizeObserver", class { observe() {} disconnect() {} });
  Element.prototype.scrollTo = function (this: Element, _x?: unknown, y?: number) {
    this.scrollTop = y ?? 0;
  } as typeof Element.prototype.scrollTo;
  // jsdom draws nothing: what is drawn is tested in `drawing.test.ts`.
  HTMLCanvasElement.prototype.getContext = () => null;
  Object.defineProperty(document, "fonts", { configurable: true, value: { load: async () => [{}] } });
  file.made.length = 0;
  overview = structuredClone(state.overview);
  history = state.history;
  hidden = [];
  running = null;
  choice = { covers: true, withNickname: true, nickname: null };
  sent = [];
  answers = {};
  mockWindows("main");
  mockIPC(
    (command, payload) => {
      const given = (payload ?? {}) as Record<string, unknown>;
      sent.push([command, given]);
      return (answers[command] ?? rust[command])?.(given) ?? null;
    },
    { shouldMockEvents: true },
  );
  (window as unknown as { __TAURI_INTERNALS__: Record<string, unknown> }).__TAURI_INTERNALS__[
    "convertFileSrc"
  ] = (path: string) => `cover:${path}`;
  root = createRoot(document.body.appendChild(document.createElement("div")));
});
afterEach(async () => {
  await act(async () => root.unmount());
  document.body.innerHTML = "";
  clearMocks();
  vi.unstubAllGlobals();
});

test("Partager opens the card of the period, and Aperçu comes back as it was", async () => {
  await act(async () => root.render(<App />));
  await settle();
  await click(".picker label:nth-of-type(3) input");
  need(".content").scrollTop = 120;
  await click("#share");
  expect(document.activeElement).toBe(find("#back"));
  expect(label()).toContain("Rewind 2026");
  expect(calls("open_card")[0]?.[1]).toMatchObject({ period: { kind: "year", year: 2026 } });
  expect(text(".nav [aria-current]")).toBe("Aperçu");
  await click("#back");
  expect(document.activeElement).toBe(find("#share"));
  expect(need(".content").scrollTop).toBe(120);
  expect(need<HTMLInputElement>(".picker label:nth-of-type(3) input").checked).toBe(true);
});

test("without any play, Partager stays reachable, says why and opens nothing", async () => {
  history = history.filter(({ day }) => day < "2026-11-20");
  await open();
  const button = need("#share");
  expect(button.getAttribute("aria-disabled")).toBe("true");
  expect(text(`#${button.getAttribute("aria-describedby")}`)).toContain("Aucune partie");
  expect(calls("open_card")).toEqual([]);
});

test("a hidden game leaves the card and its words at once, and Aperçu keeps it", async () => {
  await open();
  expect(label()).toContain("Comète Zéro");
  await click(`#shown-${A}`);
  expect(label()).not.toContain("Comète Zéro");
  expect(hidden).toEqual([A]);
  expect(text(".share-hidden")).toContain("1 jeu masqué sur toutes tes cartes");
  await click("#copy-image");
  expect(JSON.stringify(lastRequest().figures)).not.toContain("Comète Zéro");
  await click("#back");
  expect(text(".ranking")).toContain("Comète Zéro");
  await click("#share");
  expect(need<HTMLInputElement>(`#shown-${A}`).checked).toBe(false);
  await click("#show-all");
  expect(hidden).toEqual([]);
  expect(label()).toContain("Comète Zéro");
  expect(find("#show-all")).toBeNull();
  expect(document.activeElement?.closest(".share-games")).not.toBeNull();
});

test("showing all also shows the games hidden in other periods", async () => {
  hidden = [9999];
  await open();
  expect(text(".share-hidden")).toContain("1 jeu masqué");
  await click("#show-all");
  expect(hidden).toEqual([]);
});

test("all games hidden: nothing to copy or save, and the reason", async () => {
  hidden = figures({ kind: "week" }, []).games.map(({ id }) => id);
  await open();
  for (const button of ["#copy-image", "#save-image"]) {
    expect(need(button).getAttribute("aria-disabled")).toBe("true");
    expect(need(button).getAttribute("aria-describedby")).toBe("share-said");
    await click(button);
  }
  expect(said()).toContain("Affiche au moins un jeu");
  expect(file.made).toEqual([]);
  expect(calls("plugin:dialog|save")).toEqual([]);
  await click(`#shown-${A}`);
  expect(need("#copy-image").getAttribute("aria-disabled")).toBe("false");
});

test("the last choice wins, whatever the order of the answers", async () => {
  await open();
  const waiting: (() => void)[] = [];
  answers["share_figures"] = ({ period, hidden }) =>
    new Promise((done) =>
      waiting.push(() => done(figures(period as Period, hidden as number[]))),
    );
  await click(`#shown-${A}`);
  await click(`#shown-${B}`);
  waiting[1]?.();
  await settle();
  waiting[0]?.();
  await settle();
  expect(label()).not.toContain("Comète Zéro");
  expect(label()).not.toContain("Les Îles de Verre");
});

test("hiding a game during a copy drops the image and says so", async () => {
  await open();
  const held = hold("copy_image");
  await click("#copy-image");
  expect(said()).toContain("Copie en cours");
  await click(`#shown-${A}`);
  expect(calls("cancel_image")).toHaveLength(1);
  held[0]?.answer("dropped");
  await settle();
  expect(said()).toContain("rien n’a été copié");
});

test("a copy asked while the figures come is of the new card", async () => {
  await open();
  let answer: () => void = () => undefined;
  answers["share_figures"] = ({ period, hidden }) =>
    new Promise((done) => (answer = () => done(figures(period as Period, hidden as number[]))));
  await click(`#shown-${A}`);
  await click("#copy-image");
  expect(file.made).toEqual([]);
  answer();
  await settle();
  expect(lastRequest().figures.games.map(({ id }) => id)).not.toContain(A);
  expect(said()).toBe("Image copiée · Colle-la dans Discord avec Ctrl+V");
});

test("a failed copy says why and leaves the saving, which names the period only", async () => {
  await open();
  answers["copy_image"] = () => Promise.reject("Une autre application utilise le presse-papiers.");
  await click("#copy-image");
  expect(text('#share-said [role="alert"]')).toContain("Une autre application");
  await click("#save-image");
  const options = calls("plugin:dialog|save")[0]?.[1]["options"];
  expect(options).toMatchObject({ defaultPath: "Playprint 7 au 13 décembre 2026.png" });
  expect(said()).toBe("Image enregistrée · carte.png");
});

test("covers and nickname change the card at once and are kept", async () => {
  await open();
  await click("#copy-image");
  expect(lastRequest().nickname).toBe("Zoé");
  expect(lastRequest().covers(A)).toEqual([`cover:${A}-cover-3`]);
  await click("#with-covers");
  await click("#with-nickname");
  await click("#copy-image");
  expect(lastRequest().nickname).toBeNull();
  expect(lastRequest().covers(A)).toEqual([]);
  expect(choice).toEqual({ covers: false, withNickname: false, nickname: null });
  expect(find("#card-nickname")).toBeNull();
});

test("a nickname of its own, refused when too long, kept when leaving in the middle", async () => {
  await open();
  await write("#card-nickname", "Lumen");
  await write("#card-nickname", "x".repeat(31));
  expect(text("#card-nickname-error")).toContain("30 caractères");
  await click("#copy-image");
  expect(lastRequest().nickname).toBe("Lumen");
  await write("#card-nickname", "   ");
  await click("#copy-image");
  expect(lastRequest().nickname).toBeNull();
  await click("#back");
  expect(choice.nickname).toBe("");
  expect(overview.nickname).toBe("Zoé");
  // The one of Réglages again: the card follows it from now on.
  await click("#share");
  await write("#card-nickname", "Zoé");
  await click("#back");
  expect(choice.nickname).toBeNull();
});

test("a choice that cannot be kept still holds, after a refresh too", async () => {
  await open();
  answers["set_hidden_games"] = () => Promise.reject("Le disque refuse.");
  await click(`#shown-${A}`);
  expect(text(".share-side")).toContain("n’a pas pu être gardé");
  expect(need(".share-side [role=alert]").title).toBe("Le disque refuse.");
  overview = { ...overview, totalMs: overview.totalMs + 60_000 };
  await act(() => emit("overview-changed"));
  await settle();
  await click("#refresh-card");
  expect(calls("open_card")).toHaveLength(2);
  expect(label()).not.toContain("Comète Zéro");
});

test("time that goes on does not move the card, only the player does", async () => {
  await open();
  expect(text(".share-taken")).toBe("Chiffres arrêtés à 21 h 05");
  const asked = calls("share_figures").length;
  overview = { ...overview, totalMs: overview.totalMs + 2_000 };
  await act(() => emit("overview-changed"));
  await settle();
  expect(calls("share_figures")).toHaveLength(asked);
  expect(calls("open_card")).toHaveLength(1);
  await click("#refresh-card");
  expect(calls("open_card")).toHaveLength(2);
  expect(find("#refresh-card")).toBeNull();
});

test("figures that cannot be read leave no card, and can be asked again", async () => {
  answers["share_figures"] = () => Promise.reject("Données illisibles.");
  await open();
  expect(find("canvas")).toBeNull();
  expect(text(".share-see [role=alert]")).toContain("Données illisibles.");
  expect(need("#copy-image").getAttribute("aria-disabled")).toBe("true");
  delete answers["share_figures"];
  await click(".share-see .notice button");
  expect(label()).toContain("Comète Zéro");
});

test("many games are searched, without accents", async () => {
  const many = STATES["shareMany"] as typeof state;
  history = many.history;
  overview = structuredClone(many.overview);
  await act(async () => root.render(<App />));
  await settle();
  await click(".picker label:nth-of-type(3) input");
  await click("#share");
  expect(document.querySelectorAll(".share-games label")).toHaveLength(30);
  await write("#share-search", "vallee");
  const left = [...document.querySelectorAll(".share-games label")];
  expect(left.length).toBeGreaterThan(0);
  expect(left.every((one) => one.textContent.startsWith("Vallée"))).toBe(true);
  await write("#share-search", "zzz");
  expect(text(".share-games")).toContain("Aucun jeu ne correspond.");
});

/** Holds the answer of a command, for the test to give. */
const hold = (command: string) => {
  const held: { answer: (value: unknown) => void; refuse: (reason: string) => void }[] = [];
  answers[command] = () =>
    new Promise((answer, refuse) => held.push({ answer, refuse }));
  return held;
};

test.each([
  ["#copy-image", "copy_image", "whole", "C’est l’image d’avant qui a été copiée"],
  ["#save-image", "save_image", "D:\\Images\\carte.png", "L’image d’avant est dans D:\\Images\\carte.png"],
])("%s: an image that left too soon is said until the next one, whatever changes", async (button, command, done, warning) => {
  await open();
  const held = hold(command);
  await click(button);
  await click(`#shown-${A}`);
  // Nobody knows yet: neither yes nor no.
  expect(said()).not.toContain("rien n’a été");
  await click("#with-covers");
  held[0]?.answer(done);
  await settle();
  expect(said()).toContain(warning);
  await click("#with-covers");
  await click(`#shown-${B}`);
  expect(said()).toContain(warning);
  // The next one takes its place, in the clipboard or in the same file.
  answers[command] = () => done;
  await click(button);
  expect(said()).not.toContain(warning);
});

test("no answer in 10 seconds is said, and the buttons work again", async () => {
  await open();
  hold("copy_image");
  vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout"] });
  await act(async () => need("#copy-image").click());
  await act(async () => vi.advanceTimersByTimeAsync(10_100));
  vi.useRealTimers();
  expect(said()).toContain("Pas de réponse");
  expect(said()).toContain("peut-être");
  answers["copy_image"] = () => "whole";
  await click("#copy-image");
  expect(said()).toContain("Image copiée");
});

test("nothing left is only said once Rust says so", async () => {
  await open();
  const held = hold("copy_image");
  await click("#copy-image");
  await click("#with-covers");
  expect(said()).not.toContain("rien n’a été copié");
  held[0]?.answer("dropped");
  await settle();
  expect(said()).toContain("rien n’a été copié");
});

test("a cancellation that fails is tried again, then said", async () => {
  await open();
  const held = hold("copy_image");
  answers["cancel_image"] = () => Promise.reject("Pas de réponse.");
  await click("#copy-image");
  await click(`#shown-${A}`);
  expect(calls("cancel_image")).toHaveLength(2);
  expect(said()).toContain("n’a pas pu être arrêtée");
  held[0]?.answer("whole");
  await settle();
  expect(said()).toContain("C’est l’image d’avant qui a été copiée");
});

test("a clipboard that took one format is not a clean copy, nor a failure", async () => {
  await open();
  answers["copy_image"] = () => "partly";
  await click("#copy-image");
  expect(said()).toContain("Image copiée");
  expect(said()).toContain("certaines applications");
});

test("a game just hidden is nowhere, even if the new figures never come", async () => {
  await open();
  hold("share_figures");
  await click(`#shown-${A}`);
  const labels = () =>
    [...document.querySelectorAll(".share-see [aria-label]")].map((one) => one.ariaLabel);
  expect(labels().join()).not.toContain("Comète");
  await settle(80);
  // The drawings too, and the places stay.
  expect(document.querySelectorAll(".share-see canvas")).toHaveLength(0);
  expect(document.querySelectorAll(".share-see .share-card")).toHaveLength(2);
  expect(labels().join()).not.toContain("Comète");
});

test("a draft that stays after a dropped save is said", async () => {
  await open();
  const held = hold("save_image");
  await click("#save-image");
  await click("#with-covers");
  held[0]?.refuse("Un fichier provisoire est resté.");
  await settle();
  await click("#with-covers");
  expect(said()).toContain("Un fichier provisoire est resté.");
});

test("figures that never come are said, and can be asked again", async () => {
  await open();
  hold("share_figures");
  vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout"] });
  await act(async () => need(`#shown-${A}`).click());
  await act(async () => vi.advanceTimersByTimeAsync(5_100));
  vi.useRealTimers();
  expect(text(".share-see [role=alert]")).toContain("tardent");
  delete answers["share_figures"];
  await click(".share-see .notice button");
  expect(label()).not.toContain("Comète");
});

test("quick figures replace the card without an empty one in between", async () => {
  await open();
  const canvas = find("canvas");
  await click(`#shown-${A}`);
  expect(find("canvas")).toBe(canvas);
});

test("the game in progress is the one of the card", async () => {
  const live = STATES["sharePlaying"] as typeof state;
  overview = structuredClone(live.overview);
  await open();
  // It started after the reading.
  expect(text(".share-taken")).not.toContain("partie en cours");
  await click("#back");
  running = B;
  await click("#share");
  expect(text(".share-taken")).toContain("partie en cours comprise");
  await click(`#shown-${B}`);
  expect(text(".share-taken")).not.toContain("partie en cours");
});

test("the figures are asked of the last opening that worked", async () => {
  await open();
  const first = calls("open_card").at(-1)?.[1]["opening"] as number;
  overview = { ...overview, totalMs: overview.totalMs + 1 };
  await act(() => emit("overview-changed"));
  await settle();
  answers["open_card"] = () => Promise.reject("Illisible.");
  await click("#refresh-card");
  expect(calls("open_card").at(-1)?.[1]["opening"]).toBeGreaterThan(first);
  await click(`#shown-${A}`);
  expect(calls("share_figures").at(-1)?.[1]["opening"]).toBe(first);
  expect(label()).not.toContain("Comète");
});

/** What is known of a new version, on its own beside the card. */
const offered = (part: Partial<Update>): Update => ({
  phase: { kind: "available" },
  checking: false,
  offer: { version: "9.1.0", notes: [] },
  postponed: false,
  cancelled: false,
  failure: null,
  outcome: null,
  automatic: true,
  waiting: false,
  lastCheckUtcMs: null,
  ...part,
});

test("an update goes on beside the card, which keeps its choices and its image", async () => {
  let update = offered({});
  answers["update_state"] = () => structuredClone(update);
  const becomes = async (part: Partial<Update>) => {
    update = offered(part);
    await act(() => emit("update-changed"));
    await settle();
  };
  await open();
  await click(`#shown-${A}`);
  const held = hold("copy_image");
  await click("#copy-image");
  await click("#update-now");
  expect(calls("download_update")).toHaveLength(1);
  await becomes({ phase: { kind: "installing" } });
  expect(text(".update-strip")).toContain("Installation de Playprint 9.1.0");
  // Refused in the end: nothing here was lost.
  const why = "Une image est encore en train d'être copiée";
  await becomes({ phase: { kind: "ready" }, failure: why });
  expect(text(".update-strip")).toContain(why);
  expect(label()).not.toContain("Comète");
  expect(calls("open_card")).toHaveLength(1);
  expect(calls("cancel_image")).toHaveLength(0);
  held[0]?.answer("whole");
  await settle();
  expect(said()).toContain("Image copiée");
  await click("#update-now");
  expect(calls("install_update")).toHaveLength(1);
  // The card can be left and found again, the strip stays.
  await click("#back");
  expect(find(".update-strip")).not.toBeNull();
  await click("#share");
  expect(label()).not.toContain("Comète");
});

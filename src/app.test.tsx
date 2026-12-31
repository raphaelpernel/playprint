// @vitest-environment jsdom
/** The real page over a Rust that only answers what these tests need. */
import { emit } from "@tauri-apps/api/event";
import { clearMocks, mockIPC, mockWindows } from "@tauri-apps/api/mocks";
import { act } from "react";
import { createRoot, type Root } from "react-dom/client";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import type { Overview, Period } from "./api";
import { App } from "./App";
import { statsOf } from "./preview/history";
import { STATES } from "./preview/states";
import base from "./styles/base.css?raw";
import overviewCss from "./styles/overview.css?raw";

const state = STATES["waiting"] as (typeof STATES)[string];
let overview: Overview;
let history: typeof state.history;
/** What "refresh_games" does, and how many times it was asked. */
let refreshAnswer: () => Promise<void>;
let refreshes: number;
let root: Root;

const settle = () =>
  act(async () => {
    for (let turn = 0; turn < 5; turn++) await new Promise((done) => setTimeout(done, 0));
  });

const change = async (part: Partial<Overview>) => {
  overview = { ...overview, ...part };
  await act(() => emit("overview-changed"));
  await settle();
};

const find = <T extends Element = HTMLElement>(selector: string) =>
  document.querySelector<T & HTMLElement>(selector);

function need<T extends Element = HTMLElement>(selector: string) {
  const target = find<T>(selector);
  if (!target) throw new Error(`Nothing at ${selector}`);
  return target;
}

/** As a click does in Chromium: the control takes the focus first. */
const click = async (selector: string) => {
  const target = need(selector);
  await act(async () => {
    target.focus();
    target.click();
  });
  await settle();
};

const period = (place: number) => `.picker label:nth-of-type(${place}) input`;

beforeEach(async () => {
  vi.stubGlobal("IS_REACT_ACT_ENVIRONMENT", true);
  vi.stubGlobal(
    "ResizeObserver",
    class {
      observe() {}
      disconnect() {}
    },
  );
  // jsdom lays nothing out: each label is 80 wide, side by side.
  Object.defineProperties(HTMLElement.prototype, {
    offsetLeft: {
      configurable: true,
      get(this: HTMLElement) {
        return [...(this.parentElement?.querySelectorAll("label") ?? [])].indexOf(
          this as HTMLLabelElement,
        ) * 80;
      },
    },
    offsetWidth: { configurable: true, get: () => 80 },
  });
  Element.prototype.scrollTo = function (this: Element, _x?: unknown, y?: number) {
    this.scrollTop = y ?? 0;
  } as typeof Element.prototype.scrollTo;

  overview = structuredClone(state.overview);
  history = state.history;
  refreshAnswer = () => Promise.resolve();
  refreshes = 0;
  mockWindows("main");
  mockIPC(
    (command, payload) => {
      switch (command) {
        case "overview":
          return structuredClone(overview);
        case "stats":
          return statsOf(history, (payload as { period: Period }).period, state.since);
        case "refresh_games":
          refreshes++;
          return refreshAnswer();
        case "covers":
          return [];
        case "history":
          return { sessions: [], total: 0, months: [] };
      }
      return null;
    },
    { shouldMockEvents: true },
  );

  const element = document.body.appendChild(document.createElement("div"));
  root = createRoot(element);
  await act(async () => root.render(<App />));
  await settle();
});

afterEach(async () => {
  await act(async () => root.unmount());
  document.body.innerHTML = "";
  clearMocks();
  vi.unstubAllGlobals();
});

const thumb = () => find(".picker-thumb")?.style.translate;

test("the background of the period goes to the chosen label", async () => {
  expect(thumb()).toBe("0px");
  await click(period(3));
  await click(period(2));
  expect(thumb()).toBe("80px");
  expect(find(".picker-thumb")?.getAttribute("aria-hidden")).toBe("true");
});

test("it only moves by a transition, which reduced motion stops", () => {
  const rule = overviewCss.match(/\.picker-thumb \{[^}]*\}/)?.[0];
  expect(rule).toMatch(/transition:\s*translate/);
  expect(rule).not.toContain("animation");
  expect(base).toMatch(
    /prefers-reduced-motion: reduce[^@]*\*,[^{]*\{\s*transition: none !important/,
  );
});

const openStores = async () => {
  if (!find(".games-top")) await click("#nav-games");
  await click("#stores");
};
const dialog = () => find('[role="dialog"]');
const said = () => find(".games .announce, .games > [role=status]")?.textContent;

test("Actualiser closes the window at once, and the search goes on", async () => {
  await openStores();
  await click("#refresh");
  expect(dialog()).toBeNull();
  expect(refreshes).toBe(1);
  expect(document.activeElement).toBe(find("#stores"));

  await change({ detecting: true });
  expect(said()).toBe("Recherche des jeux installés…");
  // A second one is not started while it runs.
  await openStores();
  expect(find("#refresh")?.getAttribute("aria-disabled")).toBe("true");
  await click("#refresh");
  expect(refreshes).toBe(1);
  expect(dialog()).not.toBeNull();

  await change({ detecting: false });
  expect(document.body.textContent).not.toContain("Recherche des jeux installés…");
  expect(find(".games .notice")).toBeNull();
});

test("one call at a time, even before the search is told", async () => {
  refreshAnswer = () => new Promise(() => {});
  await openStores();
  await click("#refresh");
  await openStores();
  await click("#refresh");
  expect(refreshes).toBe(1);
});

test("a store that could not be read is said on the screen", async () => {
  await openStores();
  await click("#refresh");
  await change({ detecting: true });
  await change({
    detecting: false,
    sources: overview.sources.map((source) =>
      source.source === "steam" ? { ...source, state: "unreadable" } : source,
    ),
  });
  expect(find(".games .notice")?.textContent).toContain(
    "Steam : ses fichiers ne peuvent pas être lus",
  );
  await click("#nav-overview");
  await click("#nav-games");
  expect(find(".games .notice")?.textContent).toContain("Steam");
});

test("a refused search keeps its reason, across screens", async () => {
  refreshAnswer = () => Promise.reject("La recherche n’a pas pu être lancée.");
  await openStores();
  await click("#refresh");
  expect(dialog()).toBeNull();
  await click("#nav-overview");
  await click("#nav-games");
  expect(find('.games [role="alert"]')?.textContent).toContain(
    "La recherche n’a pas pu être lancée.",
  );
});

const firstRank = () => need<HTMLButtonElement>(".rank");
const named = (element: Element) =>
  document.getElementById(element.getAttribute("aria-labelledby") ?? "")?.textContent;

test("a game of the Top 3 opens its page, and Aperçu comes back as it was", async () => {
  await click(period(2));
  const rank = firstRank();
  const name = named(rank);
  const { id } = rank;
  expect(rank.tagName).toBe("BUTTON");
  need(".content").scrollTop = 120;

  await click(`#${id}`);
  expect(find("h1")?.textContent).toBe(name);
  expect(find("#back")?.textContent).toBe("Aperçu");
  expect(document.activeElement).toBe(find("#back"));

  await click("#back");
  expect(find<HTMLInputElement>(period(2))?.checked).toBe(true);
  expect(document.activeElement).toBe(find(`#${id}`));
  expect(find(".content")?.scrollTop).toBe(120);
});

test("the focus stays in Aperçu when the game left the Top 3", async () => {
  await click(`#${firstRank().id}`);
  history = [];
  await change({});
  await click("#back");
  expect(document.activeElement).toBe(find(".content"));
});

test("the menu leads to the top of Jeux from a page opened in Aperçu", async () => {
  need(".content").scrollTop = 120;
  await click(`#${firstRank().id}`);
  await click("#nav-games");
  expect(find(".games-top")).not.toBeNull();
  expect(find(".content")?.scrollTop).toBe(0);
});

test("from Jeux, the back button still says Jeux and returns there", async () => {
  await click("#nav-games");
  const card = need(".card").id;
  await click(`#${card}`);
  expect(find("#back")?.textContent).toBe("Jeux");
  await click("#back");
  expect(document.activeElement).toBe(find(`#${card}`));
});

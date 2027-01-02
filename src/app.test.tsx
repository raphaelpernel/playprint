// @vitest-environment jsdom
/** The real page over a Rust that only answers what these tests need. */
import { emit } from "@tauri-apps/api/event";
import { clearMocks, mockIPC, mockWindows } from "@tauri-apps/api/mocks";
import { act } from "react";
import { createRoot, type Root } from "react-dom/client";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import type { Overview, Period, Stats, Update } from "./api";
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
/** How "stats" answers: at once, unless a test holds or refuses it. */
let statsAnswer: (answer: () => Stats) => Stats | Promise<Stats>;
/** What replacing or erasing all the data does. */
let dataAnswer: (command: string) => unknown;
/** Every reading fails with this. */
let unreadable: string | undefined;
let update: Update;
/** The commands about updates and the first launch, as they came. */
let asked: [string, unknown][];
let root: Root;

const settle = () =>
  act(async () => {
    for (let turn = 0; turn < 5; turn++) await new Promise((done) => setTimeout(done, 0));
  });

/** Real time, for what only waits for it. */
const pass = (ms: number) =>
  act(() => new Promise<void>((done) => void setTimeout(done, ms + 20)));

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
  statsAnswer = (answer) => answer();
  dataAnswer = () => null;
  unreadable = undefined;
  asked = [];
  update = {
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
  mockWindows("main");
  mockIPC(
    (command, payload) => {
      if (unreadable && ["overview", "stats", "settings"].includes(command)) throw unreadable;
      switch (command) {
        case "overview":
          return structuredClone(overview);
        case "stats":
        {
          const { period } = payload as { period: Period };
          return statsAnswer(() => statsOf(history, period, state.since));
        }
        case "refresh_games":
          refreshes++;
          return refreshAnswer();
        case "covers":
          return [];
        case "history":
          return { sessions: [], total: 0, months: [] };
        case "settings":
          return { theme: "light", coverDownload: false, version: "0.0.0" };
        case "update_state":
          return structuredClone(update);
        case "finish_first_launch":
        case "set_update_check":
        case "check_update":
        case "download_update":
        case "cancel_update":
        case "install_update":
        case "postpone_update":
        case "dismiss_update":
          asked.push([command, payload]);
          return null;
        case "startup":
          return { on: false, blockedByWindows: false };
        case "plugin:dialog|open":
          return "D:\\Sauvegardes\\essai.playprint";
        case "inspect_backup":
          return {
            madeUtcMs: 0,
            games: 1,
            totalMs: 3_600_000,
            sessions: 1,
            lastUtcMs: 0,
            currentUnreadable: unreadable !== undefined,
          };
        case "unreadable_files":
          return "C:\\essai\\unreadable";
        case "restore_data":
        case "erase_data":
          return dataAnswer(command);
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

/** The first game of the list and the others. */
const firstGame = () => {
  const [first, ...rest] = overview.games;
  if (!first) throw new Error("No game");
  return { first, rest };
};

/** The first game of the list, made an entry whose program is a launcher's. */
const launcherEntry = async (part: Partial<Overview["games"][number]> = {}) => {
  const { first, rest } = firstGame();
  const entry = {
    ...first,
    state: "launcher" as const,
    launcher: "Battle.net",
    source: null,
    ...part,
  };
  await change({ games: [entry, ...rest], recent: [], running: null });
  await click("#nav-games");
  return entry;
};

const card = (name: string) => {
  const found = [...document.querySelectorAll<HTMLElement>(".card, .game-open")].find((one) =>
    one.textContent?.includes(name),
  );
  if (!found) throw new Error(`No card for ${name}`);
  return found;
};

test("a launcher's entry says in the list and on its page why it counts no more", async () => {
  const never = { sessions: 0, totalMs: 0, lastPlayedUtcMs: null };
  const { name, id } = await launcherEntry(never);
  expect(card(name).textContent).toContain("Manuel · launcher, non compté");
  await click(`#${card(name).id}`);
  const notice = need(".notice[data-tone=check]");
  expect(notice.textContent).toContain(
    "Battle.net est un launcher, pas un jeu. Son temps n’est plus compté. Les heures déjà comptées restent.",
  );
  expect(notice.querySelector("button")?.textContent).toBe("Ignorer ce jeu");
  expect(document.querySelector(".band")).toBeNull();

  await click(`[aria-label="Actions pour ${name}"]`);
  await click(`#change-${id}`);
  expect(need("[role=dialog], dialog").textContent).toContain(
    `Ce programme est un launcher : Playprint ne le compte pas. Choisis celui de ${name}`,
  );
});

test("an ignored launcher's entry keeps the reason, and is not said followed again", async () => {
  const { name } = await launcherEntry();
  await click(`#${card(name).id}`);
  const { first, rest } = firstGame();
  await change({ games: [{ ...first, ignored: true }, ...rest] });
  const notices = [...document.querySelectorAll(".notice")].map((one) => one.textContent);
  expect(notices.join()).toContain("Battle.net est un launcher");
  await click(".notice button");
  expect(find(".announce")?.textContent).toBe(`${name} n’est plus ignoré.`);
});

/** A click of the mouse: `detail` is its place in a double or triple click. */
const press = async (target: Element, detail: number) => {
  let allowed = true;
  await act(async () => {
    const init = { bubbles: true, cancelable: true, detail };
    allowed = target.dispatchEvent(new MouseEvent("mousedown", init));
    target.dispatchEvent(new MouseEvent("click", init));
    if (detail === 2) target.dispatchEvent(new MouseEvent("dblclick", init));
  });
  await settle();
  return allowed;
};

test.each([
  ["Actualiser", "#refresh", 1],
  ["Fermer", ".dialog-end button:first-child", 0],
])("a double click on %s closes the window and nothing under it", async (_, button, calls) => {
  await openStores();
  await press(need(button), 1);
  expect(dialog()).toBeNull();

  // The rest of the double click lands on the card that was under the window.
  expect(await press(need(".card"), 2)).toBe(false);
  await press(need(".card"), 3);
  expect(find("#back")).toBeNull();
  expect(refreshes).toBe(calls);

  // A click a moment later is a new one, and so is a key.
  await press(need(".card"), 1);
  expect(find("#back")).not.toBeNull();
  await press(need("#back"), 1);
  await openStores();
  await click(button);
  await click(".card");
  expect(find("#back")).not.toBeNull();
});

/** Holds every answer of "stats" until the test gives or refuses it. */
function holdStats() {
  const held: { give: () => void; refuse: (reason: string) => void }[] = [];
  statsAnswer = (answer) =>
    new Promise((resolve, reject) => {
      held.push({ give: () => resolve(answer()), refuse: reject });
    });
  const last = async (act_: (one: (typeof held)[number]) => void) => {
    const one = held.at(-1);
    if (!one) throw new Error("No stats asked");
    await act(async () => act_(one));
    await settle();
  };
  return {
    held,
    give: () => last((one) => one.give()),
    refuse: (reason: string) => last((one) => one.refuse(reason)),
  };
}

const total = () => find(".total")?.textContent;
const stale = () => find(".page.overview[data-stale]") !== null;
const openAndReturn = async () => {
  await click(`#${firstRank().id}`);
  await click("#back");
};

test("kept figures are drawn at once when nothing changed", async () => {
  const before = total();
  const stats = holdStats();
  const { id } = firstRank();
  need(".content").scrollTop = 120;
  await openAndReturn();
  expect(total()).toBe(before);
  expect(stale()).toBe(false);
  expect(document.activeElement).toBe(find(`#${id}`));
  expect(find(".content")?.scrollTop).toBe(120);
  await stats.give();
  expect(total()).toBe(before);
});

test.each([
  ["a session ended or deleted", () => ({ totalMs: overview.totalMs - 60_000 })],
  [
    "a game renamed or ignored",
    () => ({
      games: overview.games.map((game, place) =>
        place === 0 ? { ...game, ignored: true, name: "Nouveau Nom" } : game,
      ),
    }),
  ],
  ["the day changed", () => ({ today: "2026-12-14" })],
])("kept figures are not drawn when %s, and the way back holds", async (_, what) => {
  const { id } = firstRank();
  need(".content").scrollTop = 120;
  await click(`#${id}`);
  await change(what());
  const stats = holdStats();
  await click("#back");
  expect(total()).toBeUndefined();
  expect(find('[role="alert"], .message, .empty-period')).toBeNull();
  expect(document.activeElement).toBe(find(".content"));

  await stats.give();
  expect(total()).toBeDefined();
  expect(document.activeElement).toBe(find(`#${id}`));
  expect(find(".content")?.scrollTop).toBe(120);
});

test("kept figures go when a change is told after the return", async () => {
  const stats = holdStats();
  const { id } = firstRank();
  await openAndReturn();
  await change({ totalMs: overview.totalMs - 60_000 });
  expect(total()).toBeUndefined();
  await stats.give();
  expect(document.activeElement).toBe(find(`#${id}`));
});

test("a refused read says why, on return and on a change of period", async () => {
  await click(`#${firstRank().id}`);
  await change({ today: "2026-12-14" });
  const stats = holdStats();
  await click("#back");
  expect(find('[role="alert"]')).toBeNull();
  await stats.refuse("La base est occupée.");
  expect(find('[role="alert"]')?.textContent).toContain("La base est occupée.");
  expect(total()).toBeUndefined();
});

test("the figures of a period are never shown as those of another", async () => {
  const week = total();
  const stats = holdStats();
  await click(period(2));
  expect(stale()).toBe(true);
  expect(find<HTMLInputElement>(period(2))?.checked).toBe(true);
  expect(find('[role="alert"], .empty-period')).toBeNull();
  await stats.give();
  expect(stale()).toBe(false);
  expect(total()).not.toBe(week);

  // An answer for a period left meanwhile changes nothing.
  await click(period(3));
  await click(period(1));
  await act(async () => stats.held.at(-2)?.give());
  await settle();
  expect(stale()).toBe(true);
  await stats.give();
  expect(total()).toBe(week);
});

test("figures of a period left before its answer are not those of the new one", async () => {
  const stats = holdStats();
  await click(period(2));
  await click("#nav-games");
  await click("#nav-overview");
  expect(stale() || total() === undefined).toBe(true);
  await stats.give();
  expect(stale()).toBe(false);
});

test("a refused read of a new period does not leave the old figures", async () => {
  const stats = holdStats();
  await click(period(2));
  await stats.refuse("La base est occupée.");
  expect(total()).toBeUndefined();
  expect(find('[role="alert"]')?.textContent).toContain("La base est occupée.");
});

const chosenPeriod = () => find<HTMLInputElement>(".picker :checked")?.parentElement?.textContent;
const tab = (shiftKey = false) =>
  act(async () => {
    document.activeElement?.dispatchEvent(
      new KeyboardEvent("keydown", { key: "Tab", shiftKey, bubbles: true, cancelable: true }),
    );
  });

test("a restore shows the new data without a restart, from the first period", async () => {
  await click(period(3));
  await click("#nav-settings");
  await click("#restore-data");
  expect(dialog()?.textContent).toContain("rien n’est fusionné");
  dataAnswer = () => "C:\\copie.playprint";
  await click("#confirm-restore");
  await change({ nickname: "Zoé" });
  expect(dialog()).toBeNull();
  expect(document.body.textContent).toContain("Tes données sont restaurées.");
  expect(find(".sidebar")?.textContent).toContain("Zoé");
  await click("#nav-overview");
  expect(chosenPeriod()).toBe("7 jours");
});

test("a refused restore leaves the screen and the choices as they were", async () => {
  await click(period(2));
  await click("#nav-settings");
  await click("#restore-data");
  dataAnswer = () => Promise.reject("Le disque est plein.");
  await click("#confirm-restore");
  expect(dialog()?.textContent).toContain("Le disque est plein. Tes données sont restées");
  await click("[data-first]");
  await click("#nav-overview");
  expect(chosenPeriod()).toBe("Mois");
});

test("erasing goes back to the first launch, never from the focused button", async () => {
  let asked = 0;
  dataAnswer = () => void asked++;
  await click("#nav-settings");
  await click("#erase-data");
  expect(document.activeElement?.textContent).toBe("Annuler");
  await click("#confirm-erase");
  expect(asked).toBe(1);
  await change({ firstLaunch: "welcome", active: false, games: [], recent: [] });
  expect(find(".first")?.dataset["step"]).toBe("welcome");
  expect(dialog()).toBeNull();
});

test("Tab turns inside a dialog", async () => {
  await click("#nav-settings");
  await click("#erase-data");
  need("#confirm-erase").focus();
  await tab();
  expect(document.activeElement?.id).toBe("save-first");
  await tab(true);
  expect(document.activeElement?.id).toBe("confirm-erase");
});

const BROKEN = "Les données locales ne sont pas accessibles (le fichier est abîmé).";

test.each(["overview", "games", "settings"])(
  "a backup can replace data that cannot be read, from %s",
  async (screen) => {
    await click(`#nav-${screen}`);
    unreadable = BROKEN;
    await change({});
    await click("#recover-data");
    expect(dialog()?.textContent).toContain("Tes données actuelles ne peuvent pas être lues.");
    expect(dialog()?.textContent).toContain("gardés à part");
    expect(document.activeElement?.textContent).toBe("Annuler");
    dataAnswer = () => {
      unreadable = undefined;
      return "C:\\essai\\unreadable";
    };
    await click("#confirm-restore");
    await change({ active: false, status: { kind: "inactive" } });
    expect(dialog()).toBeNull();
    const text = need(".settings").textContent;
    expect(text).toContain("Tes données sont restaurées. Le suivi n’est pas activé.");
    expect(text).toContain("C:\\essai\\unreadable");
    expect(document.activeElement?.id).toBe("restore-data");
  },
);

test("a recovery that a file holds back does not say that nothing changed", async () => {
  unreadable = BROKEN;
  await change({});
  await click("#recover-data");
  dataAnswer = () => Promise.reject("Un fichier : la restauration n'est pas terminée.");
  await click("#confirm-restore");
  expect(dialog()?.textContent).toContain("la restauration n'est pas terminée");
  expect(dialog()?.textContent).not.toContain("restées comme avant");
});

test("the data of a newer Playprint is not offered to be replaced", async () => {
  unreadable = "Tes données viennent d'une version plus récente de Playprint. Installe-la.";
  await change({});
  expect(document.body.textContent).toContain("version plus récente");
  expect(find("#recover-data")).toBeNull();
});

const updateTo = async (part: Partial<Update>) => {
  update = { ...update, ...part };
  await act(() => emit("update-changed"));
  await settle();
};
const strip = () => find(".update-strip");
const offer = { version: "9.1.0", notes: ["Un", "Deux", "Trois"] };

test("a new version is offered under the screens, never during a game", async () => {
  expect(strip()).toBeNull();
  await updateTo({ phase: { kind: "available" }, offer });
  expect(strip()?.textContent).toContain("Playprint 9.1.0 est disponible");
  // Nothing moved the focus, nothing was asked.
  expect(document.activeElement).toBe(document.body);
  expect(asked).toEqual([]);

  await change({ running: "Comète Zéro" });
  expect(strip()).toBeNull();
  await change({ running: null });
  expect(strip()).not.toBeNull();
});

test("the download is followed, stopped, and keeps the focus close", async () => {
  await updateTo({ phase: { kind: "available" }, offer });
  await click("#update-now");
  expect(asked).toEqual([["download_update", {}]]);
  await updateTo({ phase: { kind: "downloading", received: 1, total: 4 } });
  expect(need("progress").getAttribute("aria-valuetext")).toBe("25\u00a0%");
  expect(document.activeElement).toBe(strip());

  // The end of the download takes "Annuler" away, without any click.
  await pass(700);
  need("#update-cancel").focus();
  await updateTo({ phase: { kind: "installing" } });
  expect(document.activeElement).toBe(strip());
  await updateTo({ phase: { kind: "downloading", received: 1, total: 4 } });

  await pass(700);
  await click("#update-cancel");
  await updateTo({ phase: { kind: "available" }, cancelled: true });
  expect(strip()?.textContent).toContain("Téléchargement annulé");
  await updateTo({ cancelled: false, failure: "Plus de place." });
  expect(strip()?.querySelector("[role=alert]")?.textContent).toBe("Plus de place.");

  await click("#update-later");
  await updateTo({ postponed: true, failure: null });
  expect(strip()).toBeNull();
  expect(document.activeElement).toBe(find(".content"));
  expect(asked.map(([command]) => command)).toEqual([
    "download_update",
    "cancel_update",
    "postpone_update",
  ]);
});

test.each([
  ["the strip", false],
  ["Réglages", true],
])("in %s, a double click on Mettre à jour does not cancel it", async (_, settings) => {
  await updateTo({ phase: { kind: "available" }, offer });
  if (settings) await click(".update-strip .link");
  const commands = () => asked.map(([command]) => command);
  const downloading = (received: number) =>
    updateTo({ phase: { kind: "downloading", received, total: 4 } });
  const now = need("#update-now");
  now.focus();
  await press(now, 1);
  await downloading(0);
  const cancel = need("#update-cancel");
  // Not there yet, for the mouse, the keyboard and a screen reader.
  expect(cancel.hasAttribute("inert")).toBe(true);
  expect(document.activeElement).toBe(settings ? find("#part-updates") : strip());
  // The second click, then a key.
  expect(await press(cancel, 2)).toBe(false);
  await press(cancel, 0);
  // A download that goes on does not make it wait again.
  await pass(400);
  await downloading(1);
  expect(commands()).toEqual(["download_update"]);
  await pass(350);
  expect(need("#update-cancel")).toBe(cancel);
  expect(cancel.hasAttribute("inert")).toBe(false);
  expect(cancel.textContent).toBe("Annuler");
  // The focus stays where it was, and a click now counts.
  expect(document.activeElement).toBe(settings ? find("#part-updates") : strip());
  await press(cancel, 1);
  expect(commands()).toEqual(["download_update", "cancel_update"]);
});

const cancelled = { phase: { kind: "available" }, cancelled: true };
const tooLate = { phase: { kind: "available" }, failure: "Plus de place." };
const over = { phase: { kind: "ready" } };
// The download may also fail, or be over, at the very moment of the click.
test.each([
  ["the strip", cancelled, "download_update"],
  ["Réglages", cancelled, "download_update"],
  ["the strip", tooLate, "download_update"],
  ["the strip", over, "install_update"],
] as [string, Partial<Update>, string][])(
  "in %s, a double click on Annuler starts nothing: %o",
  async (place, end, command) => {
    await updateTo({ phase: { kind: "available" }, offer });
    if (place === "Réglages") await click(".update-strip .link");
    const kept = () => (place === "Réglages" ? find("#part-updates") : strip());
    const commands = () => asked.map(([command]) => command);
    await updateTo({ phase: { kind: "downloading", received: 1, total: 4 } });
    await pass(700);
    const cancel = need("#update-cancel");
    cancel.focus();
    await press(cancel, 1);
    await updateTo(end);
    const now = need("#update-now");
    expect(now.hasAttribute("inert")).toBe(true);
    expect(document.activeElement).toBe(kept());
    // The second click, then a key.
    expect(await press(now, 2)).toBe(false);
    await press(now, 0);
    expect(commands()).toEqual(["cancel_update"]);
    // Another word from Rust does not make it wait again.
    await pass(300);
    await updateTo({});
    await pass(400);
    expect(need("#update-now")).toBe(now);
    expect(now.hasAttribute("inert")).toBe(false);
    expect(document.activeElement).toBe(kept());
    await press(now, 1);
    expect(commands()).toEqual(["cancel_update", command]);
  },
);

test("the player is told once, before anything is asked of GitHub", async () => {
  await updateTo({ automatic: null, phase: { kind: "idle" } });
  expect(strip()?.textContent).toContain("GitHub");
  await click("#update-no");
  expect(asked).toEqual([["set_update_check", { automatic: false }]]);
  await updateTo({ automatic: false });
  expect(strip()).toBeNull();
});

test("Réglages has the choice, the check and all the notes", async () => {
  await updateTo({ phase: { kind: "available" }, offer });
  await click(".update-strip .link");
  expect(document.activeElement?.id).toBe("part-updates");
  expect(strip()).toBeNull();
  expect(document.querySelectorAll(".settings .notes li")).toHaveLength(3);
  const privacy = () => need("[aria-labelledby=part-privacy]").textContent;
  expect(privacy()).toContain("Au démarrage, puis une fois par jour");

  await click("#check-update");
  const heard = [...document.querySelectorAll("[role=status]")].map((one) => one.textContent);
  expect(heard).toContain("Playprint 9.1.0 est disponible");
  await click("#update-check");
  await updateTo({ automatic: false });
  expect(privacy()).not.toContain("une fois par jour");
  expect(asked).toEqual([
    ["check_update", {}],
    ["set_update_check", { automatic: false }],
  ]);
});

test("before the tracking, Réglages says that nothing is asked yet", async () => {
  await updateTo({ phase: { kind: "available" }, offer, waiting: true });
  await click(".update-strip .link");
  const part = (id: string) => need(`[aria-labelledby=${id}]`).textContent;
  expect(part("part-updates")).toContain("Il commencera quand tu activeras le suivi");
  expect(part("part-privacy")).toContain("que si tu cliques sur «\u00a0Vérifier maintenant");
  await updateTo({ waiting: false });
  expect(part("part-updates")).not.toContain("Il commencera");
  expect(part("part-privacy")).toContain("Au démarrage, puis une fois par jour");
});

test("a version that waits lets the player look for another one", async () => {
  await updateTo({ phase: { kind: "ready" }, offer: { version: "9.1.0", notes: ["1", "2", "3"] } });
  await click(".update-strip .link");
  expect(need("#check-update").getAttribute("aria-disabled")).toBe("false");
  await click("#check-update");
  expect(asked).toEqual([["check_update", {}]]);
  await updateTo({ phase: { kind: "installing" } });
  expect(need("#check-update").getAttribute("aria-disabled")).toBe("true");
});

test("without readable data, nothing is said of the updates", async () => {
  await updateTo({ automatic: null });
  unreadable = "Illisible.";
  await change({});
  expect(strip()).toBeNull();
});

test("the first launch asks, and only its last step answers", async () => {
  await change({ active: false, firstLaunch: "games" });
  await click("#first-explore");
  await change({ firstLaunch: "background" });
  expect(need<HTMLInputElement>("#update-check").checked).toBe(true);
  await click("#update-check");
  await click("#first-next");
  const answers = asked.map(([, sent]) => (sent as { checkUpdates: unknown }).checkUpdates);
  expect(answers).toEqual([null, false]);
});

test("the licences give Playprint's first, and the long ones when asked", { timeout: 30_000 }, async () => {
  await click("#nav-settings");
  await click("#licences");
  const titles = () => [...document.querySelectorAll(".licences h3")].map((h) => h.textContent);
  expect(titles()).toEqual([
    "Playprint",
    "Inter, la police des textes",
    "Space Grotesk, la police des titres",
    "Appica Icons, les icônes",
    "Tauri Plugin Updater, les mises à jour",
    "Les autres composants",
  ]);
  const texts = need(".licences");
  expect(texts.querySelector("section")?.textContent).toContain("Copyright (c) 2026-2027 Zettael");
  expect(texts.textContent).not.toContain("Notices of what others made");

  // From the last button, Tab goes round to the texts.
  await act(async () => void need(".dialog-end button").dispatchEvent(
    new KeyboardEvent("keydown", { key: "Tab", bubbles: true, cancelable: true }),
  ));
  expect(document.activeElement).toBe(texts);

  await click("#other-licences");
  // The text may come after the click has settled, later on a busy PC. React shows it
  // when an `act` ends: wait in short ones, never inside one.
  const notices = "Notices of what others made";
  for (const end = Date.now() + 20_000; !texts.textContent?.includes(notices) && Date.now() < end; ) {
    await pass(0);
  }
  expect(texts.textContent).toContain(notices);
  expect(texts.textContent).toContain("Mozilla Public License");
  expect(find("#other-licences")).toBeNull();
  expect(document.activeElement).toBe(texts);
});

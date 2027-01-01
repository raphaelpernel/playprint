/** The real page, with invented data in place of Rust. Never in the build:
 *  only `preview.html` leads here, and only the development server serves it.
 *
 *  /preview.html?state=playing&theme=dark&screen=games&period=year&bar=off
 *  /preview.html?state=playing&screen=game&game=2&file=slow
 *  /preview.html?state=startupRefused&screen=settings
 *  /preview.html?state=shareCopied&screen=share&period=year
 *  /preview.html?state=rewindUsual&screen=rewind&view=podium
 *  /preview.html?screen=card&card=year&theme=dark&width=1600&view=card
 *  `game` is a place in the list of the state, `file` what choosing a file gives. */
import { emit } from "@tauri-apps/api/event";
import { mockIPC, mockWindows } from "@tauri-apps/api/mocks";
import {
  setTheme,
  type CardChoice,
  type GamesChoice,
  type Period,
  type Question,
  type Span,
  type StartupState,
  type Step,
  type Theme,
  type Update,
} from "../api";
import { lengthOf, LONGEST } from "../nickname";
import { version } from "../../package.json";
import { artOf, drawnAddress } from "./art";
import { CARDS } from "./cards";
import { figuresOf } from "./figures";
import { daysOf, historyOf, idOf, isLive, statsOf, TODAY } from "./history";
import { DRAWN, STATES, type DataState } from "./states";
import "./selector.css";

const address = new URLSearchParams(location.search);
const chosen = (name: string, fallback: string) => address.get(name) ?? fallback;
const state = STATES[chosen("state", "playing")] ?? STATES["playing"];
if (!state) throw new Error("No such state");
let overview = structuredClone(state.overview);
const active = overview.status;
/** A place is emptied by a deletion: the others keep their number. */
const played = [...state.history] as (typeof state.history[number] | undefined)[];
const kept = () => played.filter((one) => one !== undefined);
const drawn = state.drawn ?? DRAWN;
const own = new Set<number>();
const running = () => overview.recent.find(({ open }) => open);

type Game = (typeof overview.games)[number];
const change = (id: unknown, part: Partial<Game>) => {
  overview = {
    ...overview,
    games: overview.games.map((game) => (game.id === id ? { ...game, ...part } : game)),
  };
  changed();
};
const wait = (ms: number) => new Promise((resolve) => setTimeout(resolve, ms));

/** What `?file=` says about the file that was just chosen. */
async function checked() {
  switch (chosen("file", "found")) {
    case "slow":
      await wait(4000);
      return;
    case "unreachable":
      await wait(6000);
      throw "Le disque de ce fichier ne répond pas. S'il est sur le réseau, vérifie qu'il est allumé et connecté, puis réessaie.";
    case "missing":
      throw "Ce fichier est introuvable.";
    case "used":
      throw "Ce fichier est déjà associé à « Comète Zéro ».";
  }
}

/** Stands for the theme of the window: `theme.ts` reads and follows it. */
const windows = matchMedia("(prefers-color-scheme: dark)");
const theme = Object.assign(new EventTarget(), { matches: windows.matches });
let wanted: Theme = "system";
const applyTheme = () => {
  theme.matches = wanted === "system" ? windows.matches : wanted === "dark";
  theme.dispatchEvent(new Event("change"));
};
windows.addEventListener("change", applyTheme);
const realMatchMedia = window.matchMedia.bind(window);
window.matchMedia = (query) =>
  query.includes("prefers-color-scheme")
    ? (theme as unknown as MediaQueryList)
    : query.includes("prefers-reduced-motion") && state.rewind?.still
      ? realMatchMedia("all")
      : realMatchMedia(query);

let coverDownload = true;
let startup: StartupState = state.startup ?? "off";
const openWithWindows = (on: boolean) => {
  if (state.startupRefused) throw state.startupRefused;
  if (startup === "blocked" && on) {
    throw "Windows empêche Playprint de s'ouvrir au démarrage. Pour l'autoriser : Paramètres de Windows, Applications, Démarrage.";
  }
  if (startup !== "blocked") startup = on ? "on" : "off";
};
const keep = (choice: GamesChoice) => {
  coverDownload = choice.pictures;
  overview = {
    ...overview,
    games: overview.games.map((game) => ({
      ...game,
      ignored: choice.leftOut.includes(game.id) || (game.ignored && !choice.kept.includes(game.id)),
    })),
  };
};
const start = () => {
  overview = { ...overview, active: true, status: { kind: "waiting", suspended: null } };
};

let safetyCopy = state.data?.copy ?? null;
/** Until a backup takes its place. */
let unreadable = state.unreadable;
let aside: string | null = null;
/** The answer of the state to one of the actions on all the data. */
async function answered(action: Exclude<keyof DataState, "press" | "backup" | "copy">) {
  const answer = state?.data?.[action];
  if (answer === "slow") await new Promise(() => undefined);
  await wait(300);
  if (answer) throw answer;
}

let update: Update = {
  phase: { kind: "upToDate" },
  checking: false,
  offer: null,
  postponed: false,
  cancelled: false,
  failure: null,
  outcome: null,
  automatic: true,
  waiting: false,
  lastCheckUtcMs: Date.parse("2026-12-13T18:42:00"),
  ...state.update,
};
const updated = (part: Partial<Update>) => {
  update = { ...update, ...part };
  void emit("update-changed");
};
/** Goes as far as the state lets it: nothing is ever installed here. */
async function download() {
  const total = 4_000_000;
  updated({ failure: null, cancelled: false, phase: { kind: "downloading", received: 0, total } });
  for (let received = 0; received <= total; received += total / 40) {
    await wait(100);
    if (update.cancelled) return;
    if (state?.updateRefused && received > total / 3) {
      updated({ phase: { kind: "available" }, failure: state.updateRefused });
      return;
    }
    updated({ phase: { kind: "downloading", received, total } });
  }
  updated({ phase: { kind: "installing" } });
}
let hidden = (state.share?.hidden ?? []).map(idOf);
let cardChoice: CardChoice = {
  covers: true,
  withNickname: true,
  nickname: null,
  ...state.share?.choice,
};
/** Nothing is copied or saved: the state says what to answer. */
async function shared(action: "figures" | "copy" | "save" | "keep") {
  const answer = state?.share?.[action];
  if (answer === "slow") await new Promise(() => undefined);
  if (action === "copy" || action === "save") await wait(400);
  if (answer) throw answer;
}
/** Whether the image left, after what the player does in the meantime. */
async function left(action: "copy" | "save") {
  await shared(action);
  state?.share?.meanwhile?.forEach(press);
  await wait(200);
  return !state?.share?.dropped;
}
let isStalled = state.share?.stalled === true;
const cardOf = (period: Period, without: number[]) => {
  const [from, to] = daysOf(period);
  return figuresOf(
    { from, to, unit: period.kind === "year" ? "month" : "day", since: state.since },
    // As everywhere, under 30 seconds nothing counts.
    kept().filter(({ minutes }) => minutes >= 0.5),
    kept().map(({ game }) => game).filter((game) => without.includes(idOf(game))),
  );
};
/** One for each question, then the figures. React asks twice at once in development:
 *  both get the same answer. */
const rewindAnswers = [...(state.rewind?.answers ?? [])];
let rewindAsked = 0;
let savedAs = "";

/** Asked once the page is as the state wants it: see the end. */
let question: Question | null = null;
let questions = 0;
/** Each refusal is a new question. What the time becomes is not. */
const ask = (next: { lostMs: number } | null, isSame = false) => {
  question = next && { number: isSame ? questions : ++questions, ...next };
  void emit("closing-changed");
};

let maximized = false;
const changed = () => void emit("overview-changed");

mockWindows("main");
mockIPC(
  async (command, payload) => {
    const sent = (payload ?? {}) as Record<string, unknown>;
    switch (command) {
      case "set_theme":
        wanted = sent["theme"] as Theme;
        applyTheme();
        return;
      case "plugin:window|is_maximized":
        return maximized;
      case "plugin:window|toggle_maximize":
        maximized = !maximized;
        void emit("tauri://resize", { width: innerWidth, height: innerHeight });
        return;
    }
    if (command === "plugin:dialog|open") {
      return JSON.stringify(sent).includes("playprint")
        ? "D:\\Sauvegardes\\Sauvegarde Playprint 2026-12-06 21h05.playprint"
        : "D:\\Jeux\\Nouveau Monde\\monde.exe";
    }
    if (command === "plugin:dialog|save") {
      const { defaultPath } = sent["options"] as { defaultPath: string };
      if (state.share?.cancelled) return null;
      savedAs = `D:\\Sauvegardes\\${defaultPath}`;
      return savedAs;
    }
    if (command.startsWith("plugin:")) return null;
    if (unreadable && !["inspect_backup", "cancel_restore", "restore_data"].includes(command)) {
      throw unreadable;
    }
    switch (command) {
      case "overview":
        return structuredClone(overview);
      case "closing":
        return question;
      case "keep_open":
        ask(null);
        return;
      case "quit_anyway":
        // As long as the real one.
        await wait(3_000);
        if (!question) return;
        ask(sent["shownMs"] === 0 && state.closing?.againMs ? { lostMs: state.closing.againMs } : null);
        return;
      case "stats":
        return statsOf(kept(), sent["period"] as Period, state.since);
      case "open_card":
        return {
          takenUtcMs: Date.parse(`${TODAY}T21:05:00`),
          totalMs: overview.totalMs,
          running: running()?.gameId ?? null,
          games: cardOf(sent["period"] as Period, []).games,
          hidden,
          choice: cardChoice,
        };
      case "rewind": {
        const again = rewindAsked > 0 && performance.now() - rewindAsked > 500;
        rewindAsked = performance.now();
        if (again) rewindAnswers.shift();
        const [answer] = rewindAnswers;
        if (answer === "slow") await new Promise(() => undefined);
        if (answer) throw answer;
        const years = statsOf(kept(), { kind: "year", year: Number(TODAY.slice(0, 4)) }, state.since).years;
        return {
          today: TODAY,
          totalMs: overview.totalMs,
          // As Rust does: a year after today cannot be shown.
          years: years
            .filter((year) => year <= Number(TODAY.slice(0, 4)))
            .map((year) => cardOf({ kind: "year", year }, []))
            .filter(({ totalMs }) => totalMs > 0),
          hidden,
          choice: cardChoice,
        };
      }
      case "share_figures":
        await shared("figures");
        if (isStalled && hidden.length < (sent["hidden"] as number[]).length) {
          isStalled = false;
          await new Promise(() => undefined);
        }
        return cardOf(sent["period"] as Period, sent["hidden"] as number[]);
      case "set_hidden_games":
        await shared("keep");
        hidden = sent["hidden"] as number[];
        return;
      case "set_card_choice":
        await shared("keep");
        cardChoice = sent["choice"] as CardChoice;
        return;
      case "copy_image":
        if (!(await left("copy"))) return "dropped";
        return state.share?.partly ? "partly" : "whole";
      case "save_image":
        return (await left("save")) ? savedAs : null;
      case "cancel_image":
        return;
      case "set_paused": {
        const paused = sent["paused"] === true;
        if (paused) {
          const { recent } = overview;
          overview = { ...overview, recent: recent.map((one) => ({ ...one, open: false })) };
        }
        overview = {
          ...overview,
          paused,
          status: paused
            ? { kind: "paused" }
            : active.kind === "paused"
              ? { kind: "waiting", suspended: null }
              : active,
        };
        changed();
        return;
      }
      case "settings":
        return { theme: wanted, coverDownload, version };
      case "update_state":
        return structuredClone(update);
      case "set_update_check":
        updated({ automatic: sent["automatic"] === true });
        return;
      case "check_update":
        updated({ checking: true, failure: null, cancelled: false });
        setTimeout(() => {
          const failure = (!update.offer && state.updateRefused) || null;
          updated({
            checking: false,
            failure,
            phase: { kind: update.offer ? "available" : failure ? "idle" : "upToDate" },
            ...(!failure && { lastCheckUtcMs: Date.parse("2026-12-13T21:05:00") }),
          });
        }, 900);
        return;
      case "download_update":
        void download();
        return;
      case "cancel_update":
        updated({ phase: { kind: "available" }, cancelled: true });
        return;
      case "install_update":
        updated({ phase: { kind: "installing" }, failure: null });
        return;
      case "postpone_update":
        updated({ postponed: true, failure: null, cancelled: false });
        return;
      case "dismiss_update":
        updated({ outcome: null, failure: null });
        return;
      case "startup":
        return startup;
      case "set_startup":
        await wait(150);
        openWithWindows(sent["on"] === true);
        return;
      case "set_cover_download":
        coverDownload = sent["allowed"] === true;
        return;
      case "delete_covers":
        await wait(400);
        own.clear();
        void emit("covers-changed");
        return;
      case "set_nickname": {
        const name = String(sent["name"]).trim();
        if (state.nicknameRefused) throw state.nicknameRefused;
        if (lengthOf(name) > LONGEST) throw `${LONGEST} caractères au maximum.`;
        overview = { ...overview, nickname: name || null };
        changed();
        return;
      }
      case "save_data":
        return answered("save");
      case "inspect_backup":
        await answered("inspect");
        return {
          currentUnreadable: unreadable !== undefined || Boolean(state.data?.broken),
          ...(state.data?.backup ?? {
            madeUtcMs: Date.parse("2026-12-06T21:05:00"),
            games: 1,
            totalMs: 7_200_000,
            sessions: 2,
            lastUtcMs: Date.parse("2026-12-05T21:05:00"),
          }),
        };
      case "cancel_restore":
        return;
      case "restore_data":
        await answered("restore");
        if (unreadable) {
          unreadable = undefined;
          aside =
            "C:\\Users\\Zoé\\AppData\\Local\\Playprint\\unreadable\\2026-12-13 21h05m00";
          overview = { ...overview, active: false, status: { kind: "inactive" } };
          changed();
          return aside;
        }
        safetyCopy =
          "C:\\Users\\Zoé\\AppData\\Local\\Playprint\\copies\\Avant restauration 2026-12-13 21h05m00.playprint";
        changed();
        return safetyCopy;
      case "safety_copy":
        return safetyCopy;
      case "unreadable_files":
        return aside;
      case "erase_data":
        await answered("erase");
        overview = {
          ...overview,
          status: { kind: "inactive" },
          active: false,
          firstLaunch: "welcome",
          nickname: null,
          paused: false,
          totalMs: 0,
          games: [],
          recent: [],
        };
        played.length = 0;
        safetyCopy = null;
        aside = null;
        changed();
        return;
      case "activate":
        start();
        changed();
        return;
      case "first_launch_step":
        overview = { ...overview, firstLaunch: sent["step"] as Step };
        changed();
        return;
      case "first_launch_games":
        keep(sent["choice"] as GamesChoice);
        overview = { ...overview, firstLaunch: "background" };
        changed();
        return;
      case "finish_first_launch":
        if (typeof sent["openWithWindows"] === "boolean" && sent["openWithWindows"] !== (startup === "on")) {
          openWithWindows(sent["openWithWindows"]);
        }
        if (sent["choice"]) keep(sent["choice"] as GamesChoice);
        if (sent["activate"] === true) start();
        overview = { ...overview, firstLaunch: null };
        update = { ...update, automatic: sent["checkUpdates"] as boolean | null };
        void emit("update-changed");
        changed();
        return;
      case "set_ignored":
        change(sent["game"], { ignored: sent["ignored"] === true });
        return;
      case "rename_game":
        if (!String(sent["name"]).trim()) throw "Donne un nom à ce jeu.";
        change(sent["game"], { name: String(sent["name"]).trim() });
        return;
      case "history": {
        const live = running()?.game;
        return historyOf(
          played.map((one) => (one && live && isLive(one, live) ? undefined : one)),
          Number(sent["game"]),
          sent["span"] as Span,
          Number(sent["offset"]),
          Number(sent["limit"]),
        );
      }
      case "delete_session": {
        const id = Number(sent["session"]);
        const one = played[id];
        if (!one) throw "Cette session n'existe plus.";
        played[id] = undefined;
        overview = { ...overview, recent: overview.recent.filter((row) => row.id !== id) };
        const game = overview.games.find((game) => game.id === idOf(one.game));
        if (game && one.minutes >= 0.5) {
          change(game.id, {
            sessions: game.sessions - 1,
            totalMs: game.totalMs - one.minutes * 60_000,
          });
        } else changed();
        return;
      }
      case "covers":
        return artOf(overview.games, state.overview.games, drawn, own);
      case "set_cover":
        await checked();
        own.add(Number(sent["game"]));
        void emit("covers-changed");
        return;
      case "remove_cover":
        own.delete(Number(sent["game"]));
        void emit("covers-changed");
        return;
      case "check_file":
        return checked();
      case "change_file":
        change(sent["game"], { path: String(sent["path"]), state: "ready" });
        return;
      case "choose_game_file":
        change(sent["game"], { state: "ready" });
        return;
      case "refresh_games":
        if (state.refreshRefused) throw state.refreshRefused;
        overview = { ...overview, detecting: true };
        changed();
        setTimeout(() => {
          overview = {
            ...overview,
            detecting: false,
            sources: state.refreshed ?? overview.sources,
          };
          changed();
        }, 1500);
        return;
      case "game_files":
        return ["jeu_dx11.exe", "jeu_dx12.exe"];
      case "open_windows":
        return {
          windows: [
            { title: "Lune Rousse", path: "D:\\Jeux\\Lune Rousse\\lune.exe", helper: false },
            { title: "Boutique", path: "D:\\Boutique\\boutique.exe", helper: true },
          ],
          refused: 1,
        };
      case "add_game": {
        const name = String(sent["name"]).trim();
        if (chosen("file", "found") === "used") await checked();
        overview = {
          ...overview,
          games: [
            ...overview.games,
            {
              id: idOf(name),
              name,
              path: String(sent["path"]),
              ignored: false,
              totalMs: 0,
              sessions: 0,
              lastPlayedUtcMs: null,
              source: null,
              sourceId: null,
              state: "ready",
            },
          ],
        };
        changed();
        return false;
      }
    }
    return null;
  },
  { shouldMockEvents: true },
);

const internals = (window as unknown as {
  __TAURI_INTERNALS__: { convertFileSrc?: (path: string) => string };
}).__TAURI_INTERNALS__;
internals.convertFileSrc = (asked) => drawnAddress(asked, state.overview.games, drawn);

/** Rust tells each second of the session, only while the game is played. */
let second = 0;
setInterval(() => {
  const session = running();
  if (!session || overview.status.kind !== "inGame") return;
  second += 1000;
  void emit("session-time", {
    gameId: session.gameId,
    durationMs: session.durationMs + second,
  });
}, 1000);

await setTheme(chosen("theme", "system") as Theme);
const screen = chosen("screen", "overview");
if (screen === "card") {
  // The drawing alone, on its own page.
  await import("../styles/tokens.css");
  await import("../styles/base.css");
  const { showCard } = await import("./card");
  showCard(chosen("card", "year"), chosen("width", "1600"), chosen("view", "card"), theme);
} else await import("../main");

/** Once the page has drawn what it needs. */
function press(selector: string) {
  const target = document.querySelector<HTMLElement>(selector);
  if (target) target.click();
  else requestAnimationFrame(() => press(selector));
}
if (screen === "card") {
  // Nothing to open.
} else if (screen === "settings") press("#nav-settings");
else if (screen === "rewind") {
  press("#nav-rewind");
  const view = address.get("view");
  if (view) press(`#rewind-step-${view}`);
} else if (screen !== "overview" && screen !== "share") press("#nav-games");
if (screen === "game") {
  const place = address.get("game");
  const game =
    place === null
      ? (overview.games.find(({ id }) => id === running()?.gameId) ?? overview.games[0])
      : overview.games[Number(place)];
  if (game?.ignored) press("#ignored-fold");
  if (game) press(`#game-${game.id}`);
}
if (screen === "settings" && state.licences) {
  press("#licences");
  if (state.licences === "all") press("#other-licences");
}
if (state.data && (screen === "settings" || state.unreadable)) {
  const { press: buttons } = state.data;
  const until = async (selector: string) => {
    for (;;) {
      const button = document.querySelector<HTMLElement>(selector);
      if (button && button.getAttribute("aria-disabled") !== "true") return button;
      await wait(20);
    }
  };
  await until(state.unreadable ? "#recover-data" : "#save-data");
  document.querySelector("#part-data")?.scrollIntoView({ block: "center" });
  for (const selector of buttons) {
    const button = await until(selector);
    button.focus();
    button.click();
  }
}
if (screen === "settings" && address.get("state")?.startsWith("update")) {
  const show = () => {
    const part = document.querySelector("#part-updates");
    if (part) part.scrollIntoView({ block: "start" });
    else requestAnimationFrame(show);
  };
  show();
}
const period = ["week", "month", "year"].indexOf(chosen("period", "week"));
if (period > 0 && screen !== "card") press(`.picker label:nth-of-type(${period + 1}) input`);
if (screen === "share") {
  // The figures of the period first: the button waits for them.
  while (document.querySelector("[data-stale]")) await wait(20);
  press("#share");
  // The covers come first, as for a player who looks at the card.
  if (state.share?.press) await wait(600);
  state.share?.press?.forEach(press);
  const name = document.querySelector<HTMLInputElement>("#card-nickname");
  if (name && state.share?.nickname) {
    // As a key would: React looks at what the element itself was given.
    Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value")?.set?.call(
      name,
      state.share.nickname,
    );
    name.dispatchEvent(new Event("input", { bubbles: true }));
  }
}

if (state.closing && screen !== "card") {
  const { lostMs, savedAfterMs } = state.closing;
  // Over what was pressed above.
  await wait(100);
  ask({ lostMs });
  if (savedAfterMs) setTimeout(() => question && ask({ lostMs: 0 }, true), savedAfterMs);
}

if (chosen("bar", "on") !== "off") addSelector();

function addSelector() {
  const bar = document.createElement("form");
  bar.className = "preview-selector";
  const add = (name: string, options: [string, string][], fallback: string) => {
    const select = document.createElement("select");
    select.name = name;
    select.ariaLabel = name;
    for (const [value, text] of options) select.add(new Option(text, value));
    select.value = chosen(name, fallback);
    bar.append(select);
  };
  if (screen === "card") {
    add("card", Object.entries(CARDS).map(([key, { name }]) => [key, name]), "year");
    add("width", [["1600", "1600 px"], ["400", "400 px"], ["both", "Les deux"]], "1600");
    add("view", [["card", "Carte"], ["motion", "Mouvement"], ["rewind", "Coût du Rewind"], ["file", "Fichier"]], "card");
  } else add("state", Object.entries(STATES).map(([key, { name }]) => [key, name]), "playing");
  add("theme", [["system", "Système"], ["light", "Clair"], ["dark", "Sombre"]], "system");
  add("screen", [["overview", "Aperçu"], ["games", "Jeux"], ["game", "Fiche"], ["settings", "Réglages"], ["share", "Partage"], ["rewind", "Rewind"], ["card", "Carte"]], "overview");
  if (screen === "rewind") {
    add("view", [["year", "Ton année"], ["podium", "Ton podium"], ["fact", "Ton anecdote"], ["print", "Ton empreinte"]], "year");
  } else if (screen !== "card") add(
    "file",
    [
      ["found", "Fichier trouvé"],
      ["slow", "Fichier lent"],
      ["unreachable", "Disque muet"],
      ["missing", "Fichier absent"],
      ["used", "Fichier déjà pris"],
    ],
    "found",
  );
  bar.addEventListener("change", (event) => {
    const select = event.target as HTMLSelectElement;
    address.set(select.name, select.value);
    if (select.name === "theme") {
      history.replaceState(null, "", `?${address}`);
      void setTheme(select.value as Theme);
    } else {
      location.search = String(address);
    }
  });
  document.body.append(bar);
}

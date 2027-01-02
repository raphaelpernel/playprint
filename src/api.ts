import { convertFileSrc, invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { open, save } from "@tauri-apps/plugin-dialog";
import type { Copied } from "./share/maker";
import type { RankedGame, ShareFigures } from "./share/figures";

export type Status =
  | { kind: "inactive" }
  | { kind: "waiting"; suspended: string | null }
  | { kind: "inGame"; game: string }
  | { kind: "paused" }
  | { kind: "locked" }
  | { kind: "asleep" }
  | { kind: "unidentified" }
  | { kind: "error"; message: string };

export interface Game {
  id: number;
  name: string;
  path: string;
  ignored: boolean;
  totalMs: number;
  sessions: number;
  /** End of the last session that counts. */
  lastPlayedUtcMs: number | null;
  /** Store that has this game; null if it was only added by hand. */
  source: SourceRow["source"] | null;
  sourceId: string | null;
  state: "ready" | "confirm" | "shared" | "uninstalled" | "launcher";
  /** Whose program its file is, when `state` is "launcher". */
  launcher?: string | null;
}

export interface SourceRow {
  source: "steam" | "epic" | "battlenet";
  state: "ready" | "missing" | "partial" | "unreadable" | "unsaved";
  found: number;
  unread: number;
  /** Places on the network, which were not opened. */
  network: number;
}

export interface OpenWindow {
  title: string;
  path: string;
  helper: boolean;
}

export interface OpenWindows {
  windows: OpenWindow[];
  refused: number;
}

export interface Overview {
  status: Status;
  /** The local day, as "2026-12-31". */
  today: string;
  /** The player agreed to the tracking. Nothing is looked at before. */
  active: boolean;
  /** The step to show, null once the first launch is over. */
  firstLaunch: Step | null;
  nickname: string | null;
  paused: boolean;
  /** A game that is open, even behind other windows. */
  running: string | null;
  deniedUtcMs: number | null;
  totalMs: number;
  games: Game[];
  sources: SourceRow[];
  detecting: boolean;
  recent: {
    id: number;
    gameId: number;
    game: string;
    startUtcMs: number;
    endUtcMs: number;
    durationMs: number;
    open: boolean;
    counted: boolean;
  }[];
}

export type Period =
  | { kind: "week" }
  | { kind: "month" }
  | { kind: "year"; year: number };

/** What Aperçu shows. Dates are local days, as "2026-12-31". */
export interface Stats {
  from: string;
  to: string;
  /** Set when the tracking started after `from`. */
  trackingSince: string | null;
  years: number[];
  totalMs: number;
  sessions: number;
  games: number;
  averageMs: number;
  /** Three at most, the most played first. */
  top: {
    id: number;
    name: string;
    durationMs: number;
    sessions: number;
    percent: number;
  }[];
  /** The games after the top 3. */
  others: { games: number; durationMs: number; percent: number } | null;
  unit: "day" | "month";
  /** `parts` follows the order of `top`, then `others`. */
  bars: { start: string; totalMs: number; parts: number[] }[];
  everPlayed: boolean;
}

/** Which finished sessions a history lists. */
export type Span = { kind: "all" } | Period;

export interface Session {
  id: number;
  startUtcMs: number;
  endUtcMs: number;
  durationMs: number;
  /** False under 30 seconds. */
  counted: boolean;
  /** What lies between two of them was not counted. */
  segments: { startUtcMs: number; endUtcMs: number; durationMs: number }[];
}

export interface History {
  total: number;
  uncounted: number;
  /** Of the first row: it moves back when a page no longer exists. */
  offset: number;
  /** The last one first. */
  years: number[];
  rows: Session[];
}

export interface Picture {
  width: number;
  height: number;
  version: number;
}

/** The pictures of a game. A game without any has no row. */
export interface Art {
  gameId: number;
  cover: Picture | null;
  /** Without a printed title, Steam only. */
  wide: Picture | null;
  /** The cover is the player's own. */
  chosen: boolean;
  /** The player's own image was damaged since. */
  damaged: boolean;
}

export type Theme = "system" | "light" | "dark";

export type Step = "welcome" | "games" | "background";

/** What the games step says about the games it showed. */
export interface GamesChoice {
  kept: number[];
  leftOut: number[];
  /** Missing pictures may be asked of Steam. */
  pictures: boolean;
}

export interface Settings {
  theme: Theme;
  coverDownload: boolean;
  version: string;
}

/** What a backup holds, counted as on the screens. */
export interface Summary {
  madeUtcMs: number;
  /** Those with a session that counts. */
  games: number;
  totalMs: number;
  sessions: number;
  lastUtcMs: number | null;
}

export interface Inspected extends Summary {
  /** What is there now cannot be read: its files will be moved aside. */
  currentUnreadable: boolean;
}

/** What there is to know about new versions. */
export interface Update {
  phase:
    | { kind: "idle" | "upToDate" | "available" | "ready" | "installing" }
    | { kind: "downloading"; received: number; total: number | null };
  /** The player asked, and waits for the answer. */
  checking: boolean;
  offer: { version: string; notes: string[] } | null;
  /** "Plus tard" was said about this version. */
  postponed: boolean;
  cancelled: boolean;
  failure: string | null;
  /** What became of the last setup, until the player closes it. */
  outcome: { kind: "updated" | "notInstalled"; version: string } | null;
  /** Whether Playprint asks by itself, null until the player was told. */
  automatic: boolean | null;
  /** Allowed to, but not before the tracking is activated or a first click. */
  waiting: boolean;
  /** The last time GitHub answered. */
  lastCheckUtcMs: number | null;
}

/** What Windows does when the session opens. Blocked: turned off in Windows'
 *  own settings, which Playprint does not override. */
export type StartupState = "on" | "off" | "blocked";

/** What the player chose for all the cards of this PC. */
export interface CardChoice {
  covers: boolean;
  withNickname: boolean;
  /** Null follows the nickname of Réglages, empty is none. */
  nickname: string | null;
}

/** A card that opens. Rust keeps what it read: the figures do not move until the
 *  next `openCard`. */
export interface OpenCard {
  takenUtcMs: number;
  /** Of every period, as in `Overview`: another one means newer time. */
  totalMs: number;
  /** The game that was being played, if its session is counted here. */
  running: number | null;
  /** All those of the period, hidden or not. */
  games: RankedGame[];
  /** Those of other periods too. */
  hidden: number[];
  choice: CardChoice;
}

/** Read once: nothing in it moves while the player watches. */
export interface Rewind {
  /** The local day of the reading. */
  today: string;
  /** All that counts, also in a year after today, which cannot be shown: the clock of
   *  Windows went back. */
  totalMs: number;
  /** The years with some play, oldest first, with every game that counts. */
  years: ShareFigures[];
  /** What the shared card leaves out, of any period. */
  hidden: number[];
  choice: CardChoice;
}

export const readOverview = () => invoke<Overview>("overview");

export const readStats = (period: Period) => invoke<Stats>("stats", { period });

export const activate = () => invoke("activate");

export const goToStep = (step: Step) => invoke("first_launch_step", { step });

export const keepGames = (choice: GamesChoice) =>
  invoke("first_launch_games", { choice });

/** What is null was not answered: its step was not reached. */
export const finishFirstLaunch = (
  activate: boolean,
  openWithWindows: boolean | null,
  choice: GamesChoice | null,
  checkUpdates: boolean | null,
) =>
  invoke("finish_first_launch", { activate, openWithWindows, choice, checkUpdates });

export const readSettings = () => invoke<Settings>("settings");

export const setCoverDownload = (allowed: boolean) =>
  invoke("set_cover_download", { allowed });

export const deleteCovers = () => invoke("delete_covers");

/** Answers once the file was written and read back. */
export const saveData = (path: string) => invoke<Summary>("save_data", { path });

/** Checks a file entirely. Rust keeps what it read until `restoreData` or
 *  `cancelRestore`: nothing changes before. */
export const inspectBackup = (path: string) =>
  invoke<Inspected>("inspect_backup", { path });

export const cancelRestore = () => invoke("cancel_restore");

/** Replaces everything. Answers where the earlier data was copied. */
export const restoreData = () => invoke<string>("restore_data");

/** The copy made before the last restore. */
export const readSafetyCopy = () => invoke<string | null>("safety_copy");

/** Where the last files that could not be read were moved. */
export const readUnreadableFiles = () => invoke<string | null>("unreadable_files");

export const eraseData = () => invoke("erase_data");

export const readStartup = () => invoke<StartupState>("startup");

/** Fails unless Windows now does what was asked. */
export const setStartup = (on: boolean) => invoke("set_startup", { on });

/** What the player has to decide before Playprint closes. */
export interface Question {
  /** Another one each time that Playprint asks. */
  number: number;
  /** The play time that closing now would lose, zero once all is written. */
  lostMs: number;
}

export const readClosing = () => invoke<Question | null>("closing");
export const keepOpen = () => invoke("keep_open");
/** Tries once more to write everything. `shownMs` is the loss that the player read in
 *  that question: a larger one is asked again, and zero accepts none. */
export const quitAnyway = (number: number, shownMs: number) =>
  invoke("quit_anyway", { number, shownMs });

export const readUpdate = () => invoke<Update>("update_state");

export const setUpdateCheck = (automatic: boolean) =>
  invoke("set_update_check", { automatic });

/** These answer at once: what comes of them is in `readUpdate`. */
export const checkUpdate = () => invoke("check_update");
export const downloadUpdate = () => invoke("download_update");
export const cancelUpdate = () => invoke("cancel_update");
export const installUpdate = () => invoke("install_update");
export const postponeUpdate = () => invoke("postpone_update");
export const dismissUpdate = () => invoke("dismiss_update");

export const setNickname = (name: string) => invoke("set_nickname", { name });

/** Rust keeps the choice. */
export const setTheme = (theme: Theme) => invoke("set_theme", { theme });

/** Refuses a file that is not there, or whose drive does not answer. */
export const checkFile = (path: string) => invoke("check_file", { path });

/** True if the file answers for a game that was already detected. */
export const addGame = (name: string, path: string) =>
  invoke<boolean>("add_game", { name, path });

export const refreshGames = () => invoke("refresh_games");

export const readGameFiles = (game: number) =>
  invoke<string[]>("game_files", { game });

export const chooseGameFile = (game: number, file: string) =>
  invoke("choose_game_file", { game, file });

export const readOpenWindows = () => invoke<OpenWindows>("open_windows");

export const changeFile = (game: number, path: string) =>
  invoke("change_file", { game, path });

export const setIgnored = (game: number, ignored: boolean) =>
  invoke("set_ignored", { game, ignored });

export const renameGame = (game: number, name: string) =>
  invoke("rename_game", { game, name });

export const readHistory = (
  game: number,
  span: Span,
  offset: number,
  limit: number,
) => invoke<History>("history", { game, span, offset, limit });

export const deleteSession = (session: number) =>
  invoke("delete_session", { session });

export const readCovers = () => invoke<Art[]>("covers");

export const setCover = (game: number, path: string) =>
  invoke("set_cover", { game, path });

export const removeCover = (game: number) => invoke("remove_cover", { game });

/** A number, a word and a version: Rust reads nothing else in it. */
export const pictureAddress = (
  game: number,
  kind: "cover" | "wide",
  { version }: Picture,
) => convertFileSrc(`${game}-${kind}-${version}`, "cover");

export const readRewind = () => invoke<Rewind>("rewind");

/** `opening` is its number, above the one of the opening before. */
export const openCard = (opening: number, period: Period) =>
  invoke<OpenCard>("open_card", { opening, period });

/** Of the card of that opening, without the games in `hidden`. */
export const readShareFigures = (opening: number, period: Period, hidden: number[]) =>
  invoke<ShareFigures>("share_figures", { opening, period, hidden });

export const setHiddenGames = (hidden: number[]) =>
  invoke("set_hidden_games", { hidden });

export const setCardChoice = (choice: CardChoice) =>
  invoke("set_card_choice", { choice });

/** `image` is its number, above the one of the image before. */
export const copyImage = (image: number, png: Uint8Array) =>
  invoke<Copied>("copy_image", png, { headers: { image: String(image) } });

/** Answers with the file that was written, or null if the image was dropped. */
export const saveImage = (image: number, path: string, png: Uint8Array) =>
  invoke<string | null>("save_image", png, {
    // A header only takes plain letters.
    headers: { image: String(image), path: encodeURIComponent(path) },
  });

/** The images up to this number must not be copied nor saved any more. */
export const cancelImage = (image: number) => invoke("cancel_image", { image });

export const setPaused = (paused: boolean) => invoke("set_paused", { paused });

/** Rust calls after each observation or change, only while the window is shown. */
export const onOverviewChanged = (callback: () => void) =>
  listen("overview-changed", callback);

/** The time counted for the running session, each time its second changes. */
export const onSessionTime = (
  callback: (now: { gameId: number; durationMs: number }) => void,
) =>
  listen<{ gameId: number; durationMs: number }>("session-time", (event) =>
    callback(event.payload),
  );

export const onCoversChanged = (callback: () => void) =>
  listen("covers-changed", callback);

export const onClosingChanged = (callback: () => void) =>
  listen("closing-changed", callback);

export const onUpdateChanged = (callback: () => void) =>
  listen("update-changed", callback);

/** The mouse is on the maximise button: Windows sees it instead of the page. */
export const onMaximizeHovered = (callback: (hovered: boolean) => void) =>
  listen<boolean>("maximize-hovered", (event) => callback(event.payload));

export const appWindow = getCurrentWindow;

export const chooseExe = () =>
  open({
    title: "Choisir le fichier .exe du jeu",
    filters: [{ name: "Programme Windows", extensions: ["exe"] }],
  });

export const chooseImage = () =>
  open({
    title: "Choisir l’image du jeu",
    filters: [{ name: "Image", extensions: ["jpg", "jpeg", "png", "webp"] }],
  });

const BACKUP = [{ name: "Sauvegarde Playprint", extensions: ["playprint"] }];

export const chooseBackupPlace = (name: string) =>
  save({ title: "Sauvegarder tes données", defaultPath: name, filters: BACKUP });

export const chooseBackup = () =>
  open({ title: "Choisir une sauvegarde", filters: BACKUP });

export const chooseImagePlace = (name: string) =>
  save({
    title: "Enregistrer l’image",
    defaultPath: name,
    filters: [{ name: "Image PNG", extensions: ["png"] }],
  });

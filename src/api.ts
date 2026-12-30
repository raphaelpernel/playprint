import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { open } from "@tauri-apps/plugin-dialog";

export type Status =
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
  /** Store that has this game; null if it was only added by hand. */
  source: SourceRow["source"] | null;
  sourceId: string | null;
  state: "ready" | "confirm" | "shared" | "uninstalled";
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
  paused: boolean;
  deniedUtcMs: number | null;
  totalMs: number;
  games: Game[];
  sources: SourceRow[];
  detecting: boolean;
  recent: {
    id: number;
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

export type Theme = "system" | "light" | "dark";

export const readOverview = () => invoke<Overview>("overview");

export const readStats = (period: Period) => invoke<Stats>("stats", { period });

/** For the settings screen, which comes later. Rust keeps the choice. */
export const setTheme = (theme: Theme) => invoke("set_theme", { theme });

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

export const setPaused = (paused: boolean) => invoke("set_paused", { paused });

/** Rust calls after each observation or change, only while the window is shown. */
export const onOverviewChanged = (callback: () => void) =>
  listen("overview-changed", callback);

/** The mouse is on the maximise button: Windows sees it instead of the page. */
export const onMaximizeHovered = (callback: (hovered: boolean) => void) =>
  listen<boolean>("maximize-hovered", (event) => callback(event.payload));

export const appWindow = getCurrentWindow;

export const chooseExe = () =>
  open({
    title: "Choisir le fichier .exe du jeu",
    filters: [{ name: "Programme Windows", extensions: ["exe"] }],
  });

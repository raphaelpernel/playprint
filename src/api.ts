import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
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

export const readOverview = () => invoke<Overview>("overview");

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

export const copyTestImage = (png: Uint8Array) =>
  invoke("copy_test_image", png);

/** Rust calls after each observation or change, only while the window is shown. */
export const onOverviewChanged = (callback: () => void) =>
  listen("overview-changed", callback);

export const chooseExe = () =>
  open({
    title: "Choisir le fichier .exe du jeu",
    filters: [{ name: "Programme Windows", extensions: ["exe"] }],
  });

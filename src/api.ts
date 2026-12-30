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
}

export interface Overview {
  status: Status;
  paused: boolean;
  deniedUtcMs: number | null;
  totalMs: number;
  games: Game[];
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

export const addGame = (name: string, path: string) =>
  invoke("add_game", { name, path });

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

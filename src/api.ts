import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { open } from "@tauri-apps/plugin-dialog";

export type Status =
  | { kind: "waiting"; suspended: string | null }
  | { kind: "inGame"; game: string }
  | { kind: "error"; message: string };

export interface Overview {
  status: Status;
  deniedUtcMs: number | null;
  totalMs: number;
  games: {
    id: number;
    name: string;
    path: string;
    totalMs: number;
    sessions: number;
  }[];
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

export const copyTestImage = (png: Uint8Array) =>
  invoke("copy_test_image", png);

/** Rust calls after each observation, only while the window is shown. */
export const onOverviewChanged = (callback: () => void) =>
  listen("overview-changed", callback);

export const chooseExe = () =>
  open({
    title: "Choisir le fichier .exe du jeu",
    filters: [{ name: "Programme Windows", extensions: ["exe"] }],
  });

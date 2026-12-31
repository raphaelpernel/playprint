import { expect, test } from "vitest";
import vault from "../../crates/playprint-core/src/vault/mod.rs?raw";
import type { Overview } from "../api";
import { overviewOf } from "../preview/history";
import { backupName, heldNow, heldText, lossText, UNFINISHED } from "./dataText";

const HOUR = 3_600_000;
const held = (totalMs: number, sessions: number) => ({
  totalMs,
  sessions,
  games: 3,
  lastUtcMs: null,
});

test("a backup is named after its date, in a name Windows accepts", () => {
  const name = backupName(new Date(2026, 0, 2, 9, 5));
  expect(name).toBe("Sauvegarde Playprint 2026-01-02 09h05.playprint");
  expect(name).not.toMatch(/[<>:"/\\|?*]/);
});

test("what is there now is counted like a backup", () => {
  const played = [
    { day: "2026-12-12", game: "Lune Rousse", minutes: 90, sessions: 1 },
    { day: "2026-12-13", game: "Lune Rousse", minutes: 30, sessions: 1 },
    { day: "2026-12-13", game: "Vieux Donjon", minutes: 60, sessions: 1 },
    { day: "2026-12-13", game: "Jamais lancé", minutes: 0, sessions: 0 },
  ];
  const overview: Overview = overviewOf(played, undefined, {});
  const now = heldNow(overview);
  expect(now).toMatchObject({ games: 2, sessions: 3, totalMs: 3 * HOUR });
  expect(heldText(now)).toBe(
    "3\u00a0h\u00a000 de jeu, 3\u00a0sessions et 2\u00a0jeux joués",
  );
  expect(heldNow({ ...overview, games: [], totalMs: 0 }).lastUtcMs).toBeNull();
});

test("a backup with less than now says so", () => {
  expect(lossText(held(5 * HOUR, 4), held(2 * HOUR, 2))).toContain("3\u00a0h\u00a000 de jeu de moins");
  expect(lossText(held(HOUR, 4), held(HOUR, 3))).toContain("1\u00a0session de moins");
  expect(lossText(held(HOUR, 4), held(HOUR, 4))).toBe("");
  expect(lossText(held(HOUR, 4), held(9 * HOUR, 30))).toBe("");
});

test("an erasure that is not over is recognised", () => {
  expect(vault).toContain(UNFINISHED);
});

import { expect, test } from "vitest";
import type { Overview } from "./api";
import { sessionTime } from "./timer";

const overview = (kind: "inGame" | "waiting", open = true) =>
  ({
    status: { kind },
    recent: [{ id: 1, gameId: 7, durationMs: 60_000, open }],
  }) as unknown as Overview;

test("the second told by Rust is shown while the game is played", () => {
  expect(sessionTime(overview("inGame"), { gameId: 7, durationMs: 61_000 })).toBe(61_000);
});

test("it never goes back when the overview is newer", () => {
  expect(sessionTime(overview("inGame"), { gameId: 7, durationMs: 59_000 })).toBe(60_000);
});

test("a suspended session, or another game, keeps to the overview", () => {
  expect(sessionTime(overview("waiting"), { gameId: 7, durationMs: 61_000 })).toBe(60_000);
  expect(sessionTime(overview("inGame"), { gameId: 8, durationMs: 90_000 })).toBe(60_000);
});

test("without a session there is no time", () => {
  expect(sessionTime(overview("inGame", false), { gameId: 7, durationMs: 1 })).toBeUndefined();
  expect(sessionTime(undefined, undefined)).toBeUndefined();
});

import { expect, test } from "vitest";
import type { Status } from "./api";
import { statusDetail } from "./status";

const states: Status[] = [
  { kind: "inactive" },
  { kind: "waiting", suspended: null },
  { kind: "inGame", game: "Hollow Quest" },
  { kind: "paused" },
  { kind: "locked" },
  { kind: "asleep" },
  { kind: "unidentified" },
  { kind: "error", message: "Disque plein" },
];

test("every state is explained in its own words", () => {
  expect(new Set(states.map(statusDetail)).size).toBe(states.length);
});

test("a tracking that never started is not a pause", () => {
  expect(statusDetail({ kind: "inactive" })).not.toMatch(/pause|repren/i);
});

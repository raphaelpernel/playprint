import { expect, test } from "vitest";
import { formatDuration, nameFromPath } from "./format";

test.each([
  [0, "0 s"],
  [59_999, "59 s"],
  [60_000, "1 min 00 s"],
  [125_000, "2 min 05 s"],
  [3_599_999, "59 min 59 s"],
  [3_900_000, "1 h 05 min"],
  [67_320_000, "18 h 42 min"],
])("%i ms is shown as %s", (ms, text) => {
  expect(formatDuration(ms)).toBe(text);
});

test("the file name is proposed as the game name", () => {
  expect(nameFromPath("C:\\Jeux\\Mon.Jeu\\Hollow Quest.EXE")).toBe(
    "Hollow Quest",
  );
});

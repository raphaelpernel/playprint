import { expect, test } from "vitest";
import { axis, axisLabel, widthInEms } from "./scale";

const MINUTE = 60_000;
const HOUR = 60 * MINUTE;

test.each([
  [45_000, ["0", "15 s", "30 s", "45 s"]],
  [50 * MINUTE, ["0", "15 min", "30 min", "45 min", "1 h"]],
  [3.85 * HOUR, ["0", "1 h", "2 h", "3 h", "4 h"]],
  [101 * HOUR, ["0", "50 h", "100 h", "150 h"]],
])("the lines above %i ms are round", (highest, labels) => {
  expect(axis(highest).map((line) => axisLabel(line).replaceAll("\u00a0", " "))).toEqual(labels);
});

test.each([1, 999, 12_345_678, 24 * HOUR, 744 * HOUR, 5000 * HOUR])(
  "the last line is never under a bar of %i ms",
  (highest) => {
    const lines = axis(highest);
    expect(lines.at(-1)).toBeGreaterThanOrEqual(highest);
    expect(lines.length).toBeLessThanOrEqual(6);
  },
);

test("an empty period only has its base line", () => {
  expect(axis(0)).toEqual([0]);
});

test("a longer total asks for more width", () => {
  expect(widthInEms(["1\u00a0106", "h", "47"])).toBeGreaterThan(widthInEms(["18", "h", "42"]));
  expect(widthInEms(["42", "min"])).toBeGreaterThan(widthInEms(["45", "s"]));
});

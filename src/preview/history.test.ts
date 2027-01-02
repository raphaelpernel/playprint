import { expect, test } from "vitest";
import { shareOfOthers, sharesOf } from "./history";

// The same cases as `shares_never_contradict_each_other` in `stats.rs`.
test.each([
  [[900, 50, 30, 5, 5, 5, 5], [90, 5, 3, 0, 0, 0, 0], 2],
  [
    [400, 300, 200, ...Array.from({ length: 20 }, () => 5)],
    [40, 30, 20, ...Array.from({ length: 20 }, () => 0)],
    10,
  ],
  [[599, 399, 2], [60, 39, 0], 1],
  [[997, 3], [99, 0], 1],
  [[505, 495], [51, 49], 0],
  [[1, 1, 1], [33, 33, 33], 1],
  [[5, 5, 5, 5, 1], [24, 24, 24, 24, 4], 28],
  [[5, 0], [100, 0], 0],
  [[0, 0], [0, 0], 100],
])("the invented shares follow the rule of the app: %j", (times, shares, others) => {
  expect(sharesOf(times)).toEqual(shares);
  expect(shareOfOthers(shares)).toBe(others);
});

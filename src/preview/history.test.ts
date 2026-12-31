import { expect, test } from "vitest";
import { sharesOf } from "./history";

test("the invented shares follow the rule of the app", () => {
  // The same cases as `shares_never_contradict_each_other` in `stats.rs`.
  expect(sharesOf([599, 399, 2])).toEqual([60, 39, 0]);
  expect(sharesOf([997, 3])).toEqual([99, 0]);
  expect(sharesOf([505, 495])).toEqual([51, 49]);
  expect(sharesOf([1, 1, 1])).toEqual([33, 33, 33]);
  expect(sharesOf([5, 5, 5, 5, 1])).toEqual([24, 24, 24, 24, 4]);
  expect(sharesOf([5, 0])).toEqual([100, 0]);
  expect(sharesOf([0, 0])).toEqual([0, 0]);
});

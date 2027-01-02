import { expect, test } from "vitest";
import { allot, linesOf } from "./lines";

const coloursOf = (games: number[]) => linesOf(games, 19).map(({ colour }) => colour);
const counts = (games: number[]) =>
  [0, 1, 2, 3].map((colour) => coloursOf(games).filter((one) => one === colour).length);

test("lines follow the hours, and always add up", () => {
  expect(allot([50, 30, 20], 10)).toEqual([5, 3, 2]);
  expect(allot([1, 1, 1], 19)).toEqual([7, 6, 6]);
  expect(allot([0, 0], 19)).toEqual([0, 0]);
  let seed = 3;
  const next = () => (seed = (seed * 16807) % 2147483647);
  for (let turn = 0; turn < 500; turn++) {
    const games = Array.from({ length: 1 + (next() % 40) }, () => (next() % 3 ? next() % 9000 : 0));
    const lines = linesOf(games, 19);
    if (games.every((ms) => ms === 0)) continue;
    expect(lines).toHaveLength(19);
    // From the inside in the order of the ranking, and no game is left out.
    const colours = lines.map(({ colour }) => colour);
    expect(colours).toEqual([...colours].sort((a, b) => a - b));
    const drawn = new Set(lines.flatMap(({ games }) => games));
    expect([...drawn].sort((a, b) => a - b)).toEqual(
      games.flatMap((ms, rank) => (ms > 0 ? [rank] : [])),
    );
  }
});

test("a colour with hours keeps a line, however few", () => {
  expect(counts([90, 0.001, 0, 0.001])).toEqual([17, 1, 0, 1]);
  expect(counts([10])).toEqual([19, 0, 0, 0]);
  expect(counts([0, 0, 0, 5])).toEqual([0, 0, 0, 19]);
});

test("the other games have their own line when there are enough of them", () => {
  const [, , , ...others] = [0, 0, 0, 6, 3, 1];
  expect(linesOf([10, 0, 0, ...others], 19).filter(({ colour }) => colour === 3).map(({ games }) => games))
    .toEqual([[3], [3], [3], [3], [3], [4], [4], [4], [5]]);
});

test("the line of a small colour is for all its games: they share it, hours come first", () => {
  const crowd = linesOf([90, 0, 0, 1, 1, 1, 1], 19).filter(({ colour }) => colour === 3);
  expect(crowd.map(({ games }) => games)).toEqual([[3, 4, 5, 6]]);
});

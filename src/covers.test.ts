import { expect, test } from "vitest";
import type { Art } from "./api";
import { merge } from "./covers";

const row = (gameId: number, version: number): Art => ({
  gameId,
  cover: { width: 600, height: 900, version },
  wide: null,
  chosen: false,
  damaged: false,
});

test("only the pictures that changed are drawn again", () => {
  const before = merge(new Map(), [row(1, 1), row(2, 1), row(3, 1)]);
  const after = merge(before, [row(1, 1), row(2, 2)]);
  expect(after.get(1)).toBe(before.get(1));
  expect(after.get(2)).not.toBe(before.get(2));
  expect(after.has(3)).toBe(false);
});

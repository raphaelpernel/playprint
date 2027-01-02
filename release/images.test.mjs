/** The images of the setup: the same bytes again, and a centre where nothing piles up. */
import { readdirSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, test, vi } from "vitest";
import { COLORS, FOLDER, SIZES, draw } from "./images.mjs";

// Slow rather than stuck when the PC is busy.
vi.setConfig({ testTimeout: 30_000 });

describe.each(Object.entries(SIZES))("%s", (name, [width, height]) => {
  const file = readFileSync(join(FOLDER, name));
  const line = Math.ceil((width * 3) / 4) * 4;
  const pixel = (x, y) => {
    const at = 54 + (height - 1 - y) * line + x * 3;
    return [file[at + 2], file[at + 1], file[at]];
  };
  const light = ([r, g, b]) => 0.3 * r + 0.6 * g + 0.1 * b;

  test("is what the program draws", () => {
    expect(draw(name).equals(file), "Run: node release/images.mjs").toBe(true);
  });

  test("is a bitmap that NSIS and Windows read", () => {
    expect(file.toString("latin1", 0, 2)).toBe("BM");
    expect([2, 10, 14, 18, 22].map((at) => file.readInt32LE(at))).toEqual([54 + line * height, 54, 40, width, height]);
    expect([file.readUInt16LE(28), file.readUInt32LE(30)]).toEqual([24, 0]);
  });

  test("stays on its background along the edge that NSIS writes beside", () => {
    const background = name.startsWith("side") ? COLORS.canvas : COLORS.paper;
    const hex = (color) => `#${color.map((value) => value.toString(16).padStart(2, "0")).join("")}`;
    expect(hex(pixel(0, 0))).toBe(background);
    expect(hex(pixel(width - 1, 0))).toBe(background);
  });

  test.runIf(name.startsWith("side"))("has separate lines around an empty centre", () => {
    const [cx, cy] = [Math.round(width * 0.53), Math.round(height * 0.77)];
    const dark = light(pixel(0, 0));
    // Left, up and down from the centre: one line, then the background, again.
    for (const [dx, dy] of [[-1, 0], [0, -1], [0, 1]]) {
      const values = [];
      for (let far = 0; far < (70 * width) / 164; far++) {
        const [x, y] = [cx + dx * far, cy + dy * far];
        if (x < 0 || y >= height) break;
        values.push(light(pixel(x, y)) - dark);
      }
      expect(Math.max(...values.slice(0, (10 * width) / 164))).toBe(0);
      const tops = values.flatMap((value, i) => (value > 12 && value >= values[i - 1] && value > values[i + 1] ? [i] : []));
      expect(tops.length, `${dx} ${dy}`).toBeGreaterThan(4);
      for (let i = 1; i < tops.length; i++) {
        expect(Math.min(...values.slice(tops[i - 1], tops[i])), `between ${tops[i - 1]} and ${tops[i]}`).toBe(0);
      }
    }
  });
});

test("nothing else is there", () => {
  expect(readdirSync(FOLDER).sort()).toEqual(Object.keys(SIZES).sort());
});

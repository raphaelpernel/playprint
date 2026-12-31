import { expect, test } from "vitest";
import { chunkNames, onlyPicture } from "./png";

const chunk = (name: string, data: number[] = []) => [
  0, 0, 0, data.length, ...[...name].map((letter) => letter.charCodeAt(0)), ...data, 1, 2, 3, 4,
];
const SIGNATURE = [137, 80, 78, 71, 13, 10, 26, 10];
const png = (...parts: number[][]) => new Uint8Array([...SIGNATURE, ...parts.flat()]);

test("only the picture is left in the file", () => {
  const written = png(
    chunk("IHDR", [6, 6]),
    chunk("sRGB", [0]),
    chunk("tEXt", [65, 66]),
    chunk("tIME", [1]),
    chunk("eXIf", [9, 9, 9]),
    chunk("IDAT", [7, 8]),
    chunk("iTXt"),
    chunk("IDAT", [9]),
    chunk("IEND"),
    [80, 75, 3, 4, 0, 0],
  );
  const clean = onlyPicture(written);
  expect(chunkNames(clean)).toEqual(["IHDR", "sRGB", "IDAT", "IDAT", "IEND"]);
  expect(clean).toEqual(
    png(chunk("IHDR", [6, 6]), chunk("sRGB", [0]), chunk("IDAT", [7, 8]), chunk("IDAT", [9]), chunk("IEND")),
  );
});

test("something else than a whole PNG is refused", () => {
  expect(() => onlyPicture(new Uint8Array([1, 2, 3]))).toThrow("Not a PNG");
  expect(() => onlyPicture(png(chunk("IHDR", [1, 2])).slice(0, -3))).toThrow("Not a whole PNG");
});

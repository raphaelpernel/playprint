import { expect, test } from "vitest";
import { cut, fit, wrap } from "./text";

const letters = new Intl.Segmenter("fr", { granularity: "grapheme" });
/** Every letter is one wide. */
const measure = (text: string) => [...letters.segment(text)].length;

test("a line that is too long ends with an ellipsis, between two letters", () => {
  expect(cut("Comète Zéro", 11, measure)).toBe("Comète Zéro");
  expect(cut("Comète Zéro", 8, measure)).toBe("Comète…");
  expect(cut("👨‍👩‍👧‍👦👩‍🚀🏳️‍🌈!", 3, measure)).toBe("👨‍👩‍👧‍👦👩‍🚀…");
});

test("a title takes two lines, cut between words", () => {
  expect(wrap("Les Îles de Verre", 11, 2, measure)).toEqual(["Les Îles de", "Verre"]);
  expect(wrap("Comète", 11, 2, measure)).toEqual(["Comète"]);
  expect(wrap("Un titre qui ne finit pas du tout", 9, 2, measure)).toEqual(["Un titre", "qui ne f…"]);
});

test("a word longer than a line is cut where it has to be", () => {
  expect(wrap("Anticonstitutionnellement", 10, 2, measure)).toEqual(["Anticonsti", "tutionnel…"]);
  expect(wrap("星の海を渡る旅", 4, 2, measure)).toEqual(["星の海を", "渡る旅"]);
  expect(wrap("Un anticonstitutionnel", 10, 3, measure)).toEqual(["Un", "anticonsti", "tutionnel"]);
});

test("the size shrinks as little as needed", () => {
  expect(fit(50, 20, 100, (size) => size * 3)).toBe(33);
  expect(fit(50, 20, 10, (size) => size * 3)).toBe(20);
});

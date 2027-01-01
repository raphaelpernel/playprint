import { expect, test } from "vitest";
import { closingText } from "./closingText";

const said = (lostMs: number) => {
  const { title, before, time = "", after, help = "", quit } = closingText(lostMs);
  return [title, `${before}${time}${after}`, help, quit];
};

test("it says how much time would be lost", () => {
  expect(closingText(8_040_000).time).toBe("2\u00a0h\u00a014");
  expect(closingText(42 * 60_000).time).toBe("42\u00a0min");
  expect(closingText(18_000).time).toBe("18\u00a0s");
  expect(closingText(400).time).toBe("1\u00a0s");
});

test("once all is written, nothing is said to be lost", () => {
  expect(said(0).join(" ")).not.toMatch(/perdu|quand même|n’arrive pas/);
});

test("no word of a technician", () => {
  for (const lostMs of [0, 1, 8_040_000]) {
    expect(said(lostMs).join(" ")).not.toMatch(/base|donnée|fichier|verrou|erreur|SQL|écri/i);
  }
});

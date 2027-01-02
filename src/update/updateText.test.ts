import { expect, test } from "vitest";
import type { Update } from "../api";
import { checkedText, phaseText, progressText, stripOf } from "./updateText";

const quiet: Update = {
  phase: { kind: "idle" },
  checking: false,
  offer: null,
  postponed: false,
  cancelled: false,
  failure: null,
  outcome: null,
  automatic: true,
  waiting: false,
  lastCheckUtcMs: null,
};
const offered: Update = {
  ...quiet,
  phase: { kind: "available" },
  offer: { version: "9.1.0", notes: [] },
};
const downloading = (received: number, total: number | null): Update["phase"] => ({
  kind: "downloading",
  received,
  total,
});
const strip = (update: Update, place: Partial<Parameters<typeof stripOf>[1]> = {}) =>
  stripOf(update, { playing: false, settings: false, away: false, ...place });

test("nothing to say, nothing shown", () => {
  expect(stripOf(undefined, { playing: false, settings: false, away: false })).toBeUndefined();
  expect(strip(quiet)).toBeUndefined();
  expect(strip({ ...quiet, phase: { kind: "upToDate" } })).toBeUndefined();
  // Réglages says why its own check failed.
  expect(strip({ ...quiet, failure: "Non" })).toBeUndefined();
});

test("a new subject waits for the end of the game", () => {
  for (const [update, shown] of [
    [offered, "offer"],
    [{ ...quiet, automatic: null }, "tell"],
    [{ ...quiet, outcome: { kind: "updated", version: "9.1.0" } }, "updated"],
    [{ ...quiet, outcome: { kind: "notInstalled", version: "9.1.0" } }, "notInstalled"],
  ] as [Update, string][]) {
    expect(strip(update)).toBe(shown);
    expect(strip(update, { playing: true })).toBeUndefined();
  }
});

test("what the player started goes on during a game, and says how it ends", () => {
  const playing = { playing: true };
  expect(strip({ ...offered, phase: downloading(1, 2) }, playing)).toBe("work");
  expect(strip({ ...offered, failure: "Un jeu est ouvert" }, playing)).toBe("offer");
  expect(strip({ ...offered, phase: { kind: "ready" } }, playing)).toBe("offer");
});

test("later means later, even after a failure", () => {
  expect(strip({ ...offered, postponed: true })).toBeUndefined();
  expect(strip({ ...offered, postponed: true, phase: { kind: "ready" } })).toBeUndefined();
});

test("nothing is said while the Rewind fills the window", () => {
  const away = { away: true };
  expect(strip(offered, away)).toBeUndefined();
  expect(strip({ ...offered, phase: downloading(1, 2) }, away)).toBeUndefined();
  expect(strip({ ...quiet, outcome: { kind: "updated", version: "9.1.0" } }, away)).toBeUndefined();
});

test("Réglages says it all itself, except what became of the last setup", () => {
  const settings = { settings: true };
  expect(strip(offered, settings)).toBeUndefined();
  expect(strip({ ...offered, phase: downloading(1, 2) }, settings)).toBeUndefined();
  expect(strip({ ...quiet, automatic: null }, settings)).toBeUndefined();
  const outcome = { kind: "notInstalled", version: "9.1.0" } as const;
  expect(strip({ ...quiet, outcome }, settings)).toBe("notInstalled");
});

test("the progress, with or without a known size", () => {
  expect(progressText(downloading(0, 4_000_000))).toBe("0\u00a0%");
  expect(progressText(downloading(1_719_999, 4_000_000))).toBe("42\u00a0%");
  expect(progressText(downloading(9, 4))).toBe("100\u00a0%");
  expect(progressText(downloading(12_400_000, null))).toBe("12\u00a0Mo");
});

test("each moment has its sentence", () => {
  expect(phaseText(offered)).toBe("Playprint 9.1.0 est disponible");
  expect(phaseText({ ...offered, checking: true })).toContain("Recherche");
  expect(phaseText({ ...quiet, phase: { kind: "upToDate" } })).toBe(
    "Tu as la dernière version.",
  );
  expect(checkedText(null)).toBe("Pas encore vérifié sur ce PC.");
  expect(checkedText(Date.parse("2026-12-13T18:42:00"))).toBe(
    "Dernière vérification : 13 décembre 2026 à 18\u00a0h\u00a042.",
  );
});

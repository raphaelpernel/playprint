import { expect, test } from "vitest";
import type { Status } from "../api";
import { cardText, sessionMs } from "./trackingText";

const every: [Status, string, string, string][] = [
  [{ kind: "waiting", suspended: null }, "waiting", "En attente", "Aucun jeu actif"],
  [{ kind: "waiting", suspended: "Comète Zéro" }, "waiting", "En attente", "Comète Zéro"],
  [{ kind: "inGame", game: "Comète Zéro" }, "playing", "En jeu", "Comète Zéro"],
  [{ kind: "paused" }, "paused", "En pause", "Suivi suspendu"],
  [{ kind: "locked" }, "stopped", "Suivi arrêté", "Session verrouillée"],
  [{ kind: "asleep" }, "stopped", "Suivi arrêté", "PC en veille"],
  [{ kind: "unidentified" }, "check", "À vérifier", "Jeu non identifiable"],
  [{ kind: "error", message: "disque plein" }, "error", "Erreur", "Le suivi a un problème"],
];

test.each(every)("%o has its own look and words", (status, state, badge, title) => {
  expect(cardText(status)).toMatchObject({ state, badge, title });
});

test("two states never share an icon unless they share their words", () => {
  const icons = new Map(every.map(([status]) => [cardText(status).icon, cardText(status).badge]));
  const badges = new Set(every.map(([status]) => status.kind));
  expect(icons.size).toBe(badges.size);
});

test("without an answer from Rust there is no time", () => {
  expect(sessionMs(undefined)).toBeUndefined();
});

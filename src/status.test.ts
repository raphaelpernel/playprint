import { expect, test } from "vitest";
import type { Status } from "./api";
import { statusDetail, statusTitle } from "./status";

const states: Status[] = [
  { kind: "waiting", suspended: null },
  { kind: "inGame", game: "Hollow Quest" },
  { kind: "paused" },
  { kind: "locked" },
  { kind: "asleep" },
  { kind: "unidentified" },
  { kind: "error", message: "Disque plein" },
];

test("every state has its own words, not only its own colour", () => {
  expect(states.map(statusTitle)).toEqual([
    "En attente",
    "En jeu · Hollow Quest",
    "En pause",
    "Suivi arrêté",
    "Suivi arrêté",
    "Jeu non identifiable",
    "Erreur",
  ]);
  expect(new Set(states.map(statusDetail)).size).toBe(states.length);
});

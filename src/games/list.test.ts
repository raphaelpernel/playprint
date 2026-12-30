import { expect, test } from "vitest";
import type { Game } from "../api";
import { arrange, FIRST_VIEW, plain, type View } from "./list";

let id = 0;
const game = (name: string, more: Partial<Game> = {}): Game => ({
  id: ++id,
  name,
  path: "",
  ignored: false,
  totalMs: 60_000,
  sessions: 1,
  lastPlayedUtcMs: 1000,
  source: "steam",
  sourceId: "1",
  state: "ready",
  ...more,
});

const names = (games: Game[], view: Partial<View> = {}, playing?: number) =>
  arrange(games, { ...FIRST_VIEW, ...view }, playing).played.map(({ name }) => name);

test("the search ignores case, accents and the order of the words", () => {
  const games = [game("Les Îles de Verre"), game("Cœur d’Été"), game("Rallye")];
  expect(names(games, { search: "ILES" })).toEqual(["Les Îles de Verre"]);
  expect(names(games, { search: " verre  iles " })).toEqual(["Les Îles de Verre"]);
  expect(names(games, { search: "coeur d'ete" })).toEqual(["Cœur d’Été"]);
  expect(names(games, { search: "zzz" })).toEqual([]);
  expect(plain("ÉÀÇ")).toBe("eac");
});

test("three orders, and the name settles a tie", () => {
  const a = game("Émeraude", { totalMs: 3, lastPlayedUtcMs: 10 });
  const b = game("dune 10", { totalMs: 9, lastPlayedUtcMs: 20 });
  const c = game("Dune 2", { totalMs: 9, lastPlayedUtcMs: 30 });
  expect(names([a, b, c])).toEqual(["Dune 2", "dune 10", "Émeraude"]);
  expect(names([a, b, c], { order: "time" })).toEqual(["Dune 2", "dune 10", "Émeraude"]);
  expect(names([c, a, b], { order: "name" })).toEqual(["Dune 2", "dune 10", "Émeraude"]);
});

test("the game being played comes first, only in the order of the last played", () => {
  const old = game("Vieux", { lastPlayedUtcMs: 1, totalMs: 1 });
  const recent = game("Récent", { lastPlayedUtcMs: 9, totalMs: 9 });
  expect(names([recent, old], {}, old.id)).toEqual(["Vieux", "Récent"]);
  expect(names([recent, old], { order: "time" }, old.id)).toEqual(["Récent", "Vieux"]);
});

test("each game is in one part, whatever the filter", () => {
  const games = [
    game("Joué"),
    game("Désinstallé", { state: "uninstalled" }),
    game("Détecté", { sessions: 0, totalMs: 0, lastPlayedUtcMs: null }),
    game("Première partie", { sessions: 0, lastPlayedUtcMs: null, source: null }),
    game("Douteux", { state: "confirm" }),
    game("Ignoré", { ignored: true, state: "confirm" }),
  ];
  const parts = arrange(games, FIRST_VIEW, games[3]?.id);
  const said = (list: Game[]) => list.map(({ name }) => name);
  expect(said(parts.played)).toEqual(["Première partie", "Désinstallé", "Joué"]);
  expect(said(parts.unplayed)).toEqual(["Détecté"]);
  expect(said(parts.confirm)).toEqual(["Douteux"]);
  expect(said(parts.ignored)).toEqual(["Ignoré"]);
  expect(names(games, { origin: "manual" })).toEqual([]);
  expect(arrange(games, { ...FIRST_VIEW, origin: "manual" }, undefined).unplayed).toHaveLength(1);
});

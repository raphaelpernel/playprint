import { expect, test } from "vitest";
import type { Game, SourceRow } from "./api";
import { gameLine, groupOf, proposeName, sourceLine } from "./gameText";

const game = (change: Partial<Game>): Game => ({
  id: 1,
  name: "Hollow Quest",
  path: "D:\\Jeux\\Hollow Quest",
  ignored: false,
  totalMs: 0,
  sessions: 0,
  lastPlayedUtcMs: null,
  source: "steam",
  sourceId: "10",
  state: "ready",
  ...change,
});

test("every state of a store has its own words", () => {
  const line = (change: Partial<SourceRow>) =>
    sourceLine({ source: "steam", state: "ready", found: 0, unread: 0, network: 0, ...change });
  expect(line({})).toBe("Steam : aucun jeu installé trouvé.");
  expect(line({ found: 1 })).toBe("Steam : 1 jeu trouvé.");
  expect(line({ found: 2 })).toBe("Steam : 2 jeux trouvés.");
  expect(line({ state: "missing" })).toBe("Steam : pas trouvé sur ce PC.");
  expect(line({ state: "partial", found: 2, unread: 1 })).toMatch(
    /2 jeux trouvés\. 1 élément n’a pas pu être lu .*restent suivis/,
  );
  expect(line({ state: "unreadable" })).toMatch(/ne peuvent pas être lus/);
  expect(line({ found: 1, network: 1 })).toMatch(
    /^Steam : 1 jeu trouvé\. .*disque réseau ne sont pas recherchés.*ajouter à la main/,
  );
  expect(line({ state: "unsaved" })).toMatch(/pas pu être enregistrés/);
});

test("detected and played are told apart by words, not only by their place", () => {
  expect(gameLine(game({}))).toBe("Steam · détecté");
  expect(gameLine(game({ source: null }))).toBe("Ajouté à la main");
  expect(gameLine(game({ sessions: 2, source: null }))).toBe("Manuel");
  expect(gameLine(game({ sessions: 2, source: "epic" }))).toBe("Epic");
  expect(gameLine(game({ sessions: 2, state: "uninstalled" }))).toBe("Steam · désinstallé");
  expect(gameLine(game({ state: "shared" }))).toMatch(/à confirmer/);
});

test("a question about an ignored game is not asked", () => {
  expect(groupOf(game({ state: "confirm" }))).toBe("confirm");
  expect(groupOf(game({ state: "confirm", ignored: true }))).toBe("ignored");
  expect(groupOf(game({ state: "uninstalled" }))).toBe("followed");
});

test("an open window takes the name of its detected game, else its title", () => {
  const games = [game({ state: "confirm" })];
  const open = (path: string) => ({ title: "Niveau 3", path, helper: false });
  expect(proposeName(open("d:\\jeux\\hollow quest\\bin\\a.exe"), games)).toBe(
    "Hollow Quest",
  );
  expect(proposeName(open("D:\\Jeux\\Hollow Quest 2\\a.exe"), games)).toBe(
    "Niveau 3",
  );
});

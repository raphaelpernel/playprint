import { expect, test } from "vitest";
import { CARDS, type CardCase } from "../preview/cards";
import type { RankedGame, ShareFigures } from "../share/figures";
import { choiceText, daysText, gamesText, hiddenText, shareText, spoken, titleOf, viewsOf, yearLine } from "./words";

const of = (name: string) => (CARDS[name] as CardCase).figures;
const first = (name: string) => of(name).games[0] as RankedGame;
const plain = (text: string) => text.replaceAll(/[\u00a0\u202f]/g, " ");
const TODAY = "2026-12-31";
const choice = { covers: true, withNickname: true, nickname: null };

test("the words follow the number of games and days", () => {
  expect(["one", "pair", "three", "forty"].map((name) => titleOf("podium", of(name)))).toEqual([
    "Ton jeu", "Tes deux jeux", "Ton podium", "Ton podium",
  ]);
  const day: ShareFigures = { ...of("one"), daysPlayed: 1 };
  expect([daysText(day), gamesText(day)].map(plain)).toEqual(["1 jour joué", "1 jeu"]);
  expect([daysText(of("two")), gamesText(of("two"))].map(plain)).toEqual(["2 jours joués", "2 jeux"]);
  expect(plain(shareText(first("one"), of("one")))).toBe("Tout ton temps de jeu");
  expect(plain(shareText(first("pair"), of("pair")))).toMatch(/^\d+ % de ton temps$/);
});

test("a partial year says since when, and only the current one waits for more", () => {
  expect(yearLine(of("partial"), TODAY)).toBe("Suivi depuis le 4 octobre.");
  expect(yearLine(of("two"), TODAY)).toBe(
    "Suivi depuis le 30 décembre. Le reste du dessin attend tes prochaines parties.",
  );
  expect(yearLine(of("two"), "2027-01-02")).toBe("Suivi depuis le 30 décembre.");
  expect(yearLine(of("one"), TODAY)).not.toContain("entre tes jeux");
});

test("a choice names its months, or all of them", () => {
  expect(choiceText(undefined, of("one"))).toBe("Choisis-le pour voir quand tu y as joué.");
  expect(choiceText(0, of("year"))).toBe("Comète Zéro : tu y as joué tous les mois.");
  expect(choiceText(0, of("zone"))).toMatch(/ : tu y as joué en mai\.$/);
});

test.each([
  [[2], "en mars"],
  [[2, 4], "en mars et mai"],
  [[2, 3, 4], "de mars à mai"],
  [[3, 4, 5, 7], "d’avril à juin et en août"],
  [[0, 1, 2, 3, 4, 6, 7, 8, 9, 10, 11], "de janvier à mai et de juillet à décembre"],
  [[0, 1, 5, 7, 8, 9], "en janvier et février, en juin et d’août à octobre"],
])("the months %j are said shortly", (months, said) => {
  const figures = of("one");
  const zones = figures.zones.map((zone, month) => ({ ...zone, games: [months.includes(month) ? 1 : 0] }));
  expect(choiceText(0, { ...figures, zones })).toBe(`Comète Zéro : tu y as joué ${said}.`);
});

test("only the hidden games of that year are said", () => {
  expect(hiddenText(of("one"), [])).toBe("");
  expect(hiddenText(of("one"), [-5])).toBe("");
  expect(hiddenText(of("one"), of("one").games.map(({ id }) => id))).toContain("Ton jeu est masqué");
});

test("no view speaks of an hour of connection nor judges the player", () => {
  for (const name of ["year", "two", "one", "thousands", "forty"]) {
    const figures = of(name);
    for (const view of viewsOf(figures)) {
      const said = plain(spoken(view, figures, { today: TODAY, totalMs: figures.totalMs, years: [figures], hidden: [], choice }));
      expect(said).not.toMatch(/\d{1,2}:\d\d|nuit|matin|soir|joueur|accro/i);
      expect(said).not.toMatch(/undefined|NaN/);
    }
  }
});

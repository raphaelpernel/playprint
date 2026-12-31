import { expect, test } from "vitest";
import { headlineParts, shortDuration } from "../format";
import { CARDS } from "../preview/cards";
import { emptyText, factText, fileName, othersText, periodName, sinceText } from "./words";

const plain = (text: string | null | undefined) => text?.replaceAll("\u00a0", " ");
const figures = (name: string) => {
  const found = CARDS[name];
  if (!found) throw new Error(name);
  return found.figures;
};

test("the period is said in words", () => {
  expect(periodName(figures("year"))).toBe("Rewind 2026");
  expect(periodName(figures("month"))).toBe("Décembre 2026");
  expect(periodName(figures("february"))).toBe("Février 2026");
  expect(periodName(figures("week"))).toBe("7 au 13 décembre 2026");
  expect(periodName(figures("across"))).toBe("28 décembre 2026 au 3 janvier 2027");
  expect(periodName({ ...figures("week"), from: "2026-11-28", to: "2026-12-04" })).toBe(
    "28 novembre au 4 décembre 2026",
  );
  expect(sinceText({ ...figures("year"), trackingSince: "2026-03-01" })).toBe("Suivi depuis le 1er mars");
  expect(sinceText(figures("year"))).toBeNull();
});

test("a file name only says the period, with plain spaces", () => {
  expect(fileName(figures("week"))).toBe("Playprint 7 au 13 décembre 2026.png");
  expect(fileName(figures("year"))).toBe("Playprint Rewind 2026.png");
});

test("no preview card lists a game without time", () => {
  for (const { figures } of Object.values(CARDS)) {
    expect(figures.games.filter(({ durationMs }) => durationMs === 0)).toEqual([]);
  }
});

test("durations go from seconds to thousands of hours", () => {
  const hour = 3_600_000;
  expect([3000, 540_000, 12.57 * hour, 99.99 * hour].map((ms) => plain(headlineParts(ms).join(" ")))).toEqual(
    ["3 s", "9 min", "12 h 34", "99 h 59"],
  );
  expect(plain(headlineParts(486 * hour).join(" "))).toBe("486 h");
  expect(plain(headlineParts(3054.4 * hour).join(" "))).toBe("3 054 h");
  expect(plain(shortDuration(3054.5 * hour))).toBe("3 054 h 30");
});

test("the others are one or many", () => {
  expect([1, 9].map((games) => plain(othersText(games)))).toEqual(["Et 1 autre jeu", "Et 9 autres jeux"]);
});

test("the fact names a day and a duration, never an hour of the day", () => {
  const week = figures("week");
  expect(plain(factText(week)?.said)).toBe("Le samedi 12 décembre, tu as joué 3 h 51");
  expect(factText(week)?.detail).toBe(
    "C’est ta plus grosse journée de ces 7 jours. Le jeu du jour : Comète Zéro.",
  );
  const game = week.games[1]?.id ?? 0;
  const session = factText({
    ...week,
    fact: { kind: "session", day: "2026-12-10", durationMs: 116 * 60_000, game },
  });
  expect(plain(session?.said)).toBe("Ta plus longue session de ces 7 jours : 1 h 56");
  expect(session?.detail).toBe("Sur Les Îles de Verre, commencée le jeudi 10 décembre.");
  expect(factText({ ...week, fact: null })).toBeNull();
});

test("nothing to show has its reason", () => {
  expect(emptyText(figures("week"))).toBeNull();
  const titles = ["hidden", "nothing", "never"].map((name) => emptyText(figures(name))?.title);
  expect(titles).toEqual([
    "Tous les jeux de cette période sont masqués",
    "Aucune partie sur cette période",
    "Rien à montrer pour l’instant",
  ]);
});

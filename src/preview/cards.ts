import type { ShareFigures } from "../share/figures";
import { drawnAddress, type Drawn } from "./art";
import { figuresOf, type Span } from "./figures";
import type { Played } from "./history";
import { idOf } from "./history";
import type { Scene } from "./pictures";

/** One entry of the selector, and `?card=` in the address. Invented titles only. */
export interface CardCase {
  name: string;
  figures: ShareFigures;
  nickname: string | null;
  /** Where the page would look for the cover of a game. */
  covers: (game: number) => string[];
}

export const YEAR: Span = { from: "2026-01-01", to: "2026-12-31", unit: "month" };
const DECEMBER: Span = { from: "2026-12-01", to: "2026-12-31", unit: "day" };
const FEBRUARY: Span = { from: "2026-02-01", to: "2026-02-28", unit: "day" };
const WEEK: Span = { from: "2026-12-07", to: "2026-12-13", unit: "day" };

const A = "Comète Zéro";
const B = "Les Îles de Verre";
const C = "Nocturne IV";
const LONG = "La Très Longue Chronique des Royaumes Oubliés du Nord : Édition Définitive";
const SCENES: Scene[] = ["planet", "islands", "city", "garden", "rally", "fort", "tide"];
const PLACES = ["Brume", "Sel", "Cuivre", "Craie", "Laine", "Papier", "Ardoise", "Janvier"];
const KINDS = ["Vallée de", "Forge de", "Tour de", "Port de", "Route de"];
export const MANY = [A, B, C].concat(
  Array.from({ length: 37 }, (_, index) => `${KINDS[index % 5]} ${PLACES[index % 8]}`),
);

const random = (seed: number) => () => (seed = (seed * 16807) % 2147483647) / 2147483647;

/** `share` gives each game its chance to be the one of a session; `hours` says how
 *  much is played at a moment of the period, from 0 to 1. */
export function invented(
  { from, to }: Span,
  games: string[],
  share: (rank: number) => number,
  hours: (part: number) => number,
  most: number,
): Played[] {
  const next = random(41);
  const [first, last] = [Date.parse(from), Date.parse(to)];
  const played: Played[] = [];
  for (let day = first; day <= last; day += 86_400_000) {
    const busy = hours((day - first) / Math.max(1, last - first));
    // Nobody plays the same games all year.
    const moon = Math.floor(day / 2_592_000_000);
    const weights = games.map((_, rank) => share(rank) * (0.25 + 1.5 * Math.sin(moon * (1.3 + rank)) ** 2));
    const whole = weights.reduce((sum, weight) => sum + weight, 0);
    for (let turn = 0; turn < 2; turn++) {
      const [chance, pick, long] = [next(), next(), next()];
      if (chance > busy) continue;
      let left = pick * whole;
      const rank = Math.max(0, weights.findIndex((weight) => (left -= weight) <= 0));
      played.push({
        day: new Date(day).toISOString().slice(0, 10),
        game: games[rank] ?? A,
        minutes: Math.round(15 + long * most),
      });
    }
  }
  return played;
}

/** A year with its seasons. */
export const seasons = (part: number) => 0.42 + 0.3 * Math.sin(part * 14 + 1) * Math.cos(part * 5);
export const slowly = (rank: number) => 0.58 ** rank;
const at = (day: string, game: string, minutes: number): Played => ({ day, game, minutes });

const week = [
  at("2026-12-07", A, 103),
  at("2026-12-08", A, 74),
  at("2026-12-08", B, 102),
  at("2026-12-09", A, 40),
  at("2026-12-09", C, 102),
  at("2026-12-10", B, 116),
  at("2026-12-11", A, 100),
  at("2026-12-11", C, 88),
  at("2026-12-12", A, 151),
  at("2026-12-12", B, 80),
  at("2026-12-13", A, 96),
  at("2026-12-13", B, 70),
];
const year = invented(YEAR, MANY.slice(0, 12), slowly, seasons, 170);
const three = invented(YEAR, [A, B, C], slowly, seasons, 170);
const month = invented(DECEMBER, MANY.slice(0, 5), slowly, () => 0.62, 170);
const isolated = [
  at("2026-12-01", A, 240),
  at("2026-12-03", B, 240),
  at("2026-12-11", A, 180),
  at("2026-12-12", C, 180),
  at("2026-12-13", B, 180),
  at("2026-12-20", A, 90),
  at("2026-12-26", C, 320),
];
const pair = [at("2026-12-08", A, 134), at("2026-12-19", B, 95)];
/** Three days far apart in colour, the last one starting beside the second. */
const sunday = (minutes: number) => [
  at("2026-12-07", A, 120),
  at("2026-12-12", B, 60),
  at("2026-12-13", C, minutes),
];
const renamed = (names: string[]) =>
  week.map((one) => ({ ...one, game: names[[A, B, C].indexOf(one.game)] ?? one.game }));

export const drawn: Record<string, Drawn> = Object.fromEntries(
  [...MANY, LONG].map((name, index) => [
    name,
    {
      scene: SCENES[index % SCENES.length] ?? "tide",
      title: index % 2 ? "top" : "foot",
      ink: index % 7 === 1 ? "#0d3b45" : index % 7 === 3 ? "#3d5b34" : "#ffffff",
    } satisfies Drawn,
  ]),
);

const usualCovers = (names: string[]) => (game: number) => {
  const name = names.find((one) => idOf(one) === game);
  if (!name || !drawn[name]) return [];
  const known = [{ id: game, name }] as Parameters<typeof drawnAddress>[1];
  return [drawnAddress(`${game}-cover-1`, known, drawn)];
};

const plain = (width: number, height: number, fill: string) =>
  `data:image/svg+xml,${encodeURIComponent(
    `<svg xmlns="http://www.w3.org/2000/svg" width="${width}" height="${height}"><path fill="${fill}" d="M0 0h${width}v${height}H0z"/><circle cx="${width / 2}" cy="${height / 2}" r="${Math.min(width, height) / 3}" fill="#888"/></svg>`,
  )}`;
const BROKEN = "data:image/png;base64,AAAA";

function card(
  name: string,
  span: Span,
  history: Played[],
  more: Partial<Pick<CardCase, "nickname" | "covers">> & { hidden?: string[] } = {},
): CardCase {
  const { nickname = "Lumen", hidden } = more;
  const figures = figuresOf(span, history, hidden);
  const covers = more.covers ?? usualCovers(figures.games.map((game) => game.name));
  return { name, figures, nickname, covers };
}

const names = {
  emoji: ["🚀 Fusée 🛰️ Party 🎉", "👨‍👩‍👧‍👦 La Famille", "Zéro ❄️"],
  scripts: ["星の海を渡る長い長い旅の物語", "Долгая дорога домой", "مدينة الضباب القديمة"],
  words: ["Anticonstitutionnellementissimement", LONG, "WWWWWWWWWWWWWWWWWWWWWWWW MMMMMMMM"],
};
const none = () => [];

export const CARDS: Record<string, CardCase> = {
  year: card("Année", YEAR, year),
  partial: card("Année partielle", { ...YEAR, since: "2026-10-04" }, year.filter(({ day }) => day >= "2026-10-04")),
  week: card("7 jours", WEEK, week),
  month: card("Mois de 31 jours", DECEMBER, month),
  february: card("Mois de 28 jours", FEBRUARY, invented(FEBRUARY, MANY.slice(0, 4), slowly, () => 0.6, 150)),
  across: card(
    "7 jours sur deux années",
    { from: "2026-12-28", to: "2027-01-03", unit: "day" },
    week.map((one, index) => ({ ...one, day: index < 7 ? `2026-12-${28 + (index % 4)}` : `2027-01-0${1 + (index % 3)}` })),
  ),
  gaps: card("Mois vides", YEAR, year.filter(({ day }) => !["02", "03", "07", "10"].includes(day.slice(5, 7)))),
  zone: card("Un seul mois joué", YEAR, year.filter(({ day }) => day.startsWith("2026-05"))),
  two: card("Deux jours joués", { ...YEAR, since: "2026-12-30" }, [
    at("2026-12-30", A, 134),
    at("2026-12-30", B, 52),
    at("2026-12-31", A, 167),
  ]),
  isolated: card("Jours isolés dans un mois", DECEMBER, isolated),
  start1: card("Une seconde un nouveau jour", DECEMBER, [...isolated, at("2026-12-16", B, 1 / 60)]),
  start60: card("Une minute un nouveau jour", DECEMBER, [...isolated, at("2026-12-16", B, 1)]),
  start600: card("Dix minutes un nouveau jour", DECEMBER, [...isolated, at("2026-12-16", B, 10)]),
  third1: card("Une seconde un troisième jour", DECEMBER, [...pair, at("2026-12-27", B, 1 / 60)]),
  third60: card("Une minute un troisième jour", DECEMBER, [...pair, at("2026-12-27", B, 1)]),
  third600: card("Dix minutes un troisième jour", DECEMBER, [...pair, at("2026-12-27", B, 10)]),
  sunday0: card("Avant un dimanche", WEEK, sunday(0)),
  sunday60: card("Une minute un dimanche", WEEK, sunday(1)),
  sunday150: card("Deux minutes trente un dimanche", WEEK, sunday(2.5)),
  sunday600: card("Dix minutes un dimanche", WEEK, sunday(10)),
  extreme: card("Quatre jours autour de deux mois", YEAR, [
    at("2026-03-28", A, 360),
    at("2026-03-29", B, 360),
    at("2026-04-01", A, 360),
    at("2026-04-02", C, 360),
  ]),
  twoMonth: card("Deux jours dans un mois", DECEMBER, pair),
  twoWeek: card("Deux jours sur 7", WEEK, [at("2026-12-08", A, 134), at("2026-12-09", B, 95)]),
  one: card("Un seul jeu", YEAR, year.map((one) => ({ ...one, game: A }))),
  pair: card("Deux jeux", YEAR, three.map((one) => ({ ...one, game: one.game === C ? A : one.game }))),
  three: card("Trois jeux", YEAR, three),
  four: card("Quatre jeux", WEEK, [...week, at("2026-12-10", "Port de Craie", 25)]),
  forty: card("40 jeux", YEAR, [
    ...invented(YEAR, MANY, (rank) => (rank < 3 ? 6 - rank : 0.4), seasons, 170),
    ...MANY.map((game, index) => at(`2026-${String(1 + (index % 12)).padStart(2, "0")}-15`, game, 30)),
  ]),
  ninety: card(
    "Un jeu à 90 %",
    YEAR,
    invented(YEAR, MANY.slice(0, 6), (rank) => (rank ? 0.01 : 1), seasons, 170),
  ),
  uneven: card(
    "Un mois énorme, les autres minuscules",
    YEAR,
    invented(YEAR, [A, B, C], slowly, () => 0.5, 170).map((one) =>
      one.day.startsWith("2026-08") ? { ...one, minutes: one.minutes * 5 } : { ...one, minutes: 2 },
    ),
  ),
  seconds: card("Trois secondes", WEEK, [at("2026-12-13", A, 0.05)]),
  minutes: card("Quelques minutes", WEEK, [at("2026-12-11", A, 12), at("2026-12-12", B, 9), at("2026-12-13", C, 0.6)]),
  thousands: card(
    "3 000 heures",
    YEAR,
    invented(YEAR, MANY.slice(0, 5), slowly, () => 1, 480),
  ),
  anonymous: card("Sans pseudo", YEAR, year, { nickname: null }),
  longNickname: card("Pseudo très long", YEAR, year, { nickname: "WWWWWWWWWWWWWWWWWWWWWWWWWWWWWW" }),
  emoji: card("Emoji", WEEK, renamed(names.emoji), { nickname: "🦊 Zoé 👩‍🚀🏳️‍🌈" }),
  scripts: card("Autres écritures", WEEK, renamed(names.scripts), { nickname: "نور 星野" }),
  titles: card("Titres très longs", WEEK, [...renamed(names.words), at("2026-12-10", "Port de Craie", 25)], {
    nickname: "Capitaine Éléonore du Vent d’Es",
  }),
  ratios: card("Images de toutes formes", WEEK, week, {
    covers: (game) => [
      game === idOf(A) ? plain(2400, 200, "#ffffff") : game === idOf(B) ? plain(120, 1800, "#0a2ed0") : plain(40, 40, "#111111"),
    ],
  }),
  missing: card("Images absentes ou abîmées", WEEK, week, {
    covers: (game) => (game === idOf(A) ? [BROKEN] : []),
  }),
  loading: card("Images en cours", WEEK, week, {
    // Never answers: the development server accepts and stays silent.
    covers: (game) => (game === idOf(A) ? usualCovers([A])(game) : [`/never-answers?${game}`]),
  }),
  hidden: card("Tous les jeux masqués", WEEK, week, { hidden: [A, B, C] }),
  nothing: card("Rien sur la période", FEBRUARY, week, { covers: none }),
  never: card("Jamais joué", YEAR, [], { covers: none }),
};

import type { Overview } from "../api";
import { TODAY, overviewOf, type Played } from "./history";

/** One entry of the selector, and `?state=` in the address. Add the states of
 *  a new screen here. Invented titles only. */
export interface State {
  name: string;
  history: Played[];
  since: string;
  overview: Overview;
  /** The data cannot be read: every command answers this. */
  unreadable?: string;
}

const A = "Comète Zéro";
const B = "Les Îles de Verre";
const C = "Nocturne IV";
const D = "Petit Potager";
const E = "Rallye Boréal";
const LONG =
  "La Très Longue Chronique des Royaumes Oubliés du Nord : Édition Définitive Augmentée";

const at = (day: number, game: string, minutes: number, sessions = 1): Played => ({
  day: `2026-12-${String(day).padStart(2, "0")}`,
  game,
  minutes,
  sessions,
});

/** 18 h 42, 12 sessions and 3 games: the week of the mockups. */
const week = [
  at(7, A, 103),
  at(8, A, 74),
  at(8, B, 102),
  at(9, A, 40),
  at(9, C, 102),
  at(10, B, 116),
  at(11, A, 100),
  at(11, C, 88),
  at(12, A, 151),
  at(12, B, 80),
  at(13, A, 96),
  at(13, B, 70),
];

/** Regular, but not too much, and the same at every visit. */
function invented(from: string, to: string, games: string[], most: number): Played[] {
  const played: Played[] = [];
  let seed = 7;
  const next = () => (seed = (seed * 16807) % 2147483647) / 2147483647;
  for (
    let day = Date.parse(from);
    day <= Date.parse(to);
    day += 86_400_000
  ) {
    for (const [rank, game] of games.entries()) {
      if (next() < 0.55 / (rank + 1)) {
        const minutes = Math.round(10 + (next() * most) / (rank + 1));
        played.push({ day: new Date(day).toISOString().slice(0, 10), game, minutes });
      }
    }
  }
  return played;
}

const older = invented("2025-10-04", "2026-12-06", [A, B, C, D, E], 210);
const usual = [...older, ...week];
const since = "2025-10-04";
const live = { game: B, ms: 70 * 60_000 };

const calm = (history: Played[]) => overviewOf(history);
const withStatus = (
  status: Overview["status"],
  more: Partial<Overview> = {},
): Overview => ({ ...calm(usual), status, ...more });

const usualState = (name: string, overview: Overview): State => ({
  name,
  history: usual,
  since,
  overview,
});

const known = calm([at(1, A, 0, 0), at(1, B, 0, 0), at(1, C, 0, 0), at(1, D, 0, 0)]);
const toConfirm: Overview["games"] = [
  {
    id: 50,
    name: "Lune Rousse",
    path: "D:\\Jeux\\Lune Rousse",
    ignored: false,
    totalMs: 0,
    sessions: 0,
    source: "steam",
    sourceId: "50",
    state: "confirm",
  },
  {
    id: 51,
    name: "Vieux Donjon",
    path: "D:\\Jeux\\Vieux Donjon\\donjon.exe",
    ignored: true,
    totalMs: 7_200_000,
    sessions: 3,
    source: null,
    sourceId: null,
    state: "ready",
  },
];

export const STATES: Record<string, State> = {
  playing: usualState("En jeu", {
    ...overviewOf(usual, live),
    status: { kind: "inGame", game: B },
  }),
  waiting: usualState(
    "En attente",
    withStatus({ kind: "waiting", suspended: null }, {
      games: [...calm(usual).games, ...toConfirm],
    }),
  ),
  suspended: usualState("En attente, session suspendue", {
    ...overviewOf(usual, live),
    status: { kind: "waiting", suspended: B },
  }),
  paused: usualState("En pause", withStatus({ kind: "paused" }, { paused: true })),
  locked: usualState("Suivi arrêté, session verrouillée", withStatus({ kind: "locked" })),
  asleep: usualState("Suivi arrêté, PC en veille", withStatus({ kind: "asleep" })),
  unidentified: usualState(
    "Jeu non identifiable",
    withStatus({ kind: "unidentified" }, { deniedUtcMs: Date.parse(`${TODAY}T19:00:00Z`) }),
  ),
  error: usualState(
    "Erreur de suivi",
    withStatus({
      kind: "error",
      message: "Les données locales ne sont pas accessibles (database is locked).",
    }),
  ),
  unreadable: {
    ...usualState("Données illisibles", calm(usual)),
    unreadable: "Les données locales ne sont pas accessibles (file is not a database).",
  },
  first: {
    name: "Premier lancement, jeux trouvés",
    history: [],
    since: TODAY,
    overview: { ...known, recent: [] },
  },
  nothing: {
    name: "Premier lancement, aucun jeu",
    history: [],
    since: TODAY,
    overview: calm([]),
  },
  empty: {
    name: "Période vide, données plus anciennes",
    history: older.filter(({ day }) => day < "2026-11-20"),
    since,
    overview: calm(older.filter(({ day }) => day < "2026-11-20")),
  },
  one: {
    name: "Un seul jeu",
    history: [at(11, A, 95), at(12, A, 140), at(13, A, 35)],
    since: "2026-12-11",
    overview: calm([at(11, A, 95), at(12, A, 140), at(13, A, 35)]),
  },
  short: {
    name: "Une session de 45 secondes",
    history: [at(13, A, 0.75)],
    since: TODAY,
    overview: calm([at(13, A, 0.75)]),
  },
  many: {
    name: "Plus de trois jeux",
    history: [...usual, at(9, D, 45), at(12, E, 65), at(13, D, 25)],
    since,
    overview: calm([...usual, at(9, D, 45), at(12, E, 65), at(13, D, 25)]),
  },
  long: {
    name: "Plus de 1 000 heures",
    history: [...invented("2026-01-01", TODAY, [A, B, C], 540), at(13, A, 1430)],
    since: "2026-01-01",
    overview: calm(invented("2026-01-01", TODAY, [A, B, C], 540)),
  },
  titles: (() => {
    const history = [
      ...week.map((one) =>
        one.game === B ? { ...one, game: LONG } : one.game === C ? { ...one, game: `${LONG} 2` } : one,
      ),
    ];
    return {
      name: "Titres très longs",
      history,
      since: "2026-12-07",
      overview: {
        ...overviewOf(history, { game: LONG, ms: 70 * 60_000 }),
        status: { kind: "inGame", game: LONG },
      },
    };
  })(),
};

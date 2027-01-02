import type { CardChoice, Overview, StartupState, Summary, Update } from "../api";
import type { Drawn } from "./art";
import * as cards from "./cards";
import { idOf, overviewOf, TODAY, type Played } from "./history";
import type { Scene } from "./pictures";

/** One entry of the selector, and `?state=` in the address. Add the states of
 *  a new screen here. Invented titles only. */
export interface State {
  name: string;
  history: Played[];
  since: string;
  overview: Overview;
  /** The data cannot be read: every command answers this. */
  unreadable?: string;
  /** What Windows says about opening Playprint with the session. */
  startup?: StartupState;
  /** Windows refuses to change it: every try answers this. */
  startupRefused?: string;
  /** "Actualiser" is refused: every try answers this. */
  refreshRefused?: string;
  /** What "Actualiser" finds in each store afterwards. */
  refreshed?: Overview["sources"];
  /** The nickname cannot be saved: every try answers this. */
  nicknameRefused?: string;
  /** "Voir les licences" is pressed, then the long notices with `all`. */
  licences?: "open" | "all";
  /** The buttons of "Tes données" to press on the way, and what each answers. */
  data?: DataState;
  /** What is known of new versions. Up to date otherwise. */
  update?: Partial<Update>;
  /** What "Mettre à jour" and "Vérifier maintenant" give. */
  updateRefused?: string;
  /** The share screen: what was hidden before, what to press, what answers. */
  share?: ShareState;
  /** The Rewind: what its figures answer, one question after the other. */
  rewind?: RewindState;
  /** "Quitter" was pressed near the clock: what closing would lose, and after how
   *  long everything is written at last. `againMs`: refused again after that. */
  closing?: { lostMs: number; savedAfterMs?: number; againMs?: number };
  /** Instead of the usual pictures, by title. */
  drawn?: Record<string, Drawn>;
}

/** An answer that is a text is a failure, `slow` never comes. */
export interface DataState {
  press: string[];
  save?: "slow" | (string & {});
  inspect?: "slow" | (string & {});
  restore?: "slow" | (string & {});
  erase?: "slow" | (string & {});
  backup?: Summary;
  /** The data opens, and part of it cannot be read. */
  broken?: boolean;
  copy?: string;
}

export interface RewindState {
  /** Then they come. `slow` never answers, another text is a refusal. */
  answers?: ("slow" | (string & {}))[];
  /** Windows asks for less movement. */
  still?: boolean;
}

/** `slow` never answers, another text is a refusal. */
export interface ShareState {
  hidden?: string[];
  choice?: Partial<CardChoice>;
  press?: string[];
  figures?: "slow" | (string & {});
  copy?: "slow" | (string & {});
  save?: "slow" | (string & {});
  /** The window of Windows is closed without a choice. */
  cancelled?: boolean;
  /** The choices cannot be kept. */
  keep?: string;
  /** Written in the field of the card. */
  nickname?: string;
  /** Pressed once Rust has the image, which leaves all the same. */
  meanwhile?: string[];
  /** Rust stops the image in time. */
  dropped?: boolean;
  /** Only one format went into the clipboard. */
  partly?: boolean;
  /** The figures that follow the first game hidden here never come. */
  stalled?: boolean;
}

const A = "Comète Zéro";
const B = "Les Îles de Verre";
const C = "Nocturne IV";
const D = "Petit Potager";
const E = "Rallye Boréal";
const F = "Fort Cendré";
const G = "Marée Haute";
const H = "Dérive Nord";
const LONG =
  "La Très Longue Chronique des Royaumes Oubliés du Nord : Édition Définitive Augmentée";

/** Where each one comes from, instead of the usual turn. */
export const STORES: Record<string, Overview["games"][number]["source"]> = {
  [A]: "steam",
  [B]: "battlenet",
  [C]: "battlenet",
  [D]: null,
  [E]: "steam",
  [F]: "epic",
  [G]: "steam",
  [H]: null,
};

/** Titles at the top or at the foot, wide pictures or not, and one game without
 *  any picture: what a real library mixes. */
export const DRAWN: Record<string, Drawn> = {
  [A]: { scene: "planet", title: "foot", wide: true },
  [B]: { scene: "islands", title: "top", ink: "#0d3b45", wide: true },
  [C]: { scene: "city", title: "foot", short: true },
  [D]: { scene: "garden", title: "foot", ink: "#3d5b34" },
  [E]: { scene: "rally", title: "top", wide: true },
  [F]: { scene: "fort", title: "foot" },
  [G]: { scene: "tide", title: "foot" },
  [LONG]: { scene: "planet", wide: true },
};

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
  { ...at(8, B, 102), hour: 21 },
  at(9, A, 40),
  at(9, C, 102),
  { ...at(10, B, 116), hour: 17.5 },
  at(11, A, 100),
  at(11, C, 88),
  { ...at(12, A, 151), hour: 22.5, breaks: [11] },
  { ...at(12, A, 0.3), hour: 20 },
  { ...at(12, B, 80), hour: 21, breaks: [6, 4] },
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

const older = invented("2025-10-04", "2026-12-06", [A, B, C, D, E, F, G, H], 210);
const usual = [...older, ...week];
const since = "2025-10-04";
const live = { game: B, ms: 70 * 60_000 };

const calm = (history: Played[]) => overviewOf(history, undefined, STORES);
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

const known = calm([A, B, C, D, H].map((game) => at(1, game, 0, 0)));

const FIRST = ["Vallée", "Cité", "Forge", "Marais", "Tour", "Route", "Jardin", "Port", "Mine", "Serre"];
const SECOND = [
  "de Brume", "d’Ardoise", "aux Corbeaux", "du Vieux Phare", "des Trois Ours", "de Sel",
  "sans Étoiles", "du Dernier Été", "de Cuivre", "aux Mille Pas", "des Deux Lunes",
  "de Verre Bleu", "du Silence", "des Marées", "de Papier", "aux Échos", "de Janvier",
  "du Colporteur", "des Hautes Herbes", "de Poussière", "du Passeur", "des Fougères",
  "de Craie", "aux Lucioles", "du Contre-Jour", "de Laine", "des Cimes", "de l’Étang",
  "du Grand Hiver", "aux Lanternes",
];
const SCENES: Scene[] = [
  "planet", "islands", "city", "garden", "rally", "fort", "tide", "white", "noise", "black",
];

/** A big library: half of it played, the rest detected, a few of each other kind. */
function library(name: string, size: number): State {
  const names = Array.from(
    { length: size },
    (_, index) => `${FIRST[index % FIRST.length]} ${SECOND[(Math.floor(index / FIRST.length) + index * 7) % SECOND.length]}`,
  );
  const played = names.slice(0, size / 2);
  const history = played.flatMap((game, index) =>
    Array.from({ length: 1 + ((index * 5) % 4) }, (_, turn): Played => {
      const day = Date.parse("2026-12-12") - (index * 1.3 + turn * 9) * 86_400_000;
      return {
        day: new Date(day).toISOString().slice(0, 10),
        game,
        minutes: 20 + ((index * 37 + turn * 53) % 200),
      };
    }),
  );
  const overview = calm(history);
  overview.games.forEach((game, index) => {
    if (index % 9 === 5) game.state = "uninstalled";
  });
  const sources = ["steam", "steam", "epic", "steam", "battlenet"] as const;
  names.slice(size / 2).forEach((title, index) => {
    const source = sources[index % sources.length] ?? "steam";
    overview.games.push({
      id: idOf(title),
      name: title,
      path: `D:\\Jeux\\${title}`,
      ignored: index % 11 === 4,
      totalMs: 0,
      sessions: 0,
      lastPlayedUtcMs: null,
      source,
      sourceId: String(index),
      state: index % 8 === 1 && index < 60 ? "confirm" : "ready",
    });
  });
  const drawn = Object.fromEntries(
    names.flatMap((title, index): [string, Drawn][] => {
      const scene = SCENES[(index * 3) % SCENES.length];
      if (!scene || index % 6 === 4) return [];
      const ink = scene === "white" || scene === "garden" ? "#20262e" : "#ffffff";
      return [[title, { scene, title: index % 3 ? "foot" : "top", ink, wide: index % 2 === 0 }]];
    }),
  );
  return { name, history, since, overview, drawn };
}

const alone = (name: string, history: Played[], change: Partial<Overview["games"][number]> = {}): State => {
  const overview = calm(history);
  const [first, ...rest] = overview.games;
  return {
    name,
    history,
    since,
    overview: { ...overview, games: first ? [{ ...first, ...change }, ...rest] : [] },
  };
};

const HARD: Record<string, Drawn> = {
  "Page Blanche": { scene: "white", wide: true, title: "foot", ink: "#d9d9d9" },
  "Nuit Totale": { scene: "black", wide: true },
  "Grand Bazar": { scene: "noise", wide: true, title: "top" },
  "Image Perdue": { scene: "planet", wide: true, broken: true },
  "Seulement Large": { scene: "rally", cover: false, wide: true },
};
const hard = Object.keys(HARD).map((game, index) => at(13 - index, game, 150 - index * 20));
const toConfirm: Overview["games"] = [
  {
    id: 50,
    name: "Lune Rousse",
    path: "D:\\Jeux\\Lune Rousse",
    ignored: false,
    totalMs: 0,
    sessions: 0,
    lastPlayedUtcMs: null,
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
    lastPlayedUtcMs: Date.parse("2026-08-04T20:00:00"),
    source: null,
    sourceId: null,
    state: "ready",
  },
];

/** A new installation: nothing is looked at, nothing was played. */
const newcomer = (
  name: string,
  overview: Overview,
  firstLaunch: Overview["firstLaunch"],
  drawn = DRAWN,
): State => ({
  name,
  history: [],
  since: TODAY,
  overview: {
    ...overview,
    recent: [],
    active: false,
    firstLaunch,
    status: { kind: "inactive" },
  },
  drawn,
});

/** 60 titles that the stores found and that nobody played yet. */
const found60 = (() => {
  const { overview, drawn } = library("", 60);
  const games = overview.games.map((game, index): Overview["games"][number] => ({
    ...game,
    ignored: false,
    totalMs: 0,
    sessions: 0,
    lastPlayedUtcMs: null,
    state: index % 13 === 7 ? "confirm" : "ready",
  }));
  const sources = overview.sources.map((source) => ({
    ...source,
    state: "ready" as const,
    found: games.filter((game) => game.source === source.source).length,
  }));
  return { overview: { ...overview, totalMs: 0, games, sources }, drawn };
})();

const noStore: Overview = {
  ...calm([]),
  sources: calm([]).sources.map((source) => ({ ...source, state: "missing", found: 0 })),
};

const HOUR = 3_600_000;
const BACKUP: Summary = {
  madeUtcMs: Date.parse("2026-12-06T21:05:00"),
  games: 8,
  totalMs: 714.85 * HOUR,
  sessions: 628,
  lastUtcMs: Date.parse("2026-12-06T20:10:00"),
};
const COPY =
  "C:\\Users\\Zoé\\AppData\\Local\\Playprint\\copies\\Avant restauration 2026-12-10 18h42m07.playprint";
const RESTORE = ["#restore-data"];
const RECOVER = ["#recover-data"];
const dataState = (name: string, data: DataState, overview = calm(usual)): State => ({
  ...usualState(`Données : ${name}`, overview),
  data,
});

/** The database refuses what was just played. */
const refusing: Overview = {
  ...overviewOf(usual, live, STORES),
  status: {
    kind: "error",
    message: "Les données locales ne sont pas accessibles (le disque est plein).",
  },
};
const NOT_IN_A_BACKUP =
  "Playprint n'arrive pas à enregistrer tes dernières heures de jeu : elles manqueraient dans la sauvegarde, qui n'a pas été faite. Réessaie dans un instant. Si ton disque est plein, libère un peu de place.";

const closingState = (name: string, closing: NonNullable<State["closing"]>): State => ({
  ...usualState(`Fermeture : ${name}`, refusing),
  closing,
});

const unreadableState = (name: string, data: DataState): State => ({
  ...dataState(name, data),
  unreadable: "Les données locales ne sont pas accessibles (le fichier est abîmé).",
});

const NEW = {
  version: "9.1.0",
  notes: ["Un récapitulatif de ton année", "La recherche des jeux est plus rapide"],
};
const MEGA = 1_000_000;
const updateState = (
  name: string,
  update: Partial<Update>,
  more: Partial<State> = {},
): State => ({ ...usualState(`Mise à jour : ${name}`, calm(usual)), update, ...more });
const available = { phase: { kind: "available" }, offer: NEW } as const;
const failed = (name: string, failure: string) =>
  updateState(name, { ...available, failure }, { updateRefused: failure });
const unchecked = (name: string, failure: string) =>
  updateState(name, { phase: { kind: "idle" }, failure }, { updateRefused: failure });
const several = [...usual, at(9, D, 45), at(12, E, 65), at(13, D, 25)];
const shareState = (name: string, share: ShareState, history = several, nickname: string | null = "Zoé"): State => ({
  name: `Partage : ${name}`,
  history,
  since,
  overview: { ...calm(history), nickname },
  share,
});
const COPY_IMAGE = ["#copy-image"];
const SAVE_IMAGE = ["#save-image"];
const HIDE = [`.share-games [title="${A}"]`];

/** The usual year of the shared card, until today, after a first partial one. */
const { invented: seasonal, seasons, slowly, MANY } = cards;
const THIS_YEAR = { ...cards.YEAR, to: TODAY };
const yearWith = (size: number) => seasonal(THIS_YEAR, MANY.slice(0, size), slowly, seasons, 170);
const twelve = [
  ...seasonal({ from: since, to: "2025-12-31", unit: "month" }, MANY.slice(0, 5), slowly, seasons, 170),
  ...yearWith(12),
  // Each one at least once.
  ...MANY.slice(0, 12).map((game, index): Played => ({
    day: `2026-${String(1 + (index % 11)).padStart(2, "0")}-17`,
    game,
    minutes: 40 + index * 5,
  })),
];
const nights = yearWith(3);
const rewindState = (
  name: string,
  history: Played[],
  more: Partial<Pick<State, "rewind" | "share" | "since" | "overview">> = {},
): State => ({
  name: `Rewind : ${name}`,
  history,
  since: history.reduce((first, { day }) => (day < first ? day : first), TODAY),
  overview: { ...calm(history), nickname: "Zoé" },
  drawn: { ...DRAWN, ...cards.drawn },
  ...more,
});
const retitled = (titles: Record<string, string>) =>
  nights.map((one) => ({ ...one, game: titles[one.game] ?? one.game }));

export const STATES: Record<string, State> = {
  playing: usualState("En jeu", {
    ...overviewOf(usual, live, STORES),
    status: { kind: "inGame", game: B },
  }),
  // The pictures of the README, in `docs/images`: no game has a cover.
  readme: {
    ...usualState("Captures du README", {
      ...overviewOf(usual, live, STORES),
      status: { kind: "inGame", game: B },
      nickname: "Zoé",
    }),
    drawn: {},
  },
  waiting: usualState(
    "En attente",
    withStatus({ kind: "waiting", suspended: null }, {
      games: [...calm(usual).games, ...toConfirm],
    }),
  ),
  suspended: usualState("En attente, session suspendue", {
    ...overviewOf(usual, live, STORES),
    status: { kind: "waiting", suspended: B },
  }),
  paused: usualState("En pause", withStatus({ kind: "paused" }, { paused: true })),
  locked: usualState("Suivi arrêté, session verrouillée", withStatus({ kind: "locked" })),
  asleep: usualState("Suivi arrêté, PC en veille", withStatus({ kind: "asleep" })),
  unidentified: usualState(
    "Jeu non identifiable",
    withStatus({ kind: "unidentified" }, { deniedUtcMs: Date.parse(`${TODAY}T19:00:00`) }),
  ),
  error: usualState(
    "Erreur de suivi",
    withStatus({
      kind: "error",
      message: "Les données locales ne sont pas accessibles (un autre programme les utilise).",
    }),
  ),
  unreadable: {
    ...usualState("Données illisibles", calm(usual)),
    unreadable: "Les données locales ne sont pas accessibles (le fichier est abîmé).",
  },
  welcome: newcomer("Premier lancement, bienvenue", known, "welcome"),
  welcomeGames: newcomer("Premier lancement, mes jeux", known, "games"),
  welcomeBackground: newcomer("Premier lancement, en arrière-plan", known, "background"),
  welcomeNoStore: newcomer("Premier lancement, aucune boutique", noStore, "games"),
  welcomeSearching: newcomer(
    "Premier lancement, recherche en cours",
    { ...calm([]), sources: [], detecting: true },
    "games",
  ),
  welcome60: newcomer("Premier lancement, 60 jeux", found60.overview, "games", found60.drawn),
  inactive: newcomer("Suivi non activé", known, null),
  licences: { ...usualState("Licences", calm(usual)), licences: "open" },
  licencesAll: { ...usualState("Licences : tout", calm(usual)), licences: "all" },
  refreshRefused: {
    ...usualState("Actualisation refusée", calm(usual)),
    refreshRefused: "La recherche des jeux n’a pas pu être lancée.",
  },
  refreshUnreadable: {
    ...usualState("Actualisation, Steam illisible", calm(usual)),
    refreshed: calm(usual).sources.map((source) =>
      source.source === "steam" ? { ...source, state: "unreadable" } : source,
    ),
  },
  startupRefused: {
    ...usualState("Démarrage refusé", calm(usual)),
    startupRefused:
      "Windows n'a pas accepté ce changement. Réessaie dans un instant.",
  },
  startupBlocked: {
    ...usualState("Démarrage désactivé dans Windows", calm(usual)),
    startup: "blocked",
  },
  nickname: usualState("Pseudo", { ...calm(usual), nickname: "Zoé" }),
  nicknameRefused: {
    ...usualState("Pseudo impossible à enregistrer", { ...calm(usual), nickname: "Zoé" }),
    nicknameRefused: "Les données locales ne sont pas accessibles (un autre programme les utilise).",
  },
  longNickname: usualState("Pseudo long", {
    ...calm(usual),
    nickname: "🦊 Capitaine Éléonore du Vent d",
  }),
  first: {
    name: "Première visite, jeux trouvés",
    history: [],
    since: TODAY,
    overview: { ...known, recent: [] },
  },
  nothing: {
    name: "Première visite, aucun jeu",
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
  pictures: {
    name: "Images difficiles",
    history: hard,
    since,
    overview: calm(hard),
    drawn: HARD,
  },
  library60: library("60 jeux", 60),
  library300: library("300 jeux", 300),
  single: alone("Une seule session", [{ ...at(12, A, 80), hour: 21 }]),
  marathon: alone("Une session de 31 heures", [
    { ...at(11, A, 31 * 60), hour: 9.5, breaks: [45, 20, 70, 15] },
  ]),
  sessions5000: alone(
    "5 000 sessions",
    Array.from({ length: 5000 }, (_, index): Played => ({
      day: new Date(Date.parse(TODAY) - Math.floor(index / 5) * 86_400_000)
        .toISOString()
        .slice(0, 10),
      game: A,
      minutes: index % 17 === 3 ? 0.4 : 12 + ((index * 31) % 90),
      hour: 8 + (index % 5) * 3,
      ...(index % 6 === 0 && { breaks: [5] }),
    })),
  ),
  uninstalled: alone("Jeu désinstallé", usual, { state: "uninstalled" }),
  launcher: alone("Launcher ajouté auparavant", usual, {
    state: "launcher",
    launcher: "Battle.net",
    source: null,
    sourceId: null,
    path: "D:\\Battle.net\\Battle.net.exe",
  }),
  ignored: alone("Jeu ignoré", usual, { ignored: true }),
  dataIdle: dataState("au repos", { press: [] }),
  dataSaving: dataState("sauvegarde en cours", { press: ["#save-data"], save: "slow" }),
  dataSaved: dataState("sauvegardé", { press: ["#save-data"] }),
  dataSaveRefused: dataState("sauvegarde impossible", {
    press: ["#save-data"],
    save: "Il n'y a plus assez de place sur ce disque.",
  }),
  dataReading: dataState("vérification en cours", { press: RESTORE, inspect: "slow" }),
  dataNotBackup: dataState("autre fichier", {
    press: RESTORE,
    inspect:
      "Ce fichier n'est pas une sauvegarde de Playprint. Choisis un fichier « .playprint ».",
  }),
  dataDamaged: dataState("sauvegarde abîmée", {
    press: RESTORE,
    inspect: "Cette sauvegarde est incomplète ou abîmée. Choisis-en une autre.",
  }),
  dataNewer: dataState("sauvegarde plus récente", {
    press: RESTORE,
    inspect:
      "Cette sauvegarde vient d'une version plus récente de Playprint. Installe la dernière version pour la restaurer.",
  }),
  dataTooLarge: dataState("fichier trop gros", {
    press: RESTORE,
    inspect: "Ce fichier est bien trop gros pour être une sauvegarde de Playprint.",
  }),
  dataSilent: dataState("disque muet", {
    press: RESTORE,
    inspect:
      "Ce disque ne répond pas. S'il est sur le réseau, vérifie qu'il est allumé et connecté, puis réessaie.",
  }),
  dataCompare: dataState(
    "comparaison, en jeu",
    { press: RESTORE, backup: BACKUP },
    { ...overviewOf(usual, live, STORES), status: { kind: "inGame", game: B } },
  ),
  dataCompareMore: dataState("comparaison, sauvegarde plus complète", {
    press: RESTORE,
    backup: { ...BACKUP, totalMs: 4_321 * HOUR, sessions: 2_345, games: 41 },
  }),
  dataRestoring: dataState("restauration en cours", {
    press: [...RESTORE, "#confirm-restore"],
    backup: BACKUP,
    restore: "slow",
  }),
  dataRestored: dataState("restauré", {
    press: [...RESTORE, "#confirm-restore"],
    backup: BACKUP,
  }),
  dataRestoreRefused: dataState("restauration impossible", {
    press: [...RESTORE, "#confirm-restore"],
    backup: BACKUP,
    restore:
      "La copie de tes données actuelles n'a pas pu être faite. Il n'y a plus assez de place sur ce disque.",
  }),
  dataSaveWaiting: dataState(
    "sauvegarde refusée, des heures attendent",
    { press: ["#save-data"], save: NOT_IN_A_BACKUP },
    refusing,
  ),
  dataEraseWaiting: dataState(
    "sauvegarde refusée avant d’effacer",
    { press: ["#erase-data", "#save-first"], save: NOT_IN_A_BACKUP },
    refusing,
  ),
  dataRestoreWaiting: dataState(
    "en partie illisibles, des heures attendent",
    {
      press: [...RESTORE, "#confirm-restore"],
      backup: BACKUP,
      broken: true,
      restore:
        "Playprint n'arrive pas à enregistrer 2\u00a0h 14\u00a0min de jeu, et cette restauration perdrait ce temps. Pour l'accepter, clique sur Quitter dans l'icône près de l'horloge, puis sur « Quitter quand même ». Rouvre Playprint et recommence avant de jouer.",
    },
    refusing,
  ),
  dataCopy: dataState("copie de sécurité gardée", { press: [], copy: COPY }),
  dataErase: dataState("effacement à confirmer", { press: ["#erase-data"] }),
  dataEraseSaved: dataState("sauvegardé avant d’effacer", {
    press: ["#erase-data", "#save-first"],
  }),
  dataErasing: dataState("effacement en cours", {
    press: ["#erase-data", "#confirm-erase"],
    erase: "slow",
  }),
  dataEraseRefused: dataState("effacement refusé", {
    press: ["#erase-data", "#confirm-erase"],
    erase: "Windows n'a pas accepté ce changement. Réessaie dans un instant.",
  }),
  dataUnreadable: unreadableState("illisibles", { press: [] }),
  dataUnreadableRefused: unreadableState("illisibles, sauvegarde abîmée", {
    press: RECOVER,
    inspect: "Cette sauvegarde est incomplète ou abîmée. Choisis-en une autre.",
  }),
  dataUnreadableHeld: unreadableState("retenues par un autre programme", {
    press: RECOVER,
    inspect:
      "Tes données actuelles ne peuvent pas être vérifiées pour l'instant (un autre programme les utilise). Attends un peu, puis réessaie.",
  }),
  dataUnreadableCompare: unreadableState("illisibles, comparaison", {
    press: RECOVER,
    backup: BACKUP,
  }),
  dataUnreadableLocked: unreadableState("illisibles, fichier retenu", {
    press: [...RECOVER, "#confirm-restore"],
    backup: BACKUP,
    restore:
      "Un fichier est encore utilisé par un autre programme : la restauration n'est pas terminée. Quitte Playprint puis rouvre-le, elle finira toute seule.",
  }),
  dataRecovered: unreadableState("illisibles, remplacées", {
    press: [...RECOVER, "#confirm-restore"],
    backup: BACKUP,
  }),
  updateNotice: updateState("à dire une fois", {
    phase: { kind: "idle" },
    automatic: null,
    lastCheckUtcMs: null,
  }),
  updateOff: updateState("vérification désactivée", {
    phase: { kind: "idle" },
    automatic: false,
  }),
  updateNever: updateState("jamais vérifiée", {
    phase: { kind: "idle" },
    lastCheckUtcMs: null,
  }),
  updateWaiting: updateState(
    "en attente du suivi",
    { phase: { kind: "idle" }, waiting: true, lastCheckUtcMs: null },
    {
      overview: {
        ...overviewOf(usual, live, STORES),
        active: false,
        status: { kind: "inactive" },
      },
    },
  ),
  updateNone: updateState("à jour", {}),
  updateChecking: updateState("recherche en cours", { checking: true }),
  updateAvailable: updateState("disponible", available),
  updateLongNotes: updateState("disponible, notes longues", {
    ...available,
    offer: {
      version: "10.12.3",
      notes: [
        "Playprint reconnaît maintenant les jeux dont le fichier change à chaque mise à jour, et te demande lequel choisir seulement s’il ne peut pas le savoir…",
        "Le graphique de l’année est plus lisible",
        "Une session coupée par une mise en veille garde la bonne durée",
        "Les images arrivent plus vite",
        "Les titres très longs ne débordent plus",
        "Des corrections",
      ],
    },
  }),
  updateNoNotes: updateState("disponible, sans notes", {
    ...available,
    offer: { version: "9.1.0", notes: [] },
  }),
  updatePostponed: updateState("plus tard", { ...available, postponed: true }),
  updateDownloading: updateState("téléchargement", {
    ...available,
    phase: { kind: "downloading", received: 1.7 * MEGA, total: 4 * MEGA },
  }),
  updateUnknownSize: updateState("téléchargement, taille inconnue", {
    ...available,
    phase: { kind: "downloading", received: 1.7 * MEGA, total: null },
  }),
  updateCancelled: updateState("annulée", { ...available, cancelled: true }),
  updateInGame: updateState(
    "disponible, en jeu (rien ne s’affiche)",
    available,
    {
      overview: {
        ...overviewOf(usual, live, STORES),
        status: { kind: "inGame", game: B },
      },
      updateRefused: `${B} était ouvert, la mise à jour n'a pas été lancée. Ferme ton jeu, puis réessaie.`,
    },
  ),
  updateGameOpen: failed(
    "refusée, jeu ouvert",
    `${B} était ouvert, la mise à jour n'a pas été lancée. Ferme ton jeu, puis réessaie.`,
  ),
  updateReady: updateState("prête", { ...available, phase: { kind: "ready" } }),
  updateReadyGameOpen: updateState("prête, jeu ouvert", {
    ...available,
    phase: { kind: "ready" },
    failure: `${B} était ouvert, la mise à jour n'a pas été lancée. Ferme ton jeu, puis réessaie.`,
  }),
  updateInstalling: updateState("installation", {
    ...available,
    phase: { kind: "installing" },
  }),
  updateOffline: unchecked(
    "sans connexion",
    "GitHub ne répond pas. Vérifie ta connexion Internet, puis réessaie.",
  ),
  updateUnavailable: unchecked(
    "GitHub indisponible",
    "GitHub ne donne pas la nouvelle version pour l'instant. Réessaie plus tard.",
  ),
  updateUnreadable: unchecked(
    "réponse illisible",
    "La réponse de GitHub n'est pas lisible. Réessaie plus tard.",
  ),
  updateCut: failed(
    "téléchargement coupé",
    "Le téléchargement s'est interrompu. Réessaie dans un instant.",
  ),
  updateForged: failed(
    "fichier refusé",
    "Le fichier reçu n'est pas une version authentique de Playprint. Il n'a pas été gardé.",
  ),
  updateFull: failed("disque plein", "Il n'y a plus assez de place sur ce disque."),
  updateRefused: updateState("installation refusée", {
    ...available,
    phase: { kind: "ready" },
    failure: "Windows n'a pas lancé l'installation. Réessaie dans un instant.",
  }),
  updateLingers: updateState("installateur encore là", {
    ...available,
    phase: { kind: "ready" },
    failure: "L'installateur n'a pas pu être arrêté. Rien n'a changé : ferme-le avant de réessayer.",
  }),
  updateImage: updateState("image en cours", {
    ...available,
    phase: { kind: "ready" },
    failure:
      "Une image est encore en train d'être copiée ou enregistrée. La mise à jour n'a pas été lancée : réessaie dans un instant.",
  }),
  updateStopped: updateState("installation arrêtée", {
    ...available,
    phase: { kind: "ready" },
    failure:
      "L'installation s'est arrêtée avant de commencer. Rien n'a changé, réessaie dans un instant.",
  }),
  updateElsewhere: updateState("dossier d’un autre programme", {
    ...available,
    phase: { kind: "ready" },
    failure:
      "Le dossier de Playprint contient aussi un autre programme. La mise à jour n'a rien changé.",
  }),
  updateUnsure: failed(
    "programmes illisibles",
    "Windows ne dit pas si un jeu est ouvert, la mise à jour attend. Ferme tes jeux, puis réessaie.",
  ),
  updateDone: updateState("faite", {
    phase: { kind: "idle" },
    outcome: { kind: "updated", version: "9.1.0" },
  }),
  updateNotInstalled: updateState("non installée", {
    phase: { kind: "idle" },
    outcome: { kind: "notInstalled", version: "9.1.0" },
  }),
  dataUnfinished: {
    ...usualState("Données : effacement à finir", calm(usual)),
    unreadable:
      "Un fichier est encore utilisé par un autre programme : l'effacement n'est pas terminé. Quitte Playprint puis rouvre-le, il finira tout seul.",
  },
  closingLost: closingState("des heures seraient perdues", { lostMs: 2.24 * HOUR }),
  closingLostShort: closingState("des secondes seraient perdues", { lostMs: 18_000 }),
  closingLostExact: closingState("à la seconde près", { lostMs: 119_000 }),
  closingFreed: closingState("enregistrées après trois secondes", { lostMs: 2.24 * HOUR, savedAfterMs: 3_000 }),
  closingSaved: closingState("tout est enregistré", { lostMs: 0 }),
  closingAgain: closingState("enregistrées, puis refusées en quittant", { lostMs: 0, againMs: 12_000 }),
  closingOverDialog: {
    ...closingState("par-dessus une autre question (Réglages)", { lostMs: 42 * 60_000 }),
    data: { press: ["#erase-data"] },
  },
  closingFirst: {
    ...newcomer("Fermeture : pendant le premier lancement", known, "games"),
    closing: { lostMs: 18_000 },
  },
  shareUsual: shareState("habituel", {}),
  sharePlaying: {
    ...shareState("en jeu", {}),
    overview: {
      ...overviewOf(several, live, STORES),
      nickname: "Zoé",
      status: { kind: "inGame", game: B },
    },
  },
  shareMany: { ...library("Partage : beaucoup de jeux", 60), share: {} },
  shareHidden: shareState("un jeu masqué", { hidden: [A] }),
  shareAllHidden: shareState("tout masqué", { hidden: [A, B, C, D, E, F] }),
  shareNoNickname: shareState("sans pseudo", { choice: { withNickname: false } }),
  shareUnnamed: shareState("pseudo jamais choisi", {}, several, null),
  shareNoCovers: shareState("sans images", { choice: { covers: false } }),
  shareCopying: shareState("copie en cours", { press: COPY_IMAGE, copy: "slow" }),
  shareCopied: shareState("copiée", { press: COPY_IMAGE }),
  shareCopyRefused: shareState("copie impossible", {
    press: COPY_IMAGE,
    copy: "Une autre application utilise le presse-papiers. Réessaie dans un instant, ou enregistre l'image.",
  }),
  shareSaved: shareState("enregistrée", { press: SAVE_IMAGE }),
  shareSaveCancelled: shareState("enregistrement annulé", { press: SAVE_IMAGE, cancelled: true }),
  shareSaveRefused: shareState("enregistrement impossible", {
    press: SAVE_IMAGE,
    save: "Il n'y a plus assez de place sur ce disque.",
  }),
  shareUnkept: shareState("choix impossible à garder", {
    press: ["#with-covers"],
    keep: "Les données locales ne sont pas accessibles (un autre programme les utilise).",
  }),
  shareDropped: shareState("copie arrêtée par un changement", {
    press: COPY_IMAGE,
    meanwhile: HIDE,
    dropped: true,
  }),
  shareLate: shareState("copiée avant le changement", {
    press: COPY_IMAGE,
    meanwhile: [...HIDE, "#with-covers"],
  }),
  shareSaveLate: shareState("enregistrée avant le changement", {
    press: SAVE_IMAGE,
    meanwhile: HIDE,
  }),
  sharePartly: shareState("copiée en un seul format", { press: COPY_IMAGE, partly: true }),
  shareTaken: shareState("un fichier du même nom", {
    press: SAVE_IMAGE,
    save: "« Playprint semaine.png » existe déjà dans ce dossier et n'a pas été remplacé. Enregistre l'image sous un autre nom.",
  }),
  shareStalled: shareState("jeu masqué, chiffres en attente", { press: HIDE, stalled: true }),
  shareFull: {
    ...library("Partage : tous les messages", 60),
    share: {
      hidden: [A, B],
      nickname: "Un pseudo beaucoup trop long pour elle",
      press: COPY_IMAGE,
      meanwhile: ["#with-covers"],
      keep: "Les données locales ne sont pas accessibles (un autre programme les utilise).",
    },
  },
  shareUpdate: { ...shareState("nouvelle version", {}), update: available },
  shareUpdateFull: {
    ...library("Partage : tous les messages, et une image qui retient la mise à jour", 60),
    share: { hidden: [A, B], press: COPY_IMAGE, copy: "slow" },
    update: {
      ...available,
      phase: { kind: "ready" },
      failure:
        "Une image est encore en train d'être copiée ou enregistrée. La mise à jour n'a pas été lancée : réessaie dans un instant.",
    },
  },
  shareUnread: shareState("chiffres illisibles", {
    figures: "Les données locales ne sont pas accessibles (un autre programme les utilise).",
  }),
  shareLoading: shareState("chiffres en attente", { figures: "slow" }),
  shareNothing: shareState("rien sur la période", {}, older.filter(({ day }) => day < "2026-11-20")),
  rewindUsual: rewindState("année habituelle, 12 jeux", twelve),
  rewindPlaying: rewindState("en jeu", twelve, {
    overview: { ...overviewOf(twelve, live, STORES), status: { kind: "inGame", game: B } },
  }),
  rewindForty: rewindState("40 jeux", [
    ...seasonal(THIS_YEAR, MANY, (rank) => (rank < 3 ? 6 - rank : 0.4), seasons, 170),
    ...MANY.map((game, index): Played => ({
      day: `2026-${String(1 + (index % 11)).padStart(2, "0")}-15`,
      game,
      minutes: 30,
    })),
  ]),
  rewindOne: rewindState("un seul jeu", nights.map((one) => ({ ...one, game: A }))),
  rewindTwo: rewindState("deux jeux", nights.map((one) => (one.game === C ? { ...one, game: A } : one))),
  rewindTwoDays: rewindState("deux jours, sans anecdote", [at(12, A, 134), at(12, B, 52), at(13, A, 167)]),
  rewindDay: rewindState("un seul jour", [at(13, A, 47)]),
  rewindPartial: rewindState("année partielle", yearWith(6).filter(({ day }) => day >= "2026-08-21")),
  rewindThousands: rewindState(
    "3 000 heures",
    seasonal(THIS_YEAR, MANY.slice(0, 5), slowly, () => 1, 480),
  ),
  rewindTitles: rewindState(
    "titres très longs",
    retitled({ [A]: LONG, [B]: "Anticonstitutionnellementissimement", [C]: `${LONG} 2` }),
  ),
  rewindScripts: rewindState(
    "emoji et autres écritures",
    retitled({ [A]: "🚀 Fusée 🛰️ Party 🎉", [B]: "星の海を渡る長い長い旅の物語", [C]: "مدينة الضباب القديمة" }),
  ),
  rewindHidden: rewindState("un jeu masqué au partage", twelve, { share: { hidden: [A] } }),
  rewindAllHidden: rewindState("tout masqué au partage", twelve, { share: { hidden: MANY.slice(0, 12) } }),
  rewindStill: rewindState("mouvements réduits", twelve, { rewind: { still: true } }),
  rewindEmpty: rewindState("jamais joué", []),
  rewindUpdate: {
    ...rewindState("nouvelle version prête, à retrouver en partant", twelve),
    update: { ...available, phase: { kind: "ready" } },
  },
  rewindUpdateDone: {
    ...rewindState("mise à jour faite, à retrouver en partant", twelve),
    update: { phase: { kind: "idle" }, outcome: { kind: "updated", version: "9.1.0" } },
  },
  rewindUpdateEmpty: { ...rewindState("jamais joué, nouvelle version", []), update: available },
  rewindAhead: rewindState("horloge corrigée, rien à montrer", [{ day: "2027-01-01", game: A, minutes: 90 }]),
  rewindInactive: newcomer("Rewind : suivi non activé", known, null),
  rewindRefused: rewindState("illisible, puis réessayé", twelve, {
    rewind: { answers: ["Les données locales ne sont pas accessibles (un autre programme les utilise)."] },
  }),
  rewindLoading: rewindState("chiffres en attente, puis réessayé", twelve, { rewind: { answers: ["slow"] } }),
};

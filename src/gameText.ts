import type { Game, OpenWindow, SourceRow } from "./api";
import { nameFromPath } from "./format";

const SOURCES: Record<SourceRow["source"], string> = {
  steam: "Steam",
  epic: "Epic Games",
  battlenet: "Battle.net (World of Warcraft et Diablo IV)",
};

const plural = (count: number, one: string, many: string) =>
  `${count} ${count > 1 ? many : one}`;

/** What the last detection found in one store, in words. */
export function sourceLine(row: SourceRow): string {
  const line = stateLine(row);
  return row.network === 0
    ? line
    : `${line} Les jeux installés sur un disque réseau ne sont pas recherchés. Tu peux les ajouter à la main avec « Ajouter un jeu ».`;
}

function stateLine(row: SourceRow): string {
  const name = SOURCES[row.source];
  const found =
    row.found === 0
      ? "aucun jeu installé trouvé"
      : plural(row.found, "jeu trouvé", "jeux trouvés");
  switch (row.state) {
    case "ready":
      return `${name} : ${found}.`;
    case "missing":
      return `${name} : pas trouvé sur ce PC.`;
    case "partial":
      return `${name} : ${found}. ${plural(row.unread, "élément n’a pas pu être lu", "éléments n’ont pas pu être lus")} (fichier abîmé, en cours d’écriture ou disque absent). Les jeux déjà connus restent suivis. Réessaie avec « Actualiser ».`;
    case "unreadable":
      return `${name} : ses fichiers ne peuvent pas être lus pour l’instant. Les jeux déjà connus restent suivis. Réessaie avec « Actualiser ».`;
    case "unsaved":
      return `${name} : les jeux trouvés n’ont pas pu être enregistrés. Réessaie avec « Actualiser ».`;
  }
}

export type Group = "confirm" | "followed" | "ignored";

export function groupOf(game: Game): Group {
  if (game.ignored) return "ignored";
  return game.state === "confirm" || game.state === "shared"
    ? "confirm"
    : "followed";
}

export const isPlayed = (game: Game) => game.sessions > 0;

/** Whether a game that is no longer ignored counts again: a launcher never does. */
export const isFollowedAgain = (game: Game, overview: { active: boolean }) =>
  overview.active && game.state !== "launcher";

export type Origin = SourceRow["source"] | "manual";

export const originOf = (game: Game): Origin => game.source ?? "manual";

/** Short: it stands beside the title of the game. */
export const ORIGINS: Record<Origin, string> = {
  steam: "Steam",
  epic: "Epic",
  battlenet: "Battle.net",
  manual: "Manuel",
};

/** Where a game comes from and what is known about it. */
export function gameLine(game: Game): string {
  const origin = ORIGINS[originOf(game)];
  switch (game.state) {
    case "confirm":
    case "shared":
      return `${origin} · à confirmer, rien n’est compté`;
    case "uninstalled":
      return `${origin} · désinstallé`;
    case "launcher":
      return `${origin} · launcher, non compté`;
    case "ready":
      return isPlayed(game)
        ? origin
        : game.source === null
          ? "Ajouté à la main"
          : `${origin} · détecté`;
  }
}

export function question(game: Game): string {
  return game.state === "shared"
    ? "Ce jeu partage son dossier avec un autre jeu détecté. Choisis son fichier, ou ignore l’autre jeu."
    : "Playprint n’est pas sûr du programme à compter dans ce dossier. Choisis le fichier du jeu : la réponse est retenue.";
}

/** The name of the detected game this window belongs to, else its title. */
export function proposeName(window: OpenWindow, games: Game[]): string {
  const path = window.path.toLowerCase();
  const detected = games.find((game) => {
    const known = game.path.toLowerCase();
    return path === known || path.startsWith(`${known}\\`);
  });
  const name = detected?.name ?? (window.title || nameFromPath(window.path));
  return name.slice(0, 80).trim();
}

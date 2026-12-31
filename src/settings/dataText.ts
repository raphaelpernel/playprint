import type { Overview, Summary } from "../api";
import { count, hourText, localDay, longDay, shortDuration } from "../format";

/** `VaultError::Unfinished` in Rust: the data is neither there nor all gone. */
export const UNFINISHED = "l'effacement n'est pas terminé";

/** `VaultError::Waiting`: what replaces the data is decided, not in place yet. */
export const WAITING = "la restauration n'est pas terminée";

/** `StoreError::NewerDatabase`: this data is good, for another Playprint. */
const NEWER = "Tes données viennent d'une version plus récente";

/** Whether a backup may take the place of data that gives this error. */
export const canRecover = (error: string) =>
  !error.includes(NEWER) && !error.includes(UNFINISHED);

const two = (value: number) => String(value).padStart(2, "0");

/** Dated to the minute, so that a new backup does not offer to replace the last. */
export function backupName(now: Date): string {
  const time = `${two(now.getHours())}h${two(now.getMinutes())}`;
  return `Sauvegarde Playprint ${localDay(now.getTime())} ${time}.playprint`;
}

/** "12 décembre 2026 à 21 h 05" */
export const madeAt = (utcMs: number) =>
  `${longDay(localDay(utcMs))} à ${hourText(utcMs)}`;

export type Held = Omit<Summary, "madeUtcMs">;

/** What is there now, counted like a backup: the games that have hours. */
export function heldNow(overview: Overview): Held {
  const played = overview.games.filter((game) => game.sessions > 0);
  const last = played.flatMap((game) => game.lastPlayedUtcMs ?? []);
  return {
    games: played.length,
    totalMs: overview.totalMs,
    sessions: played.reduce((sum, game) => sum + game.sessions, 0),
    lastUtcMs: last.length > 0 ? Math.max(...last) : null,
  };
}

/** "18 h 42 de jeu, 12 sessions et 3 jeux joués" */
export const heldText = ({ totalMs, sessions, games }: Held) =>
  `${shortDuration(totalMs)} de jeu, ${count(sessions, "session", "sessions")} et ${count(games, "jeu joué", "jeux joués")}`;

/** What the player would lose, or nothing to say. */
export function lossText(now: Held, backup: Held): string {
  const less = now.totalMs - backup.totalMs;
  if (less >= 60_000) {
    return `Cette sauvegarde contient ${shortDuration(less)} de jeu de moins que maintenant.`;
  }
  const sessions = now.sessions - backup.sessions;
  return sessions > 0
    ? `Cette sauvegarde contient ${count(sessions, "session", "sessions")} de moins que maintenant.`
    : "";
}

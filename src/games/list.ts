import type { Game } from "../api";
import { groupOf, isPlayed, originOf, type Origin } from "../gameText";

export type Order = "last" | "time" | "name";

/** What the player chose on the screen, kept while a game page is open. */
export interface View {
  search: string;
  order: Order;
  origin: Origin | "all";
  /** The ignored games are unfolded. */
  ignored: boolean;
  /** Every game to confirm is shown, not only the first ones. */
  confirm: boolean;
}

export const FIRST_VIEW: View = {
  search: "",
  order: "last",
  origin: "all",
  ignored: false,
  confirm: false,
};

/** "Île d’Été" and "ile d'ete" are the same words. */
export const plain = (text: string) =>
  text
    .normalize("NFD")
    .replace(/\p{M}/gu, "")
    .replace(/[’‘]/g, "'")
    .replace(/œ/gi, "oe")
    .toLowerCase();

const names = new Intl.Collator("fr", { sensitivity: "base", numeric: true });
export const byName = (a: Game, b: Game) => names.compare(a.name, b.name) || a.id - b.id;

const ORDERS: Record<Order, (a: Game, b: Game) => number> = {
  last: (a, b) => (b.lastPlayedUtcMs ?? 0) - (a.lastPlayedUtcMs ?? 0),
  time: (a, b) => b.totalMs - a.totalMs,
  name: byName,
};

/** The games that match, sorted, each in its part of the screen. The one being
 *  played is the last one played, whatever the last session kept says. */
export function arrange(games: Game[], view: View, playing: number | undefined) {
  const words = plain(view.search).split(/\s+/).filter(Boolean);
  const order = ORDERS[view.order];
  const shown = games
    .filter((game) => {
      const name = plain(game.name);
      return (
        (view.origin === "all" || originOf(game) === view.origin) &&
        words.every((word) => name.includes(word))
      );
    })
    .sort((a, b) => {
      if (view.order === "last" && a.id !== b.id) {
        if (a.id === playing) return -1;
        if (b.id === playing) return 1;
      }
      return order(a, b) || byName(a, b);
    });
  const isFirstTime = (game: Game) => !isPlayed(game) && game.id !== playing;
  const followed = shown.filter((game) => groupOf(game) === "followed");
  return {
    confirm: shown.filter((game) => groupOf(game) === "confirm"),
    played: followed.filter((game) => !isFirstTime(game)),
    unplayed: followed.filter(isFirstTime),
    ignored: shown.filter((game) => groupOf(game) === "ignored"),
  };
}

export const isFiltered = (view: View) =>
  view.search.trim() !== "" || view.origin !== "all";

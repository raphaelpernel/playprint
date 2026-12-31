import { barName, count, dayAndMonth, dayToDay, shortDuration, weekdayAndDay } from "../format";
import type { ShareFigures } from "./figures";

type Dates = Pick<ShareFigures, "from" | "to" | "unit" | "zones">;

const span = ({ unit, zones }: Dates) =>
  unit === "month" ? "year" : zones.length <= 7 ? "week" : "month";

/** "Rewind 2026", "Décembre 2026" or "7 au 13 décembre 2026" */
export function periodName(figures: Dates): string {
  switch (span(figures)) {
    case "year":
      return `Rewind ${figures.from.slice(0, 4)}`;
    case "month":
      return barName(figures.from, "month");
    case "week":
      return dayToDay(figures.from, figures.to);
  }
}

/** Only the period: a file name must not say more than the card. */
export const fileName = (figures: Dates) =>
  `Playprint ${periodName(figures).replaceAll("\u00a0", " ")}.png`;

export const sinceText = ({ trackingSince }: ShareFigures) =>
  trackingSince && `Suivi depuis le ${dayAndMonth(trackingSince)}`;

/** "Et 9 autres jeux", which only breaks before the last word. */
export const othersText = (games: number) =>
  `Et\u00a0${count(games, "autre jeu", "autres jeux")}`;

/** One true thing about the period, in two sentences. */
export function factText(figures: ShareFigures): { said: string; detail: string } | null {
  const { fact } = figures;
  const game = figures.games.find(({ id }) => id === fact?.game)?.name;
  if (!fact || !game) return null;
  const duration = shortDuration(fact.durationMs);
  const day = weekdayAndDay(fact.day);
  const whole = { year: "de l’année", month: "du mois", week: "de ces 7 jours" }[span(figures)];
  return fact.kind === "day"
    ? {
        said: `Le ${day}, tu as joué ${duration}`,
        detail: `C’est ta plus grosse journée ${whole}. Le jeu du jour : ${game}.`,
      }
    : {
        said: `Ta plus longue session ${whole} : ${duration}`,
        detail: `Sur ${game}, commencée le ${day}.`,
      };
}

/** Why there is no card, or null when there is one. */
export function emptyText({ empty }: ShareFigures): { title: string; detail: string } | null {
  switch (empty) {
    case null:
      return null;
    case "hidden":
      return {
        title: "Tous les jeux de cette période sont masqués",
        detail: "Affiche au moins un jeu pour créer ta carte.",
      };
    case "nothing":
      return {
        title: "Aucune partie sur cette période",
        detail: "Choisis une autre période pour créer ta carte.",
      };
    case "never":
      return {
        title: "Rien à montrer pour l’instant",
        detail: "Lance un jeu : ta première session dessinera ton empreinte.",
      };
  }
}

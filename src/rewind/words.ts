import type { Rewind } from "../api";
import { count, headlineParts, percentText, shortDuration } from "../format";
import { TOP, type RankedGame, type ShareFigures } from "../share/figures";
import { factText, othersText, sinceText } from "../share/words";

export type View = "year" | "podium" | "fact" | "print";

/** Without an anecdote, there are three. */
export const viewsOf = ({ fact }: ShareFigures): View[] =>
  fact ? ["year", "podium", "fact", "print"] : ["year", "podium", "print"];

export const yearOf = ({ from }: ShareFigures) => Number(from.slice(0, 4));

export function titleOf(view: View, { games }: ShareFigures): string {
  switch (view) {
    case "year":
      return "Ton année";
    case "podium":
      return games.length === 1 ? "Ton jeu" : games.length === 2 ? "Tes deux jeux" : "Ton podium";
    case "fact":
      return "Ton anecdote";
    case "print":
      return "Ton empreinte";
  }
}

export const daysText = ({ daysPlayed }: ShareFigures) =>
  count(daysPlayed, "jour joué", "jours joués");
export const gamesText = ({ games }: ShareFigures) => count(games.length, "jeu", "jeux");

/** Under the figures of the year: when it is partial, or how to read the drawing. */
export function yearLine(figures: ShareFigures, today: string): string {
  const since = sinceText(figures);
  const months = figures.zones.filter(({ totalMs }) => totalMs > 0).length;
  const goesOn = figures.from.slice(0, 4) === today.slice(0, 4);
  if (months === 1 && goesOn) {
    return `${since ? `${since}. ` : ""}Le reste du dessin attend tes prochaines parties.`;
  }
  if (since) return `${since}.`;
  return figures.games.length === 1
    ? "Le dessin se remplit dans l’ordre : plus tu as joué dans le mois, plus ses lignes gonflent."
    : "Le dessin se remplit dans l’ordre : les lignes gonflent avec tes heures, et chaque mois les partage entre tes jeux.";
}

export const shareText = ({ percent }: RankedGame, { games }: ShareFigures) =>
  games.length === 1 ? "Tout ton temps de jeu" : `${percentText(percent)} de ton temps`;

const MONTHS = [
  "janvier", "février", "mars", "avril", "mai", "juin",
  "juillet", "août", "septembre", "octobre", "novembre", "décembre",
];

const listed = (parts: string[]) =>
  parts.length < 2 ? parts.join("") : `${parts.slice(0, -1).join(", ")} et ${parts.at(-1)}`;

/** "en mars et mai", "d’avril à juin et en août", or "tous les mois" */
function monthsText(months: number[]): string {
  if (months.length === 12) return "tous les mois";
  const runs: number[][] = [];
  for (const month of months) {
    const last = runs.at(-1);
    if (last?.at(-1) === month - 1) last.push(month);
    else runs.push([month]);
  }
  const name = (month: number | undefined) => MONTHS[month ?? 0] ?? "";
  if (runs.every(({ length }) => length < 3)) return `en ${listed(months.map(name))}`;
  return listed(
    runs.map((run) => {
      if (run.length < 3) return `en ${listed(run.map(name))}`;
      const from = name(run[0]);
      return `${/^[ao]/.test(from) ? "d’" : "de "}${from} à ${name(run.at(-1))}`;
    }),
  );
}

/** Says without the drawing nor its colours which months it lights. */
export function choiceText(rank: number | undefined, { games, zones }: ShareFigures): string {
  const game = rank === undefined ? undefined : games[rank];
  if (!game || rank === undefined) {
    return games.length === 1
      ? "Choisis-le pour voir quand tu y as joué."
      : "Choisis un jeu pour voir quand tu y as joué.";
  }
  const months = zones.flatMap((zone, month) => ((zone.games[rank] ?? 0) > 0 ? [month] : []));
  return `${game.name} : tu y as joué ${monthsText(months)}.`;
}

/** The card to share leaves games out that the Rewind counts. Nothing about its total:
 *  it is read later, and what is played meanwhile may even make it larger. */
export function hiddenText(figures: ShareFigures, hidden: Rewind["hidden"]): string {
  const out = figures.games.filter(({ id }) => hidden.includes(id)).length;
  if (out === 0) return "";
  if (out === figures.games.length) {
    return out === 1
      ? "Ton jeu est masqué au partage : affiche-le pour créer ton image."
      : "Tous ces jeux sont masqués au partage : affiches-en un pour créer ton image.";
  }
  return out === 1
    ? "1 jeu masqué ne sera pas sur l’image à partager, ni ses heures."
    : `${count(out, "jeu masqué", "jeux masqués")} ne seront pas sur l’image à partager, ni leurs heures.`;
}

/** All that a view says, for those who do not see it. */
export function spoken(view: View, figures: ShareFigures, { today, hidden }: Rewind): string {
  const views = viewsOf(figures);
  const place = `Étape ${views.indexOf(view) + 1} sur ${views.length}`;
  const said = {
    year: () =>
      `${yearOf(figures)}. ${headlineParts(figures.totalMs).join(" ")}, ${daysText(figures)}, ${gamesText(figures)}. ${yearLine(figures, today)}`,
    podium: () => {
      const top = figures.games
        .slice(0, TOP)
        .map((game) => `${game.name}, ${shortDuration(game.durationMs)}, ${shareText(game, figures)}.`);
      const { others } = figures;
      return `${top.join(" ")}${others ? ` ${othersText(others.games)}, ${shortDuration(others.durationMs)}.` : ""}`;
    },
    fact: () => {
      const fact = factText(figures);
      return fact ? `${fact.said}. ${fact.detail}` : "";
    },
    print: () => `La carte de ${yearOf(figures)}. ${hiddenText(figures, hidden)}`,
  }[view]();
  return `${place}, ${titleOf(view, figures)}. ${said}`.trim();
}

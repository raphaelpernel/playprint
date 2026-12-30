import type { Session } from "../api";
import { count, exactDuration, fullDay, hourText, localDay } from "../format";

/** "22 h 20", and how many days after the one of the start. */
export function endText(session: Session) {
  return {
    hour: hourText(session.endUtcMs),
    daysLater:
      (Date.parse(localDay(session.endUtcMs)) - Date.parse(localDay(session.startUtcMs))) /
      86_400_000,
  };
}

/** "Samedi 12 décembre 2026, de 21 h 00 à 22 h 20" */
export const sessionName = (session: Session) =>
  `${fullDay(session.startUtcMs)}, de ${hourText(session.startUtcMs)} à ${hourText(session.endUtcMs)}`;

/** The parts of a session in order, with what was left out between them. */
export function partsOf(session: Session) {
  return session.segments.flatMap((segment, index) => {
    const before = session.segments[index - 1];
    const part = { ...segment, counted: true };
    if (!before) return [part];
    return [
      {
        startUtcMs: before.endUtcMs,
        endUtcMs: segment.startUtcMs,
        durationMs: Math.max(0, segment.startUtcMs - before.endUtcMs),
        counted: false,
      },
      part,
    ];
  });
}

/** Why the duration is not the time between the start and the end. */
export function explain(session: Session): string {
  const out = partsOf(session)
    .filter(({ counted }) => !counted)
    .reduce((sum, { durationMs }) => sum + durationMs, 0);
  const interruptions = session.segments.length - 1;
  const left =
    interruptions > 1
      ? `${interruptions} interruptions, ${exactDuration(out)} en tout, ne sont pas comptées`
      : `Une interruption de ${exactDuration(out)} n’est pas comptée`;
  return `${exactDuration(session.durationMs)} de jeu. ${left} : le jeu n’était pas au premier plan, ou le suivi était arrêté.`;
}

/** "1 à 4 sur 86 sessions terminées" */
export function rangeText(history: {
  total: number;
  uncounted: number;
  offset: number;
  rows: unknown[];
}): string {
  const { total, uncounted, offset, rows } = history;
  const all = count(total, "session terminée", "sessions terminées");
  const range =
    rows.length < total ? `${offset + 1} à ${offset + rows.length} sur ${all}` : all;
  return uncounted > 0
    ? `${range}, dont ${count(uncounted, "non comptée", "non comptées")}`
    : range;
}

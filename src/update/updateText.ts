import type { Update } from "../api";
import { madeAt } from "../settings/dataText";

const NBSP = "\u00a0";
/** Of the notes, beside the buttons, each on one line. Réglages shows them all. */
export const FIRST_NOTES = 2;
/** What is sure to fit on that line in the smallest window. */
const SHORT_NOTE = 55;

export const hasMoreNotes = (notes: string[]) =>
  notes.length > FIRST_NOTES || notes.some((note) => note.length > SHORT_NOTE);

type Phase = Update["phase"];

/** Between 0 and 1, or nothing when GitHub did not say the size. */
export const progressOf = (phase: Phase): number | undefined =>
  phase.kind === "downloading" && phase.total
    ? Math.min(phase.received / phase.total, 1)
    : undefined;

/** "42 %", or "12 Mo" when the size is not known. */
export function progressText(phase: Phase): string {
  const done = progressOf(phase);
  if (done !== undefined) return `${Math.floor(done * 100)}${NBSP}%`;
  const received = phase.kind === "downloading" ? phase.received : 0;
  return `${Math.floor(received / 1_000_000)}${NBSP}Mo`;
}

export const checkedText = (utcMs: number | null) =>
  utcMs === null
    ? "Pas encore vérifié sur ce PC."
    : `Dernière vérification : ${madeAt(utcMs)}.`;

/** What is going on, in one sentence: a title for the eyes, and what a screen
 *  reader says when it changes. */
export function phaseText({ phase, offer, checking }: Update): string {
  if (checking) return "Recherche d’une nouvelle version…";
  const name = offer && `Playprint ${offer.version}`;
  switch (phase.kind) {
    case "idle":
      return "";
    case "upToDate":
      return "Tu as la dernière version.";
    case "available":
      return `${name} est disponible`;
    case "downloading":
      return `Téléchargement de ${name}…`;
    case "ready":
      return `${name} est prêt à être installé`;
    case "installing":
      return `Installation de ${name}…`;
  }
}

export type Strip = "offer" | "work" | "tell" | "updated" | "notInstalled";

/** What the strip under the screens says, or nothing. Never a new subject while a
 *  game runs: only what the player started goes on. Nothing at all while it is `away`:
 *  what is to say is still there afterwards. */
export function stripOf(
  update: Update | undefined,
  place: { playing: boolean; settings: boolean; away: boolean },
): Strip | undefined {
  if (!update || place.away) return undefined;
  const { phase, outcome, offer } = update;
  // Réglages says the rest itself.
  const elsewhere = !place.settings;
  if (phase.kind === "downloading" || phase.kind === "installing") {
    return elsewhere ? "work" : undefined;
  }
  const started = update.failure !== null || update.cancelled || phase.kind === "ready";
  if (offer && started && !update.postponed) return elsewhere ? "offer" : undefined;
  if (place.playing) return undefined;
  if (outcome) return outcome.kind;
  if (!elsewhere) return undefined;
  if (update.automatic === null) return "tell";
  return offer && !update.postponed ? "offer" : undefined;
}

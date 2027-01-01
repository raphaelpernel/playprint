import { exactDuration } from "../format";

export interface ClosingText {
  title: string;
  /** What is at stake. The time is apart, to stand out. */
  before: string;
  time?: string;
  after: string;
  /** The loss that these words say, to the second. */
  shownMs: number;
  help?: string;
  quit: string;
}

/** `lostMs` is what closing now would lose: nothing once Playprint wrote it. */
export function closingText(lostMs: number): ClosingText {
  if (lostMs === 0) {
    return {
      title: "Tes heures sont enregistrées",
      before: "Playprint a réussi à tout enregistrer. Tu peux quitter sans rien perdre.",
      after: "",
      shownMs: 0,
      quit: "Quitter Playprint",
    };
  }
  // Under a second, there is still something to lose.
  const shownMs = Math.max(Math.floor(lostMs / 1000), 1) * 1000;
  return {
    title: "Des heures de jeu ne sont pas enregistrées",
    before: "Playprint n’arrive pas à enregistrer ",
    time: exactDuration(shownMs),
    after: " de jeu. Si tu quittes maintenant, ce temps sera perdu.",
    shownMs,
    help: "Garde Playprint ouvert\u00a0: il réessaie tout seul. Si ton disque est plein, libère un peu de place.",
    quit: "Quitter quand même",
  };
}

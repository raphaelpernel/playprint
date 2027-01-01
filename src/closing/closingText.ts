import { shortDuration } from "../format";

export interface ClosingText {
  title: string;
  /** What is at stake. The time is apart, to stand out. */
  before: string;
  time?: string;
  after: string;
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
      quit: "Quitter Playprint",
    };
  }
  return {
    title: "Des heures de jeu ne sont pas enregistrées",
    before: "Playprint n’arrive pas à enregistrer ",
    // Under a second, there is still something to lose.
    time: shortDuration(Math.max(lostMs, 1000)),
    after: " de jeu. Si tu quittes maintenant, ce temps sera perdu.",
    help: "Garde Playprint ouvert\u00a0: il réessaie tout seul. Si ton disque est plein, libère un peu de place.",
    quit: "Quitter quand même",
  };
}

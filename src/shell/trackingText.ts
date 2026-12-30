import type { Status } from "../api";
import type { IconName } from "../icons";

/** Which look the card has. The words and the icon always say it too. */
export type CardState = "inactive" | "waiting" | "playing" | "paused" | "stopped" | "check" | "error";

export interface CardText {
  state: CardState;
  icon: IconName;
  badge: string;
  title: string;
  detail?: string;
  /** Where to read more or to act, on the games screen. */
  link?: string;
}

export function cardText(status: Status): CardText {
  switch (status.kind) {
    case "inactive":
      return {
        state: "inactive",
        icon: "radarOff",
        badge: "Non activé",
        title: "Le suivi n’a pas commencé",
        detail: "Rien n’est regardé",
      };
    case "waiting":
      return {
        state: "waiting",
        icon: "radar",
        badge: "En attente",
        title: status.suspended ?? "Aucun jeu actif",
        detail: status.suspended ? "Session suspendue" : "Suivi activé",
      };
    case "inGame":
      return {
        state: "playing",
        icon: "gamepadFilled",
        badge: "En jeu",
        title: status.game,
      };
    case "paused":
      return {
        state: "paused",
        icon: "pauseFilled",
        badge: "En pause",
        title: "Suivi suspendu",
        detail: "Rien n’est compté",
      };
    case "locked":
      return {
        state: "stopped",
        icon: "lock",
        badge: "Suivi arrêté",
        title: "Session verrouillée",
        detail: "Reprise automatique",
      };
    case "asleep":
      return {
        state: "stopped",
        icon: "moon",
        badge: "Suivi arrêté",
        title: "PC en veille",
        detail: "Reprise automatique",
      };
    case "unidentified":
      return {
        state: "check",
        icon: "help",
        badge: "À vérifier",
        title: "Jeu non identifiable",
        link: "Vérifier le fichier",
      };
    case "error":
      return {
        state: "error",
        icon: "alert",
        badge: "Erreur",
        title: "Le suivi a un problème",
        link: "Voir le détail",
      };
  }
}

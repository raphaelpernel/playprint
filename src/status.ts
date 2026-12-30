import type { Status } from "./api";

export function statusTitle(status: Status): string {
  switch (status.kind) {
    case "waiting":
      return "En attente";
    case "inGame":
      return `En jeu · ${status.game}`;
    case "paused":
      return "En pause";
    case "unidentified":
      return "Jeu non identifiable";
    case "error":
      return "Erreur";
  }
}

export function statusDetail(status: Status): string {
  switch (status.kind) {
    case "waiting":
      return status.suspended
        ? `${status.suspended} est suspendu. La session continue si tu y reviens dans les 2 minutes.`
        : "Lance un jeu associé : le temps se compte quand il est au premier plan.";
    case "inGame":
      return "Le temps s’arrête quand tu passes sur une autre application.";
    case "paused":
      return "Rien n’est compté jusqu’à « Reprendre », même si tu quittes et rouvres Playprint.";
    case "unidentified":
      return "Windows refuse d’indiquer quel programme est au premier plan. Si c’est un jeu, son temps n’est pas compté : vérifie son fichier avec « Modifier le fichier ».";
    case "error":
      return status.message;
  }
}

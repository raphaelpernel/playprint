import type { Status } from "./api";

export function statusDetail(status: Status): string {
  switch (status.kind) {
    case "inactive":
      return "Playprint ne regarde rien et ne compte rien. Une fois activé, il vérifie quelle application est au premier plan et garde seulement le temps de tes jeux.";
    case "waiting":
      return status.suspended
        ? `${status.suspended} est suspendu. La session continue si tu y reviens dans les 2 minutes.`
        : "Lance un de tes jeux : le temps se compte quand il est au premier plan.";
    case "inGame":
      return "Le temps s’arrête quand tu passes sur une autre application.";
    case "paused":
      return "Rien n’est compté jusqu’à « Reprendre », même si tu quittes et rouvres Playprint.";
    case "locked":
      return "La session Windows est verrouillée. Le suivi reprend tout seul quand Windows confirme qu’elle est ouverte.";
    case "asleep":
      return "Windows a annoncé une mise en veille. Le suivi reprend tout seul, au plus tard 30 secondes après le réveil.";
    case "unidentified":
      return "Windows refuse d’indiquer quel programme est au premier plan. Si c’est un jeu, son temps n’est pas compté : ouvre sa fiche et vérifie son fichier avec « Modifier le fichier ».";
    case "error":
      return status.message;
  }
}

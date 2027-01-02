/** What leaves this PC, and when. Each word is held by code: for the pictures, the
 *  two addresses of `covers/online.rs`, `Consent` in `covers/mod.rs`,
 *  `cover_games` in `tracker.rs`, and `look` in the shell's `covers.rs`, which only
 *  asks while the window is seen; for the updates, the address in
 *  `tauri.conf.json` and `update/`. Change them together. */
export function whatLeaves(download: boolean, updates: boolean): string[] {
  return [
    download
      ? "Quand l’image d’un jeu manque, Playprint la demande à Steam, avec le numéro Steam ou le titre de ce jeu et rien d’autre. Seulement pour un jeu que tu as gardé au premier lancement, ajouté, précisé ou déjà joué, et seulement quand cette fenêtre est affichée."
      : "Les images des jeux viennent seulement de ce PC.",
    `${
      updates
        ? "Au démarrage, puis une fois par jour, Playprint demande à GitHub si une nouvelle version existe."
        : "Playprint ne demande à GitHub si une nouvelle version existe que si tu cliques sur «\u00a0Vérifier maintenant\u00a0»."
    } Il ne la télécharge que si tu cliques sur «\u00a0Mettre à jour\u00a0». Ces demandes ne contiennent rien sur toi ni sur tes jeux.`,
    `Rien d’autre ne quitte ce PC. Comme tout site, ${download ? "Steam et GitHub voient" : "GitHub voit"} l’adresse Internet de ta connexion quand Playprint ${download ? "leur" : "lui"} demande quelque chose.`,
  ];
}

export const STAYS =
  "Tes jeux, tes heures et ton pseudo restent sur ce PC. Il n’y a ni compte, ni statistiques envoyées.";

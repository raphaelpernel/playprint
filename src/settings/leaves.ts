/** What leaves this PC, and when. Each word is held by code: the two addresses
 *  of `covers/online.rs`, `Consent` in `covers/mod.rs`, `cover_games` in
 *  `tracker.rs`, and `look` in the shell's `covers.rs`, which only asks while
 *  the window is seen. Change them together. */
export function whatLeaves(download: boolean): string {
  return download
    ? "Playprint n’envoie qu’une chose : quand l’image d’un jeu manque, il la demande à Steam, avec le numéro Steam ou le titre de ce jeu et rien d’autre. Seulement pour un jeu que tu as gardé au premier lancement, ajouté, précisé ou déjà joué, et seulement quand cette fenêtre est affichée. Comme tout site, Steam voit alors l’adresse Internet de ta connexion."
    : "Playprint n’envoie rien. Les images viennent seulement de ce PC.";
}

export const STAYS =
  "Tes jeux, tes heures et ton pseudo restent sur ce PC. Il n’y a ni compte, ni statistiques envoyées.";

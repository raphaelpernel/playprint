/* eslint-disable -- throwaway mockup, not part of the app */
// The pages of both directions and their French texts.
"use strict";

const NEXT = { next: "Suivant >|primary", cancel: "Annuler" };
const BUSY = { back: "< Précédent|off", next: "Suivant >|off", cancel: "Annuler|off" };

function welcome(title, text, buttons) {
  return {
    full: true,
    buttons,
    draw({ page, box }) {
      box(page, "title", 120, 10, 195, 28, title);
      box(page, "text", 120, 45, 195, 130, text);
    },
  };
}

function finish() {
  return {
    full: true,
    buttons: { back: "< Précédent|off", next: "Terminer|primary", cancel: "Annuler|off" },
    draw({ page, box, toggle }) {
      box(page, "title", 120, 10, 195, 28, "C’est prêt");
      box(page, "text", 120, 45, 195, 40, "Playprint est installé. À la toute première ouverture, il te demande avant de compter quoi que ce soit.");
      toggle(page, "check", 120, 90, 195, 10, "Ouvrir Playprint maintenant", true).classList.add("focus");
      toggle(page, "check", 120, 110, 195, 10, "Ajouter un raccourci sur le bureau", true);
    },
  };
}

function reinstall(label, first, second, secondOn) {
  return {
    header: ["Playprint est déjà là", "Choisis comment continuer."],
    buttons: { back: "< Précédent", next: "Suivant >|primary", cancel: "Annuler" },
    draw({ page, box, toggle }) {
      box(page, "text", 0, 0, 300, 24, label);
      toggle(page, "radio", 30, 50, 270, 10, first, !secondOn);
      toggle(page, "radio", 30, 70, 270, 10, second, secondOn);
    },
  };
}

const folder = {
  header: ["Où ranger Playprint ?", "Le dossier proposé convient très bien."],
  buttons: { back: "< Précédent", next: "Installer|primary", cancel: "Annuler" },
  draw({ page, box }) {
    box(page, "text", 0, 0, 300, 60, "Playprint sera installé dans le dossier ci-dessous. Laisse-le tel quel, sauf si tu préfères un autre endroit.");
    const group = box(page, "group", 0, 70, 300, 35);
    group.dataset.label = "Dossier d’installation";
    box(page, "field", 10, 85, 210, 12, "C:\\Users\\Camille\\AppData\\Local\\Playprint");
    box(page, "button", 228, 83, 60, 15, "Parcourir...");
    box(page, "text", 0, 115, 300, 9, "Espace requis : 15,0 Mo");
    box(page, "text", 0, 125, 300, 9, "Espace disponible : 120,0 Go");
  },
};

function progress(header, status, done, buttons, title, more) {
  return {
    title,
    header,
    buttons,
    draw({ page, box, el }) {
      box(page, "text one", 0, 0, 300, 10, status);
      const bar = box(page, "bar", 0, 10, 300, 11);
      el(bar, "fill", { width: done + "%" });
      if (more !== false) box(page, "button", 1, 26, 60, 14, "Plus d’infos");
    },
  };
}

const installing = progress(["Installation en cours", "Encore un instant."], "Extraction : playprint.exe... 62%", 62, BUSY);
const updating = progress(["Mise à jour en cours", "Playprint se rouvre tout seul."], "Extraction : playprint.exe... 40%", 40, BUSY);
const removing = progress(["Désinstallation en cours", "Encore un instant."], "Suppression : playprint.exe", 55,
  { back: "< Précédent|off", next: "Fermer|off", cancel: "Annuler|off" }, "Désinstallation de Playprint");

function uninstall(erase) {
  return {
    title: "Désinstallation de Playprint",
    header: ["Désinstaller Playprint", "Rien n’est effacé sans ton accord."],
    buttons: { next: "Désinstaller|primary", cancel: "Annuler" },
    draw({ page, box, toggle, px, P }) {
      box(page, "text", 0, 0, 300, 30, "Playprint va être retiré. Tes heures et tes réglages restent ici, pour une prochaine installation.");
      box(page, "text", 0, 42, 60, 8, "Dossier :");
      box(page, "field off", 65, 40, 234, 12, "C:\\Users\\Camille\\AppData\\Local\\Playprint");
      // uninstall-confirm.nsh places this box in pixels: 0, 100, 400 x 25 at 96 DPI.
      const check = px(page, "toggle check" + (erase ? " on" : ""), 0, P(100), P(400), P(25));
      check.innerHTML = '<div class="mark"></div><div class="label">Effacer aussi tes heures et tes réglages (définitif)</div>';
    },
  };
}

// CheckIfAppIsRunning is inside the install section: the message comes over the bar.
const running = {
  ...installing,
  message: {
    icon: "none",
    text: "Playprint est ouvert.\n\nAppuie sur OK pour le fermer et continuer. Les heures déjà comptées sont gardées.",
    buttons: ["OK", "Annuler"],
  },
};

// Direction A: plain settings of Tauri, and the hooks file the app already has.
const A = [
  ["01-bienvenue", "Bienvenue", welcome("Installer Playprint",
    "Playprint compte ton temps de jeu et en fait tes statistiques. Tes heures restent sur ce PC.\n\nClique sur Suivant pour continuer.",
    NEXT)],
  ["02-deja-installe", "Déjà installé (seulement si c’est le cas)", reinstall(
    "Une ancienne version de Playprint est installée. Tes heures sont gardées dans les deux cas.",
    "Désinstaller l’ancienne version, puis installer", "Installer par-dessus (conseillé)", true)],
  ["03-dossier", "Dossier", folder],
  ["04-installation", "Installation (passe seule à la suite)", installing],
  ["05-fin", "Fin", finish()],
  ["06-ouvert", "Si Playprint est ouvert", running],
  ["07-mise-a-jour", "Mise à jour depuis l’app (aucun clic)", updating],
  ["08-desinstaller", "Désinstallation : confirmer", uninstall(false)],
  ["09-desinstallation", "Désinstallation (se ferme seule)", removing],
];

// Direction B: our own copy of the template.
const B = [
  ["01-bienvenue", "Bienvenue (le seul choix avant d’installer)", welcome("Installer Playprint",
    "Playprint compte ton temps de jeu et en fait tes statistiques. Tes heures restent sur ce PC.\n\nSi une ancienne version est là, elle est mise à jour et tes heures sont gardées.",
    { next: "Installer|primary", cancel: "Annuler" })],
  ["02-installation", "Installation (passe seule à la suite)", installing],
  ["03-fin", "Fin", finish()],
  ["04-ouvert", "Si Playprint est ouvert", running],
  ["05-version-plus-recente", "Si une version plus récente est déjà là", {
    ...welcome("Installer Playprint", "Playprint compte ton temps de jeu et en fait tes statistiques. Tes heures restent sur ce PC.", { next: "Installer|primary", cancel: "Annuler" }),
    message: {
      icon: "warn",
      text: "Une version plus récente de Playprint est déjà installée.\n\nIl vaut mieux la garder. Rien n’a été changé.",
      buttons: ["OK"],
    },
  }],
  ["06-mise-a-jour", "Mise à jour depuis l’app (aucun clic)", updating],
  ["07-desinstaller", "Désinstallation : confirmer", uninstall(false)],
  ["08-desinstallation", "Désinstallation (se ferme seule)", removing],
];

const DIRECTIONS = { a: A, b: B };

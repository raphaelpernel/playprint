/* eslint-disable -- throwaway mockup, not part of the app */
// The comparison sheet of a direction: its pages at 100 %, then what is certain.
"use strict";

const SHEETS = {
  a: {
    title: "A · Réglages simples (recommandé)",
    lead: "Tauri garde son gabarit. 4 fenêtres à la première installation, 5 si Playprint est déjà là, 2 à la désinstallation. Données inventées.",
    certain: [
      "Fond clair partout : les images sont la seule partie sombre.",
      "Images, icône, textes français de Tauri : réglages prévus par Tauri.",
      "Positions et tailles : celles des fenêtres de NSIS 3.13, en unités de dialogue.",
      "Boutons, cases, barre verte, barre de titre : ceux de Windows, non colorables ici.",
      "La fenêtre « Dossier » et la fenêtre « Déjà installé » ne peuvent pas être retirées.",
      "La mise à jour depuis l’app n’affiche qu’une barre, sans clic (comme aujourd’hui).",
    ],
    check: [
      "Police Segoe UI demandée à NSIS (sinon la fenêtre est plus petite, en ancienne police).",
      "Phrases propres à NSIS remplacées par notre fichier de langue : aucune ne doit rester en « vous ».",
      "« Installer par-dessus » coché d’avance, avec une ancienne version seulement.",
      "Image nette à 150 % : une seconde image choisie au démarrage. À 125 % et 200 %, à regarder.",
      "À 150 % avec Segoe UI, la case « Effacer » de Tauri mord de quelques pixels sur la ligne « Dossier » (calculé).",
      "Retours à la ligne, barre de titre, mot « Playprint » au-dessus du trait.",
      "Passage automatique après l’installation et fermeture seule à la désinstallation.",
    ],
  },
  b: {
    title: "B · Gabarit à nous",
    lead: "Une copie du gabarit de Tauri (727 lignes), sans la page « Dossier » ni la page « Déjà installé ». 3 fenêtres à l’installation, 2 à la désinstallation. Données inventées.",
    certain: [
      "Mêmes images, mêmes textes et même aspect que A : le gabarit ne rend pas Windows plus joli.",
      "Gagne la fenêtre « Dossier » à la première installation, et « Déjà installé » ensuite.",
      "À reprendre à chaque montée de version de Tauri (19 changements de ce fichier en 2026).",
      "Un fond sombre laisserait des boutons et une barre clairs : écarté (ci-dessous).",
    ],
    check: [
      "Tout ce qui est « à vérifier » en A.",
      "Les crochets de la mise à jour, à rejouer sur le vrai installateur après chaque reprise du gabarit.",
      "Installer par-dessus une version plus récente doit rester refusé proprement.",
    ],
  },
};

function sheet(root, dir) {
  const make = (tag, parent, cls, text) => {
    const node = document.createElement(tag);
    if (cls) node.className = cls;
    if (text) node.textContent = text;
    parent.appendChild(node);
    return node;
  };
  const info = SHEETS[dir];
  const out = make("div", root, "sheet");
  make("h1", out, "", info.title);
  make("p", out, "", info.lead);
  const grid = make("div", out, "grid");
  const figure = (caption, spec, dark) => {
    const f = make("figure", grid);
    make("figcaption", f, "", caption);
    Wizard(96, dark)(f, spec);
  };
  DIRECTIONS[dir].forEach(([, caption, spec], i) => figure(`${i + 1}. ${caption}`, spec));
  if (dir === "b") figure("Écarté : ce que donnerait un fond sombre", finish(), true);
  const notes = make("div", out, "notes");
  for (const [heading, items] of [["Certain (lu dans le code)", info.certain], ["À vérifier sur le vrai installateur", info.check]]) {
    const section = make("section", notes);
    make("h2", section, "", heading);
    const list = make("ul", section);
    items.forEach((item) => make("li", list, "", item));
  }
}

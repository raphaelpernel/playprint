<p align="center">
  <img src="src-tauri/icons/128x128.png" width="96" height="96" alt="Icône de Playprint">
</p>

<h1 align="center">Playprint</h1>

<p align="center">Playprint compte le temps que tu passes sur tes jeux, sur ton PC, qu'ils viennent de Steam ou d'ailleurs.</p>

<p align="center">
  <a href="https://github.com/raphaelpernel/playprint/releases/latest"><strong>Télécharger pour Windows</strong></a>
  ·
  <a href="#installer">Installer</a>
  ·
  <a href="#tes-données">Tes données</a>
  ·
  <a href="#questions">Questions</a>
</p>

<p align="center">Gratuit, sans compte, en français. Pour Windows 11 (64 bits).</p>

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/overview-dark.webp">
  <img src="docs/images/overview-light.webp" alt="La page Aperçu de Playprint : les heures jouées dans l'année, un graphique mois par mois et les trois jeux les plus joués. Les jeux montrés sont inventés.">
</picture>

## Ce qu'il fait

- **Il compte tout seul.** Tu lances tes jeux comme d'habitude. Playprint compte le temps où le jeu est à l'écran, au premier plan, même quand sa propre fenêtre est fermée.
- **Aperçu.** Tes heures sur les 7 derniers jours, le mois ou l'année, avec tes trois jeux les plus joués.
- **Jeux.** La fiche de chaque jeu : son temps total et ses sessions. Tu peux supprimer une session, renommer le jeu ou changer son image.
- **Rewind.** Ton année de jeu, à revoir quand tu veux, avec un dessin fait de tes heures : ton empreinte.
- **Carte à partager.** Une image de ta période, à coller dans Discord ou à enregistrer. Tu choisis les jeux à cacher. Playprint n'envoie rien lui-même.
- **Sauvegarde.** Tes heures et tes réglages dans un fichier, à restaurer quand tu veux.

<p align="center">
  <img src="docs/images/card.png" width="640" alt="Une carte à partager « Rewind 2026 » : le total d'heures, l'empreinte et les trois jeux les plus joués. Le pseudo et les jeux sont inventés.">
</p>

## Installer

1. Ouvre la [page de téléchargement](https://github.com/raphaelpernel/playprint/releases/latest) et prends le fichier qui finit par `-setup.exe`. L'autre fichier, `latest.json`, sert aux mises à jour : tu n'en as pas besoin.
2. Ouvre le fichier téléchargé.
3. Windows peut afficher « Windows a protégé votre ordinateur ». Clique sur « Informations complémentaires », puis sur « Exécuter quand même ».
4. Suis l'assistant. Il ne demande pas de droits d'administrateur.
5. À la première ouverture, Playprint t'explique ce qu'il regarde et te montre les jeux trouvés. Il commence à compter quand tu cliques sur « Activer le suivi ».

> **Pourquoi cet avertissement ?** Parce que Playprint n'a pas de certificat payant. Télécharge-le uniquement depuis ce dépôt GitHub.

> **À savoir avant de commencer.** Les heures que tu as jouées avant d'installer Playprint ne peuvent pas être retrouvées. Le compte commence à l'activation.

## Tes données

Tes jeux, tes heures et ton pseudo restent sur ton PC. Il n'y a pas de compte et aucune statistique n'est envoyée.

Playprint n'enregistre ni ton écran, ni ton clavier, ni ta souris, et ne garde aucune trace de tes autres applications. Il ne touche pas à tes jeux.

Une fois installé, il contacte Internet pour deux choses seulement :

- **Les images des jeux.** Quand il en manque une sur ton PC, Playprint la demande à Steam, avec le numéro Steam ou le titre du jeu. Pour couper : Réglages, « Télécharger les images manquantes ».
- **Les mises à jour.** Playprint demande à GitHub s'il existe une nouvelle version, sans rien dire de toi ni de tes jeux. Pour couper : Réglages, « Vérifier les mises à jour ».

Les deux sont activés au départ. Tu peux les couper dès le premier lancement. Une image n'est demandée que pour un jeu que tu as gardé, ajouté, déjà joué, ou dont tu as choisi le fichier. Comme tout site, Steam et GitHub voient l'adresse Internet de ta connexion.

Pendant l'installation, s'il manque à ton PC un composant de Windows (WebView2), l'assistant le télécharge chez Microsoft.

> **Garde ta sauvegarde pour toi.** Le fichier de sauvegarde n'est pas chiffré et peut contenir des noms de dossiers de ton PC : ne le partage pas.

## Questions

### Quels jeux sont reconnus ?

Playprint trouve tout seul les jeux installés par Steam et par Epic Games, ainsi que World of Warcraft et Diablo IV. Tous les autres, tu peux les ajouter toi-même.

Steam, Battle.net et Epic Games sont des launchers, pas des jeux : tu ne peux pas les ajouter, et ils ne sont pas comptés, même si tu en avais ajouté un avant (les heures déjà comptées restent). Un launcher ouvert ne bloque jamais une mise à jour.

### Comment ajouter un jeu ?

Dans « Jeux », clique sur « Ajouter un jeu ». Choisis sa fenêtre s'il est ouvert, ou son fichier `.exe`.

### Est-ce qu'il compte quand je ferme la fenêtre ?

Oui. La croix masque la fenêtre et Playprint reste près de l'horloge. Pour l'arrêter, fais un clic droit sur son icône, puis « Quitter » : rien n'est compté tant que tu ne le rouvres pas. Tu peux aussi le mettre en pause, et lui demander de s'ouvrir au démarrage de Windows.

### Comment se font les mises à jour ?

Playprint te prévient dans sa fenêtre quand une nouvelle version existe, jamais pendant une partie. Tu peux aussi cliquer sur « Vérifier maintenant », dans Réglages. Rien ne se télécharge ni ne s'installe sans ton clic, et tes heures restent.

### Comment le désinstaller ?

Depuis les Paramètres de Windows, dans la liste des applications. Tes heures et tes réglages restent sur le PC, pour une prochaine installation. Pour les effacer, coche « Effacer aussi tes heures et tes réglages (définitif) » pendant la désinstallation.

## Pour les développeurs

Playprint est écrit avec Tauri, Rust et React. La construction, les tests et le détail du fonctionnement sont dans [docs/DEVELOPMENT.md](docs/DEVELOPMENT.md).

## Licence

Playprint est libre, sous [licence MIT](LICENSE), signée Zettael. Les polices, les icônes et le code d'autres auteurs gardent [leurs propres licences](public/licences). Les noms et les images des jeux appartiennent à leurs propriétaires.

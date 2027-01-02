# Lot 4, partie E · À vérifier par Raphaël

L'installateur, direction A : les pages de Windows, avec l'image, les couleurs et le « tu » de Playprint. Les textes, leur place, les images et l'ordre des étapes sont vérifiés par des tests. Les vraies pages ont été ouvertes hors de ta vue, à 125 %, sans rien installer. **Tu as fait l'essai des pages le 1er janvier 2027, avec succès** : installer, installer par-dessus et désinstaller, avec Playprint Test. Restent non vus : le vrai installateur par-dessus ton Playprint, « Désinstaller l'ancienne version », la case « Effacer » cochée, le message quand Playprint est ouvert, et les pages à une autre échelle que la tienne.

Tout se fait avec « Playprint Test », dans un dossier à part. Ton Playprint et tes heures ne sont pas touchés. Rien ne vient d'Internet.

## Voir les pages (environ 2 min)

1. Une seule fois, dans le dossier du projet : `npm run update:build`, puis `npm run pass:tools`. Environ 10 minutes d'attente, sauf si c'est déjà fait pour cette version.
2. Quitte ton Playprint : clic droit sur son icône près de l'horloge, puis « Quitter ». Ferme tes jeux.
3. Pour savoir d'avance ce qui va se passer, sans rien ouvrir : `npm run setup:pages -- -Check`
4. `npm run setup:pages`
   **Attendu :** soit une phrase dit ce qui empêche de commencer, soit la première fenêtre s'ouvre. C'est toi qui cliques, jamais lui. Laisse le dossier et les choix tels quels. Si tu écris un autre dossier, l'installateur d'essai refuse lui-même et n'y met rien.
   Une ligne « NOTE » dans le terminal n'arrête rien : continue. Elle sert seulement à comprendre après.
   - **Installer :** bienvenue, le dossier, la progression qui avance toute seule, « C'est prêt ».
   - **Installer par-dessus :** la même chose, avec une page qui dit qu'une ancienne version est là. « Installer par-dessus (conseillé) » est déjà coché.
     Si tu choisis « Désinstaller l'ancienne version », un message te demande de revenir à « Installer par-dessus » : rien n'est désinstallé, et l'essai continue.
   - **Désinstaller :** une confirmation, où « Effacer aussi tes heures et tes réglages » n'est pas coché, puis la fenêtre se ferme toute seule.
5. Pour arrêter à tout moment : Ctrl+C dans le terminal. Tout est rangé comme à la fin. Un jeu, un plein écran ou ton Playprint qui s'ouvre l'arrêtent aussi.
6. La fin tient en une ligne, « PAGES » :
   - **Réussi** : toutes les pages ont été montrées, et ce que le script sait lire est bon.
   - **Raté** : la ligne dit quoi. Les autres pages sont quand même montrées.
   - **Pas concluant** : une partie a été annulée ou arrêtée, ou quelque chose n'a pas pu être vu. Recommence.

   Dans le terminal, « PAS VU » veut dire que le script n'a pas pu trancher, par exemple une case cochée trop vite pour savoir par qui : ce n'est ni bon ni mauvais. Si l'image d'une page manque, c'est écrit aussi : ne clique pas trop vite, une seconde par page suffit.

Une image de chaque page reste dans le dossier écrit à la fin, avec le rapport. Elles montrent le nom du dossier, donc ton nom de compte Windows : ne les publie pas. `npm run pass -- -Clean` les enlève.

## Ce que toi seul peux voir

- Les images sont nettes, et bien placées à gauche et en haut à droite.
- Aucun texte n'est coupé ni ne touche un autre.
- Le ton te va, et les couleurs vont avec l'app.

## Le double clic sur « Annuler »

Pendant qu'une mise à jour se télécharge, double-clique sur « Annuler », en bas de la fenêtre puis dans Réglages. **Attendu :** le téléchargement s'arrête et ne repart pas. Des tests le vérifient, à la souris et au clavier. En vrai, tu le verras à ta prochaine mise à jour de Playprint : les installateurs d'essai ne s'installent plus à la main.

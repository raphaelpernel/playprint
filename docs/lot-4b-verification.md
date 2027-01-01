# Lot 4, partie B · À vérifier par Raphaël

La mise à jour depuis Playprint. Les refus, les pannes, les calculs et les écrans sont déjà vérifiés par des tests et avec des données inventées. **Tu as fait l'essai guidé ci-dessous le 1er janvier 2027, avec succès** : la mise à jour proposée, refusée pendant un jeu, puis Playprint Test qui se ferme, s'installe et se rouvre avec les mêmes sessions. Restent non vus : la mise à jour de ton vrai Playprint depuis GitHub (rien n'est publié), « La fenêtre, à la main » si tu ne l'as pas faite, et les cas listés plus bas.

L'essai se fait avec « Playprint Test » : un autre programme, avec ses propres données, installé à côté du tien. Ton Playprint et tes heures ne sont pas touchés. Rien ne vient d'Internet, tout reste sur ce PC.

## L'essai guidé (environ 3 min)

**Il suffit pour savoir si une mise à jour marche en vrai.**

1. Une seule fois, dans le dossier du projet : `npm run update:build`, puis `npm run pass:tools`. Environ 10 minutes d'attente.
2. Quitte ton Playprint : clic droit sur son icône près de l'horloge, puis « Quitter ». Ferme tes jeux.
3. `npm run update:try`
   **Attendu :** soit une phrase dit ce qui empêche de commencer, soit Playprint Test s'ouvre et le terminal te guide. C'est toi qui cliques, jamais lui. Trois choses, dans l'ordre : la mise à jour est proposée, elle est refusée pendant un jeu, puis la vraie.
4. Après chacune, dis ce que tu as vu : Entrée si c'est bien ça, N sinon. N arrête l'essai. Chaque ligne précise si c'est toi ou le script qui l'a vu.
5. Pour arrêter à tout moment : Ctrl+C dans le terminal. Tout est rangé comme à la fin. Un jeu, un plein écran ou ton Playprint qui s'ouvre l'arrêtent aussi.
6. La fin tient en une ligne, « MISE À JOUR » :
   - **Réussi** : tout est bon.
   - **Raté** : la ligne dit quoi. Dis-le-moi, et ne publie rien.
   - **Pas concluant** : l'essai s'est arrêté ou n'a pas pu voir. Ça ne dit rien de la mise à jour : recommence.

Si tu fermes le terminal en plein milieu, Playprint Test se ferme aussi. `npm run pass -- -Clean` range alors ce qui reste.

## La fenêtre, à la main (1 min)

Avec ton Playprint, quand tu veux. Aucun programme ne bouge plus ta souris pour le vérifier.

- Attrape la barre du haut et déplace la fenêtre. **Attendu :** elle suit, sans changer de taille.
- Double-clique sur cette barre, deux fois de suite. **Attendu :** elle s'agrandit sans cacher la barre des tâches, puis reprend sa taille. Le bouton Agrandir fait pareil.
- Laisse la souris une seconde sur le bouton Agrandir. **Attendu :** Windows propose ses dispositions.
- Tire chaque bord, puis le coin en bas à droite vers l'intérieur. **Attendu :** seul ce bord bouge, et la fenêtre s'arrête à une taille où tout se lit encore.
- Clique sur la croix, puis relance Playprint par le menu Démarrer. **Attendu :** la même fenêtre revient, avec une seule icône près de l'horloge.
- Clic droit sur cette icône, puis « Quitter ». **Attendu :** l'icône disparaît.

## Ce qui ne se fait plus à la main

Les installateurs d'essai ne s'installent plus que dans le dossier d'un essai en cours. **Lancés à la main, ils refusent et n'écrivent rien** : aucun programme d'essai ne peut plus rester quelque part sur ton PC. L'essai à la main de cette page, qui commençait par là, est donc retiré.

L'essai guidé montre le principal : la mise à jour proposée, refusée pendant un jeu, puis la vraie. Le reste est vérifié par des tests, **pas vu en vrai** :

- annuler pendant le téléchargement, et un deuxième clic juste après ;
- un jeu ouvert pendant le téléchargement, ou pendant une pause du suivi ;
- GitHub qui ne répond pas, qui n'a pas la nouvelle version ou qui répond n'importe quoi, et un téléchargement coupé ;
- un fichier falsifié, et une installation qui meurt tout de suite.

**Si l'essai guidé dit « Raté », arrête-toi là et dis-le-moi.** Ne publie rien avant.

## Bon à savoir

- Avant chaque installation, Playprint garde une copie de tes données dans son dossier `copies`. Une fois la nouvelle version ouverte, il ne garde que les deux dernières.
- Playprint continue de compter pendant que l'installateur se prépare, et ne se ferme que lorsqu'il lui a donné son accord. Si l'installateur meurt avant ou n'est pas prêt en une minute, si un jeu s'est ouvert ou si tes données ont changé, Playprint reste ouvert, le dit et arrête l'installateur, qui n'a rien écrit.
- Si quelque chose tue l'installateur juste après cet accord, rien ne rouvre Playprint tout seul : ouvre-le toi-même. Il est resté dans son ancienne version, et te proposera à nouveau la mise à jour.
- « Tout effacer » ou restaurer une sauvegarde oublie la mise à jour proposée et le fichier déjà téléchargé.
- Si l'installateur s'arrête au milieu, il doit remettre l'ancien programme et rouvrir Playprint, qui dit alors que rien n'a été installé. S'il n'y arrive pas, il n'ouvre rien et te demande d'installer Playprint à nouveau. Ces cas ont été simulés, pas vus en vrai.
- **Si le courant se coupe pendant la seconde où le programme est écrit, Playprint peut ne plus s'ouvrir.** Télécharge l'installateur sur la page GitHub de Playprint et relance-le. Choisis « Installer par-dessus (conseillé) » s'il est proposé, sinon « Réinstaller », jamais un choix qui dit « Désinstaller ». Si aucun des deux n'est proposé, choisis « Annuler » et signale-le. Tes heures ne sont pas dans ce fichier : elles sont intactes.
- « Explorer sans activer » : Playprint ne demande rien à GitHub de lui-même tant que tu n'as pas activé le suivi ou cliqué sur « Vérifier maintenant ».
- La première version qui sait se mettre à jour s'installe encore à la main.
- Windows peut avertir au premier lancement d'un installateur téléchargé à la main : Playprint n'a pas de certificat payant.

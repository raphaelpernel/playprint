# Lot 4, partie B · À vérifier par Raphaël

La mise à jour depuis Playprint. Les refus, les pannes, les calculs et les écrans sont déjà vérifiés par des tests et avec des données inventées. **Aucune vraie installation n'a été lancée** : il reste à voir Playprint se fermer, s'installer et se rouvrir.

L'essai se fait avec « Playprint Test » : un autre programme, avec ses propres données, installé à côté du tien. Ton Playprint et tes heures ne sont pas touchés. Rien ne vient d'Internet, tout reste sur ce PC.

## L'essai guidé (environ 3 min)

**Commence par là : il suffit pour savoir si une mise à jour marche en vrai.** Le reste de cette page est pour aller plus loin, environ 20 minutes.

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

# Pour aller plus loin

Environ 20 minutes, plus la préparation, sans jeu ouvert.

## Préparer (une fois, environ 10 minutes d'attente)

Dans le dossier du projet :

1. `npm run update:build`
   **Attendu :** deux installateurs de « Playprint Test », 9.0.0 et 9.1.0, dans `.validation/update-try`. Les numéros sont inventés, et la clé est faite pour cet essai.
2. Lance l'installateur 9.0.0, puis ouvre Playprint Test. Termine le premier lancement avec « Activer le suivi ». À la dernière étape, « Vérifier les mises à jour » est allumé : laisse-le.
3. Ajoute un petit programme comme s'il était un jeu, par exemple le Bloc-notes, garde-le une minute au premier plan, puis ferme-le. Note le temps total. Donne-toi un pseudo et choisis un thème.
4. Dans le terminal : `npm run update:serve -- slow`. Laisse-le ouvert.

## Une mise à jour normale (5 min)

5. Dans Réglages, « Mises à jour », clique sur « Vérifier maintenant ».
   **Attendu :** « Playprint 9.1.0 est disponible », avec deux nouveautés. Aucune notification de Windows, aucun son.
6. Reviens dans l'Aperçu.
   **Attendu :** une bande en bas de la fenêtre dit la même chose, sans rien cacher.
7. Clique sur « Mettre à jour », puis sur « Annuler » pendant que la barre avance.
   **Attendu :** le téléchargement s'arrête tout de suite. « Rien n'a changé. »
8. Clique encore sur « Mettre à jour » et laisse faire, environ 30 secondes.
   **Attendu :** Playprint Test se ferme, une petite fenêtre d'installation avance toute seule, sans question, puis Playprint Test se rouvre, visible. La bande dit « Playprint est à jour : version 9.1.0 ».
9. Regarde le temps total, le pseudo, le thème et le suivi. L'ouverture avec Windows ne se vérifie pas ici : dans Playprint Test, ce réglage n'écrit rien dans Windows et s'oublie à la fermeture.
   **Attendu :** tout est comme avant. Il n'y a qu'une icône près de l'horloge.

## Quand il ne faut pas (5 min)

Pour revenir en arrière : désinstalle Playprint Test sans cocher la suppression des données, puis réinstalle la 9.0.0.

10. Ouvre ton « jeu » de l'étape 3, reviens dans Playprint Test et clique sur « Mettre à jour » depuis Réglages.
    **Attendu :** c'est refusé, et le message dit quel jeu fermer. Le jeu reste ouvert, le suivi continue.
11. Ferme le jeu, lance la mise à jour, et rouvre le jeu pendant que la barre avance.
    **Attendu :** le téléchargement finit, mais rien ne s'installe. Le bouton « Installer » attend que tu fermes le jeu.
12. Mets le suivi en pause, ouvre ton « jeu », puis clique sur « Installer ».
    **Attendu :** c'est refusé aussi, avec le nom du jeu, même en pause.
13. Ferme le jeu, laisse le suivi en pause, ferme la fenêtre avec la croix, rouvre-la depuis l'icône, puis installe.
    **Attendu :** après la mise à jour, le suivi est toujours en pause et la fenêtre est visible.

## Quand ça se passe mal (5 min)

Reviens à la 9.0.0. Pour chaque ligne, arrête le serveur avec Ctrl+C, relance-le avec le mot indiqué, puis essaie de mettre à jour.

| Commande | Attendu |
| --- | --- |
| serveur arrêté | « GitHub ne répond pas. » |
| `npm run update:serve -- none` | « GitHub ne donne pas la nouvelle version pour l'instant. » |
| `npm run update:serve -- broken` | « La réponse de GitHub n'est pas lisible. » |
| `npm run update:serve -- cut` | « Le téléchargement s'est interrompu. » |

À chaque fois, Playprint Test continue de fonctionner et de compter. Un fichier falsifié et une installation qui meurt tout de suite sont vérifiés par les tests, sans rien installer.

## Ranger

14. Arrête le serveur, désinstalle Playprint Test en cochant la suppression des données, et supprime le dossier `.validation/update-try`.

**Si Playprint Test ne se rouvre pas ou si un total change, arrête-toi là et dis-le-moi.** Ne publie rien avant.

## Bon à savoir

- Avant chaque installation, Playprint garde une copie de tes données dans son dossier `copies`. Une fois la nouvelle version ouverte, il ne garde que les deux dernières.
- Playprint continue de compter pendant que l'installateur se prépare, et ne se ferme que lorsqu'il lui a donné son accord. Si l'installateur meurt avant ou n'est pas prêt en une minute, si un jeu s'est ouvert ou si tes données ont changé, Playprint reste ouvert, le dit et arrête l'installateur, qui n'a rien écrit.
- Si quelque chose tue l'installateur juste après cet accord, rien ne rouvre Playprint tout seul : ouvre-le toi-même. Il est resté dans son ancienne version, et te proposera à nouveau la mise à jour.
- « Tout effacer » ou restaurer une sauvegarde oublie la mise à jour proposée et le fichier déjà téléchargé.
- Si l'installateur s'arrête au milieu, il doit remettre l'ancien programme et rouvrir Playprint, qui dit alors que rien n'a été installé. S'il n'y arrive pas, il n'ouvre rien et te demande d'installer Playprint à nouveau. Ces cas ont été simulés, pas vus en vrai.
- **Si le courant se coupe pendant la seconde où le programme est écrit, Playprint peut ne plus s'ouvrir.** Télécharge l'installateur sur la page GitHub de Playprint et relance-le, en choisissant « Installer par-dessus ». Tes heures ne sont pas dans ce fichier : elles sont intactes.
- « Explorer sans activer » : Playprint ne demande rien à GitHub de lui-même tant que tu n'as pas activé le suivi ou cliqué sur « Vérifier maintenant ».
- La première version qui sait se mettre à jour s'installe encore à la main.
- Windows peut avertir au premier lancement d'un installateur téléchargé à la main : Playprint n'a pas de certificat payant.

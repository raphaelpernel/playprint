# Lot 4 · Passer à la 0.4.0, puis les derniers essais

Environ 15 minutes, sans jeu ouvert. L'installateur est `Playprint_0.4.0_x64-setup.exe`, dans `target\release\bundle\nsis` du dossier de travail du lot 4G. Il remplace ta 0.3.0 et garde tes heures.

## Avant (1 min)

1. Ouvre la fenêtre de Playprint et vérifie, avec aucun jeu ouvert :
   - la carte en bas à gauche dit « En attente » et « Aucun jeu actif », ou « En pause ». Pas « En jeu », ni « Session suspendue » ;
   - ni cette carte (« Erreur »), ni « Aperçu », ni « Jeux » ne disent « Le suivi a un problème ».

   **Sinon, laisse Playprint ouvert, n'installe rien et dis-le-moi.** Ce que la 0.3.0 n'a pas pu enregistrer est perdu quand elle se ferme.
2. Dans « Jeux », note le temps de trois jeux, et ouvre leur fiche pour noter leurs sessions. Ne compare pas avec « Année » dans l'Aperçu : en janvier elle est presque vide.
3. Clic droit sur l'icône de Playprint près de l'horloge, puis « Quitter ».

## Installer (2 min)

4. Lance l'installateur. Si Windows affiche un écran bleu : « Informations complémentaires », puis « Exécuter quand même ».
5. « Suivant » à la bienvenue. Sur « Playprint est déjà là », garde **« Installer par-dessus (conseillé) »**, déjà coché, puis « Suivant » deux fois.
   **Ne choisis pas « Désinstaller l'ancienne version »** : elle ouvre l'ancien désinstalleur, dont la case « Supprimer les données de l'application » efface tes heures. Si tu y es arrivé, laisse la case décochée.
6. À la fin, « Ouvrir Playprint maintenant » et « Ajouter un raccourci sur le bureau » sont cochés. Décoche le raccourci si tu n'en veux pas, puis « Terminer ». Décocher ne retire pas un raccourci déjà là.

**Si un message dit « Playprint est ouvert » : « Annuler », jamais « OK ».** Ferme l'assistant, fais la vérification de l'étape 1, quitte Playprint (étape 3), puis relance l'installateur.

**Si l'installation s'arrête au milieu, ou si Playprint ne s'ouvre plus :** relance le même installateur. Choisis « Installer par-dessus (conseillé) » s'il est proposé, sinon « Réinstaller », jamais un choix qui dit « Désinstaller ». Si aucun des deux n'est proposé, « Annuler » et dis-le-moi. Ne désinstalle jamais. Tes heures sont rangées ailleurs que le programme.

La page de fin parle d'une « toute première ouverture » : la tienne est passée, rien ne te sera redemandé.

## Vérifier tes heures (2 min)

7. Dans « Jeux » et sur les fiches, compare avec l'étape 2. Réglages affiche « Playprint 0.4.0 ».
   **Attendu :** les mêmes temps, sessions, noms, jeux ignorés, images, pseudo et thème. « Ouvrir Playprint au démarrage de Windows » est resté comme avant.

**Si un nombre diffère, arrête-toi là, ne touche à rien (ni sauvegarde, ni restauration, ni désinstallation, ni 0.3.0) et dis-le-moi.** Playprint a copié tes heures avant de les changer, dans `playprint.v4.bak`, à côté de la base.

En bas de la fenêtre, Playprint propose de vérifier les nouvelles versions : réponds comme tu veux. Rien n'est publié, rien ne te sera proposé.

## Les essais, dans l'ordre (10 min)

8. **Sauvegarder d'abord.** Réglages, « Tes données », « Sauvegarder », dans Documents. **Attendu :** « Sauvegardé dans … ». Ce fichier est pour toi, il n'est pas à partager.
9. **Rewind.** Dans le menu, « Rewind », puis l'année 2026 si le choix est proposé. **Attendu :** ton empreinte se dessine sans à-coup, avec tes vrais jeux.
10. **Partager, puis coller.** Sur la dernière vue, « Partager », puis « Copier l'image ». Dans une conversation Discord à toi, Ctrl+V, sans envoyer. **Attendu :** la même image, lisible.
11. **PNG.** « Enregistrer en PNG » sur le Bureau, et ouvre le fichier. **Attendu :** la même image.
12. **Vraies images.** Dans « Jeux », laisse l'écran une minute. **Attendu :** aucune image n'est celle d'un autre jeu ; un jeu sans image garde ses initiales.
13. **Restaurer la sauvegarde de l'étape 8,** seulement si elle a dit « Sauvegardé dans … ». Réglages, « Choisir une sauvegarde », le fichier que tu viens de créer. Si les colonnes « Maintenant » et « Dans la sauvegarde » montrent les mêmes chiffres : « Remplacer mes données ». Si elles diffèrent : « Annuler » et dis-le-moi. Sans le message, ne restaure pas et dis-le-moi. **Attendu :** les mêmes nombres qu'avant. Des jeux peuvent dire « n'est plus installé » quelques secondes.

N'efface pas tes données : ce n'est pas dans ces essais.

## Pour le reste

- Restaurer, et effacer quand tu voudras l'essayer : [lot 4A](lot-4a-verification.md)
- La mise à jour et la fenêtre à la main : [lot 4B](lot-4b-verification.md)
- La carte, les jeux masqués : [lot 4C](lot-4c-verification.md)
- Le Rewind en détail : [lot 4D](lot-4d-verification.md)
- L'installateur : [lot 4E](lot-4e-verification.md)

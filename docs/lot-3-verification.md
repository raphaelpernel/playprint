# Lots 2 et 3 · À vérifier par Raphaël

Ton Playprint est en **0.1.0**. Tu passes directement à la **0.3.0** : tu reçois donc aussi tout le lot 2, que ton PC n'a jamais vu (tes jeux trouvés tout seuls, la pause, le verrouillage, la veille).

Environ 20 minutes, en une fois, pour les étapes 1 à 15. La dernière partie se vérifie plus tard, en jouant normalement. Avant toi, un essai dans la vraie fenêtre, avec des données inventées, a vérifié les écrans dans les deux thèmes, l'image téléchargée et le repos. Il a aussi vérifié la mise à jour depuis la 0.1.0 et la 0.2.0 sans perdre une heure, le comptage, la pause, la suppression d'une session, les gestes de la fenêtre, le démarrage masqué et la désinstallation. Ici, il ne reste que ce que seuls ton PC, tes heures et tes vrais jeux peuvent montrer.

Il te faut un jeu que tu n'as **jamais** ajouté à Playprint, et Discord. L'installateur est `Playprint_0.3.0_x64-setup.exe`, dans le dossier `target\release\bundle\nsis` du projet.

## Installer sans perdre tes heures (4 min)

1. Ouvre Playprint. Dans « Jeux associés », note le temps et le nombre de sessions de tes jeux (deux suffisent).
2. Clic droit sur l'icône de Playprint près de l'horloge, puis « Quitter ».
   **Attendu :** l'icône disparaît.
3. Double-clique sur l'installateur. Si Windows affiche un écran bleu : « Informations complémentaires », puis « Exécuter quand même ».
   **Attendu :** un assistant en français s'ouvre.
4. Clique sur « Suivant ». L'assistant dit que Playprint est déjà installé. Il conseille de désinstaller l'ancienne version, et cette réponse est cochée au départ : **ne la garde pas**. Choisis **« Ne pas désinstaller »**, puis « Suivant », encore « Suivant » pour le dossier si on te le demande, « Installer », « Suivant », et « Fermer » à la fin.
   **Attendu :** aucune question sur tes données. Si tu vois un jour la case « Supprimer les données de l'application », laisse-la **décochée** : c'est la seule qui efface tes heures.
5. Playprint s'ouvre à la fin de l'assistant. Sinon, ouvre-le par le menu Démarrer.
   **Attendu :** la fenêtre a changé d'allure et s'ouvre sur l'Aperçu, sans présentation de bienvenue. Dans « Jeux », tes jeux sont là, une seule fois chacun, sous le nom que tu leur avais donné, avec le temps et les sessions notés à l'étape 1. Si un nombre a changé, arrête-toi là et dis-le-moi.

## Tes jeux trouvés tout seuls (2 min)

6. Dans « Jeux », descends jusqu'à « Pas encore joués ».
   **Attendu :** tes jeux installés sont là sans que tu aies rien ajouté. Aucun n'a de temps ni de session. Les outils de Steam comme « Steamworks Common Redistributables » n'y sont pas. S'il y a une partie « à confirmer », Playprint n'est pas sûr du programme : rien n'est compté pour ces jeux, tu peux les laisser pour plus tard.
7. Clique sur les flèches rondes, à gauche de « Ajouter un jeu ».
   **Attendu :** une ligne par boutique : Steam avec un nombre de jeux, Epic Games, Battle.net. « Pas trouvé sur ce PC » n'est pas une erreur. Ferme.

## Ce qui ne doit rien compter (3 min)

8. Note le total de « 7 jours » dans l'Aperçu. Sans lancer de jeu, mets la fenêtre de Steam (ou d'un autre lanceur) au premier plan et laisse-la 1 minute 30. Fais pareil avec Discord. Reviens dans Playprint.
   **Attendu :** le total n'a pas bougé et aucune session n'est apparue. La carte en bas à gauche dit « En attente » et « Aucun jeu actif ».

## Jouer, partir, verrouiller, mettre en veille (9 min)

Prends le jeu que tu n'as jamais ajouté. Garde-le ouvert de l'étape 9 à l'étape 11. Les temps sont justes à quelques secondes près.

9. Lance-le comme d'habitude et joue 1 minute. Fais Alt+Tab vers une autre application, restes-y 1 minute, puis reviens au jeu et joue encore 1 minute. Ouvre Playprint, puis la fiche du jeu.
   **Attendu :** **une seule** session, d'environ 2 minutes : la minute passée ailleurs n'est pas comptée. La carte dit que la session est suspendue, puisque tu regardes Playprint. Si tu as deux écrans, garde Playprint visible sur l'autre pendant que tu joues : le temps y avance chaque seconde.
10. Reviens au jeu et joue 1 minute. Verrouille avec Windows + L, attends 1 minute, déverrouille, puis joue encore 1 minute et ouvre la fiche.
    **Attendu :** une session de plus, d'environ 1 minute, qui commence après le déverrouillage. La précédente s'est arrêtée au verrouillage. La minute verrouillée n'est comptée nulle part. Si tu es resté plus de 2 minutes hors du jeu avant d'y revenir, une session de plus commence aussi à ce moment : c'est normal.
11. Reviens au jeu, puis mets le PC en veille 1 minute par le menu Démarrer. Réveille-le, reviens au jeu et joue 2 minutes. Quitte le jeu et ouvre sa fiche.
    **Attendu :** encore une session de plus, commencée après le réveil. La veille n'est comptée nulle part. Le suivi peut mettre jusqu'à 30 secondes à reprendre : cette session peut donc faire 1 minute 30.
12. Regarde le total de la fiche, puis « 7 jours » dans l'Aperçu.
    **Attendu :** le total de la fiche est la somme de ses sessions, sauf celles marquées de moins de 30 secondes. « 7 jours » a augmenté d'autant depuis l'étape 8. Le jeu n'est plus dans « Pas encore joués ».

## La fenêtre (2 min)

13. Laisse la souris une seconde sur le bouton Agrandir, sans cliquer.
    **Attendu :** Windows propose ses dispositions. Choisis-en une : la fenêtre s'y place, et rien n'est coupé.
14. Clique une fois sur la barre du haut de la fenêtre, dans une zone vide. Appuie une fois sur la touche Alt, seule, et relâche. Clique ensuite sur « Jeux », puis sur « Aperçu ».
    **Attendu :** la page répond tout de suite. Un essai avait figé la fenêtre avec cette touche, c'est corrigé. Si la page ne répond pas, appuie sur Échap et dis-le-moi.
15. Clique sur la croix, puis regarde l'icône près de l'horloge. Un clic dessus rouvre la fenêtre. Mets le suivi en pause avec le bouton de la carte en bas à gauche, puis reprends.
    **Attendu :** l'icône est nette. Elle change pendant la pause, et revient comme avant.

## Plus tard, en jouant normalement

Dans l'ordre que tu veux, sans te presser.

- **Les images.** Ouvre « Jeux » et laisse l'écran ouvert une minute.
  **Attendu :** les images arrivent peu à peu, sans que rien ne bouge autour. Un jeu sans image garde ses initiales. Aucune image n'est celle d'un autre jeu. Sur la fiche de deux ou trois jeux, le titre, le bouton « … » et les trois boutons de la fenêtre se lisent bien sur l'image.
- **Les thèmes.** Dans « Réglages », choisis « Clair », puis « Sombre ».
  **Attendu :** toute la fenêtre change aussitôt, et tout se lit. Garde celui que tu préfères, ou « Système » pour suivre Windows.
- **Une vraie partie.** Joue comme d'habitude, avec tes pauses et tes Alt+Tab.
  **Attendu :** le temps te semble juste. Partir moins de 2 minutes garde la même session, partir plus longtemps en commence une autre.
- **La pause.** Mets le suivi en pause, joue 1 minute, puis reprends.
  **Attendu :** la minute n'est pas comptée.
- **Quitter.** Clic droit sur l'icône, « Quitter ». Joue 1 minute, puis rouvre Playprint.
  **Attendu :** le temps n'a pas bougé et tes sessions sont là.
- **Un jeu hors boutique.** S'il t'en manque un, lance-le, puis « Ajouter un jeu », « Un jeu ouvert », choisis sa fenêtre et « Ajouter ».
  **Attendu :** il compte dès que tu y retournes.
- **Un jeu à ignorer.** Sur la fiche d'un jeu, bouton « … », « Ignorer ce jeu ». Puis les flèches rondes et « Actualiser ».
  **Attendu :** il reste dans « Jeux ignorés ». « Ne plus ignorer » le remet avec ses heures.
- **Un écran à 150 %,** seulement si un des tiens est réglé ainsi dans Windows. Ne change pas tes réglages pour ce test. Déplace la fenêtre dessus.
  **Attendu :** tout tient dans la fenêtre, les textes et les images sont nets, et le bouton Agrandir répond encore.
- **Le démarrage de Windows.** Dans « Réglages », active « Ouvrir Playprint au démarrage de Windows ». Ouvre les Paramètres de Windows, « Applications », « Démarrage ».
  **Attendu :** Playprint est dans la liste, activé. À ton prochain redémarrage, ne touche à rien une minute : aucune fenêtre ne s'ouvre, l'icône est près de l'horloge et le suivi tourne. Si tu n'en veux pas, désactive l'option.

## À me dire

- Les temps de l'étape 1, avant et après.
- Un jeu qui manque, en double, compté à tort ou jamais compté.
- Une image fausse, coupée, ou absente alors que le jeu est sur Steam.
- Toute étape où le résultat est différent.

Pour voir tous les écrans et tous les états sans rien installer : `npm run screens`, puis <http://localhost:1430/preview.html>.

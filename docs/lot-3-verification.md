# Lot 3 · À vérifier par Raphaël

Environ 15 minutes, en une fois, quand tu ne joues pas. Le reste a été vérifié avant toi, avec des données inventées. Ici, il ne reste que ce que seuls ton PC, tes heures et tes vrais jeux peuvent montrer.

L'installateur est `Playprint_0.3.0_x64-setup.exe`, dans le dossier `target\release\bundle\nsis` du projet.

## Installer sans perdre tes heures (4 min)

1. Ouvre Playprint. Note le temps total de deux jeux et leur nombre de sessions.
2. Clic droit sur l'icône de Playprint près de l'horloge, puis « Quitter ».
   **Attendu :** l'icône disparaît.
3. Double-clique sur l'installateur. Si Windows affiche un écran bleu : « Informations complémentaires », puis « Exécuter quand même ».
   **Attendu :** un assistant en français s'ouvre.
4. Clique sur « Suivant ». L'assistant dit que Playprint est déjà installé. Il conseille de désinstaller l'ancienne version, et cette réponse est cochée au départ : **ne la garde pas**. Choisis **« Ne pas désinstaller »**, puis « Suivant », encore « Suivant » pour le dossier si on te le demande, « Installer », « Suivant », et « Fermer » à la fin.
   **Attendu :** aucune question sur tes données. Si tu vois un jour la case « Supprimer les données de l'application », laisse-la **décochée** : c'est la seule qui efface tes heures.
5. Playprint s'ouvre à la fin de l'assistant. Sinon, ouvre-le par le menu Démarrer.
   **Attendu :** il s'ouvre sur l'Aperçu, sans présentation de bienvenue. Dans « Jeux », tes deux jeux ont le temps et les sessions notés à l'étape 1, et un jeu que tu ignorais l'est toujours. D'autres jeux de ton PC peuvent apparaître plus bas, dans « Pas encore joués » : c'est normal, ta version d'avant ne les cherchait peut-être pas. Si un nombre a changé, arrête-toi là et dis-le-moi.

## Tes jeux et leurs images (3 min)

6. Ouvre « Jeux » et laisse l'écran ouvert une minute.
   **Attendu :** les images arrivent peu à peu, sans que rien ne bouge autour. Un jeu sans image garde ses initiales. Aucune image n'est celle d'un autre jeu.
7. Ouvre la fiche de deux ou trois jeux, dont un qui n'est pas sur Steam.
   **Attendu :** le titre, le bouton « … » et les trois boutons de la fenêtre se lisent toujours bien sur l'image.
8. Ouvre « Réglages », choisis le thème « Clair », puis « Sombre ». Reviens voir l'Aperçu et une fiche dans chacun.
   **Attendu :** toute la fenêtre change aussitôt, et tout se lit. Garde celui que tu préfères, ou « Système » pour suivre Windows.

## Jouer (4 min)

9. Lance un jeu et joue 2 minutes, puis reviens dans Playprint. Si tu as deux écrans, garde Playprint visible sur l'autre.
   **Attendu :** la carte en bas à gauche montre le jeu. Sur le deuxième écran, le temps avance chaque seconde. Quand tu reviens dans Playprint, le jeu est dit suspendu et le temps s'arrête.
10. Quitte le jeu et ouvre sa fiche.
    **Attendu :** une nouvelle session d'environ 2 minutes. Le total de la fiche a augmenté d'autant, et celui de « 7 jours » dans l'Aperçu aussi.

## La fenêtre (2 min)

11. Laisse la souris une seconde sur le bouton Agrandir, sans cliquer.
    **Attendu :** Windows propose ses dispositions. Choisis-en une : la fenêtre s'y place, et rien n'est coupé.
12. Clique sur la croix, puis regarde l'icône près de l'horloge. Un clic dessus rouvre la fenêtre. Mets le suivi en pause avec le bouton de la carte en bas à gauche, puis reprends.
    **Attendu :** l'icône est nette. Elle change pendant la pause, et revient comme avant.
13. Seulement si un de tes écrans est réglé sur 150 % dans Windows : déplace la fenêtre sur cet écran. Ne change pas tes réglages pour ce test.
    **Attendu :** tout tient dans la fenêtre, les textes et les images sont nets, et le bouton Agrandir répond encore.

## Avec Windows (2 min, puis à ton prochain redémarrage)

14. Dans « Réglages », active « Ouvrir Playprint au démarrage de Windows ». Ouvre les Paramètres de Windows, « Applications », « Démarrage ».
    **Attendu :** Playprint est dans la liste, activé.
15. La prochaine fois que tu redémarres le PC, ne touche à rien une minute.
    **Attendu :** aucune fenêtre ne s'ouvre et rien ne passe devant. L'icône est près de l'horloge et le suivi tourne. Si tu ne veux pas de ce démarrage, désactive l'option.

## À me dire

- Les deux temps de l'étape 1, avant et après.
- Une image fausse, coupée ou absente alors que le jeu est sur Steam.
- Toute étape où le résultat est différent.

Pour voir tous les écrans et tous les états sans rien installer : `npm run screens`, puis <http://localhost:1430/preview.html>.

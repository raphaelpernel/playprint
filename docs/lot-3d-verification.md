# Lot 3, partie D · À vérifier par Raphaël

Environ 10 minutes, en une fois, quand tu ne joues pas. Seulement ce que la vraie fenêtre, le démarrage de Windows et l'installateur peuvent montrer : les écrans ont été vérifiés dans la page d'aperçu, avec des données inventées.

Pour voir tous les écrans et tous les états sans rien installer : `npm run screens`, puis <http://localhost:1430/preview.html>. Les états « Premier lancement » montrent chaque étape.

## Ta mise à jour (2 min)

1. Quitte Playprint, puis lance l'installateur de la version 0.3.0. Choisis « Ne pas désinstaller ».
   **Attendu :** Playprint s'ouvre directement sur l'Aperçu, sans premier lancement. Tes heures sont les mêmes, et le suivi est comme tu l'avais laissé, en pause ou non.
2. Ouvre « Réglages », en bas du menu.
   **Attendu :** la version est 0.3.0. « Ouvrir Playprint au démarrage de Windows » est désactivé.

## Les réglages (3 min)

3. Change le thème, puis écris un pseudo.
   **Attendu :** le thème change aussitôt, sur toute la fenêtre. Le pseudo et son initiale apparaissent en bas du menu. Quitte et rouvre Playprint : les deux sont gardés.
4. Désactive « Télécharger les images manquantes », puis ouvre « Jeux ».
   **Attendu :** les images déjà là restent. Un jeu sans image garde ses initiales. Réactive-le si tu veux.
5. Mets le suivi en pause depuis Réglages, puis reprends.
   **Attendu :** l'icône près de l'horloge change en même temps.

Ne teste « Supprimer les images gardées » que si tu acceptes de perdre celles que tu as choisies toi-même.

## Le démarrage avec Windows (3 min)

6. Active « Ouvrir Playprint au démarrage de Windows ». Ouvre les Paramètres de Windows, « Applications », « Démarrage ».
   **Attendu :** Playprint est dans la liste, activé.
7. Désactive-le dans cette liste, puis reviens dans Playprint.
   **Attendu :** l'interrupteur est désactivé, avec une phrase qui dit où l'autoriser. Playprint ne passe pas outre. Réactive-le dans Windows.
8. Redémarre le PC quand cela t'arrange.
   **Attendu :** aucune fenêtre ne s'ouvre et rien ne passe devant. L'icône est près de l'horloge. Un clic ouvre la fenêtre. Si le suivi était en pause, il l'est encore.

## Le premier lancement, chez un ami ou sur un autre compte Windows (3 min)

Ne supprime pas tes données pour l'essayer : elles seraient perdues.

9. Installe Playprint, ouvre-le, va jusqu'à « Mes jeux », décoche un jeu, puis ferme la fenêtre et rouvre-la par l'icône. Fais aussi l'essai avec « Quitter ».
   **Attendu :** la même étape revient. L'icône dit que le suivi n'est pas activé. Après « Quitter », le jeu est de nouveau coché : rien n'est enregistré avant « Continuer ».
10. Termine par « Explorer sans activer », puis joue deux minutes.
    **Attendu :** chaque écran dit que le suivi n'est pas activé, et rien n'est compté.
11. Clique sur « Activer le suivi », puis rejoue deux minutes.
    **Attendu :** seule cette deuxième partie est comptée.
12. Active l'ouverture au démarrage, puis désinstalle Playprint.
    **Attendu :** il n'est plus dans la liste « Démarrage » de Windows.

## Limite connue

Si tu choisis « Désinstaller avant d'installer » dans l'assistant, puis que tu annules l'installation, la ligne de démarrage reste dans Windows alors que Playprint n'est plus là. Elle est sans effet, et disparaît si tu réinstalles puis désinstalles.

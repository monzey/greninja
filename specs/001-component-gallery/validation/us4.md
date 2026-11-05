# Validation US4 — clavier et échelle

Les captures à 100 % et 200 % montrent les cibles réellement focalisées : Button,
Text Input, Switch, Slider et action contenue dans Panel. La vue défile pour révéler
la cible ; les libellés se replient et restent lisibles dans une fenêtre de 672×540.

| Cas | Résultat / preuve |
| --- | --- |
| Tab et activation du Button | Réussi, captures/button-keyboard.png |
| Champ natif dans le même parcours | Réussi, captures/text-input-keyboard.png |
| Slider au clavier | Réussi, captures/slider-keyboard.png |
| 200 % Button | Réussi, captures/gallery-200.png |
| 200 % Text Input | Réussi, captures/text-input-200.png |
| 200 % Switch | Réussi, captures/switch-200.png |
| 200 % Slider | Réussi, captures/slider-200.png |
| 200 % Panel | Réussi, captures/panel-200.png |
| Traversée avant/arrière champ natif et contrôle adapté, disabled exclu | Réussi, test focus_navigation.rs avec opérations Iced réelles |
| Seuils des couleurs source | Voir contrast.md ; texte et focus passent sur les trois surfaces |

La variation d'échelle provient de la commande « Échelle : 100 % / 200 % » de la galerie.
Ce n'est pas une validation de changement de DPI entre plusieurs moniteurs.
Le filet est dérivé du token et divisé par le facteur effectif ; une mesure physique
exhaustive pixel par pixel n'a pas été effectuée.

Le contour discret sous 3:1 sur certaines surfaces n'est pas accepté comme seul indicateur
fonctionnel. Le focus utilise l'accent, qui dépasse 3:1 sur les fonds inspectés.
Lecteur d'écran et arbre accessible : hors périmètre, aucune conformité intégrale annoncée.

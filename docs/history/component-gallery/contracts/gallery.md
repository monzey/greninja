# Contrat utilisateur — Galerie et composants

Ce contrat est indépendant du framework. Il précise [requirements.md](../requirements.md) et le [modèle](../data-model.md) sans adopter de nouvelles décisions artistiques.

## Navigation de galerie

Une navigation nommée donne accès aux cinq composants. Chaque vue présente rôle, variantes candidates, matrice d'états applicables, exemples manipulables, résultat ou valeur et références visuelles. Les commandes Comparer, Réinitialiser, profils de mouvement et réduction locale sont accessibles au clavier, avec libellé visible et focus identifiable.

Ordre : navigation des composants, commandes de la vue, premier exemple et ses enfants, second exemple et ses enfants, réglages/inspection. L'ordre du document reste identique après réagencement. Tab et Maj+Tab parcourent tous les contrôles actifs dans les deux sens, sans enfermer l'utilisateur dans une sous-zone ; la traversée peut reboucler au niveau de l'unique fenêtre. Le focus hors du viewport provoque un défilement minimal pour le rendre visible. Aucun changement de focus automatique pendant une simple animation.

## Composants

| Composant | Entrées et résultat | Clavier | États et contraintes |
| --- | --- | --- | --- |
| Button | Libellé, enabled ; une activation incrémente le résultat de démonstration | Tab ; Entrée/Espace ; une activation au relâchement valide | Normal, hover, pressed, focus, disabled ; ni répétition de touche ni double émission souris/clavier. |
| Text Input | Libellé, chaîne, enabled, erreur textuelle éventuelle ; modification visible | Édition usuelle, sélection, déplacement du curseur, copier/coller, effacer ; Tab quitte le champ | Vide, rempli, erreur, hover, focus, disabled ; pression par pointeur observée pendant sélection/placement du curseur, sans imposer une variante artistique pressed. |
| Switch | Libellé, booléen, enabled ; état et valeur visibles | Tab, Espace pour basculer une fois | Normal, hover, pressed, focus, disabled ; conservation de valeur si disabled. |
| Slider | Libellé, bornes, pas, valeur, enabled ; valeur numérique visible | Tab ; Droite/Haut + un pas ; Gauche/Bas − un pas ; Début minimum ; Fin maximum | Normal, hover, pressed/glissement, focus, disabled ; aucune modification au seul survol ; pas de dépendance à la position du pointeur pour le clavier. |
| Panel | Titre/contenu et enfants ; surface et composition inspectables | Aucun arrêt pour le conteneur ; accès aux enfants | Conteneur structurel ; hover, pressed, focus et disabled propres non applicables, indiqué explicitement. |

Les actions désactivées restent identifiables, ne changent aucune valeur et n'entrent pas dans le parcours Tab. Le focus reste visible durant hover/pressed. Annulation, désactivation ou perte de focus supprime toute pression en attente. Les valeurs essentielles, erreurs et résultats ne reposent ni sur la couleur seule ni sur une animation.

## Comparaison et références

Deux exemples du même composant sont présentés simultanément avec contenu initial équivalent. Les références de surfaces, contours, espacements et typographies sont consultables côte à côte. À largeur insuffisante, défilement horizontal du comparateur ou réagencement conservant les deux exemples dans la même vue ; chaque cible reste atteignable au clavier et remise en vue au focus.

Des commandes accessibles au clavier sélectionnent, pour chaque exemple, des candidats de surface, contour, espacement et typographie issus des tokens existants. Elles modifient uniquement cet exemple, affichent les références et le statut « Expérimental », et restent réinitialisables. Aucun éditeur libre de tokens.

Les associations encore ouvertes portent « Expérimental » et une question liée aux sources. Les variantes de départ sont des candidats documentés, pas des variantes normatives nouvellement adoptées. La référence signifie les tokens et principes établis ; les associations spécifiques non décidées restent signalées même dans l'exemple initial.

Réinitialiser restaure les exemples et les réglages d'essais locaux, annule les transitions et conserve la préférence système courante. Aucun bouton d'adoption, d'export de tokens ou d'écriture de marque.

## Mouvement et diagnostics

Sélection et rejeu des trois durées et deux courbes sémantiques existantes ; le changement fonctionnel ne dépend jamais de la fin de transition. La réduction effective est activée si le système est Reduce ou Unknown, ou si la réduction locale est activée ; la préférence inconnue est indiquée explicitement. Sans animation, les mêmes états finaux restent lisibles.

Tokens ou polices manquants : diagnostic visible et échec de validation de référence. Portail absent : galerie utilisable avec réduction effective et diagnostic de préférence inconnue ; la priorité système ne peut être déclarée vérifiée sans test de portail réussi.

## Acceptation

Le parcours complet de SC-003, les interactions de l'histoire 1, les dix inversions de SC-004 et les comparaisons de SC-002 doivent réussir. Vérifier les contrastes selon les seuils et exceptions de requirements.md, section « Critères de contraste » : texte actif/information 4,5:1, indicateurs fonctionnels et focus 3:1, contenu désactivé sans seuil numérique mais identifiable, contours décoratifs exclus. Mesurer après composition alpha sur chaque fond réellement employé ; un écart de source est enregistré, sans correction arbitraire des tokens. Vérifier 100 % et 200 %, fenêtre étroite, texte long et erreurs. Les preuves doivent identifier chaque cas réellement testé.

Les lecteurs d'écran et l'exposition aux technologies d'assistance sont reportés pour cette version conformément à la constitution 2.0.0. Cette exclusion n'autorise aucune réduction du contrat clavier ou visuel.

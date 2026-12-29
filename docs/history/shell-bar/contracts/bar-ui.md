# Contrat de la barre

## Composition et interactions

Une surface supérieure par sortie active, pleine largeur logique, couche Top, ancrée haut/gauche/droite, marges nulles, réservation positive égale à la hauteur calculée. Aucune surface de fenêtre classique de repli si la réservation n’est pas supportée : diagnostic d’affichage explicite.

À gauche, les espaces ordinaires de cette sortie, tri par numéro puis adresse nommée ; à droite, HH:MM dans une zone de largeur stable. Rangée d’espaces horizontalement défilante ; l’espace focalisé est automatiquement rendu visible. Les libellés trop longs sont tronqués avec nom complet accessible, infobulle au survol et libellé complet au focus clavier. L’heure ne disparaît pas lors du débordement. Les contrôles désactivés ne déclenchent pas de commande.

L’espace actif porte un indicateur textuel « actif » en plus du traitement visuel existant. Ce statut ne détourne pas l’état pressed d’un bouton. Une perte IPC remplace la navigation par « Espaces indisponibles » ; le diagnostic est accessible, l’heure reste affichée. Un refus d’activation est annoncé sans masquer l’état confirmé.

Par défaut clavier None. L’engagement explicite défini dans [shell-cli.md](shell-cli.md) permet Tab/Maj+Tab, Entrée/Espace et Échap. Aucun focus sur horloge, statut ou surface décorative. Les changements passifs ne modifient ni le focus natif ni l’ordre de navigation ; la disparition d’un contrôle focalisé choisit le voisin disponible ou libère l’engagement si aucun contrôle ne reste.

## Rôles et tokens réutilisés

Sources normatives : [direction artistique](../../../../.agents/skills/brand-director/references/art-direction.md), [contrat de tokens](../../../../.agents/skills/brand-director/references/token-contract.md), [tokens](../../../../tokens/brand.tokens.json).

| Rôle | Chemins existants | Justification de marque |
|---|---|---|
| Fond de barre | `color.surface.default` | Une surface se distingue par sa luminosité |
| Texte et heure | `color.text.primary`, `font.body`, `font.label`, `font.family.sans` | Body/Label pour contenu et navigation ; pas de Display dans le chrome |
| Texte secondaire | `color.text.muted` | Le secondaire ne concurrence pas le contenu |
| Sélection / focus | `color.accent.default`, `color.accent.quiet`, `color.contour.strong`, `border.width.hairline` | Accent réservé aux états et interactions |
| Indisponibilité / échec | `color.etat.avertissement`, `color.etat.erreur`, avec texte | Une couleur ne porte pas seule le sens |
| Espaces | `space.micro`, `space.compact`, `space.standard` | Chrome permanent dense et régulier |
| Boutons | `radius.compact` et styles Milotic existants | Forme compacte légèrement adoucie |
| Retour d’interaction | `motion.duration.feedback`, `motion.easing.standard` | Réponse immédiate ; mouvement réduit prioritaire |

La hauteur résulte de la hauteur réelle des contrôles et de leurs espacements issus des tokens, pas d’un nouveau nombre de design. La réservation suit la taille finale configurée ; filet d’un pixel physique adapté à l’échelle. Les extrémités de la surface accolée aux bords n’imposent pas le rayon d’un panneau flottant ; aucun ajout d’ombre `shadow.float`. L’horloge garde une largeur stable et des chiffres tabulaires si disponibles dans la police existante. Aucun token modifié par ce plan.

## Accessibilité

Un arbre par surface : nom « Barre Milotic — NOM », groupe « Espaces de travail », boutons nommés selon le nom complet de l’espace, état actif annoncé et état désactivé fidèle. Horloge et statut exposés comme texte nommé ; ne pas faire annoncer chaque tick de l’horloge comme alerte. Nom complet, statut actif et disponibilité ne dépendent ni de couleur ni d’animation.

Actions Click/Focus routées vers la surface et l’espace identifiés ; valider présence et génération au moment de leur traitement. Une action Focus engage aussi le clavier natif, sans se limiter au focus interne Iced. Une action Click seule n’impose pas un engagement clavier permanent. Suppression de surface retire l’arbre ; focus natif et focus accessible restent synchronisés. Les rectangles sont relatifs à la surface ; ne pas promettre de coordonnées globales Wayland non disponibles.

## Acceptation visuelle

Tests hors écran tiny-skia, Instrument Sans issu de devenv, temps figé, largeurs 640/1920 et échelles 1/2. Vérifier état actif, focus, indisponibilité, débordement et mouvement réduit. Texte normal contraste ≥4,5:1, indicateur de focus et éléments non textuels nécessaires ≥3:1 contre leur voisinage. Captures candidates sous `target/visual-candidates/shell-bar/` ; aucune nouvelle référence approuvée automatiquement. Une difficulté de contraste ou un rôle absent doit être résolu selon brand-director avant acceptation, pas contourné par une valeur brute.

# Validation US1 — composants

Exécution native Linux/Wayland sous Hyprland 0.55.2, 2026-11-04.
Les captures sont limitées à la fenêtre de galerie. Les scénarios clavier partent chacun
d'une nouvelle instance et utilisent des entrées réelles envoyées à cette fenêtre.

| Composant / cas | Observation | Preuve |
| --- | --- | --- |
| Button, focus et activation Espace | Contour visible et compteur passé à 1 | captures/button-keyboard.png |
| Button, hover | Retour de survol visible sans activation | captures/button-hover.png |
| Button, pressed | Retour de pression visible, compteur encore à 0 avant relâchement | captures/button-pressed.png |
| Button, disabled | Libellé atténué, compteur 0 et commande Réactiver disponible | captures/button-disabled.png |
| Text Input, saisie et erreur | « abcé » saisi ; explication d'erreur visible, indépendante de la couleur | captures/text-input-error.png |
| Text Input, sélection/remplacement | Ctrl+A sur « abc », puis « z » : valeur remplacée par « z » | captures/text-input-selection.png |
| Switch, clavier | Espace bascule vers Activé, état textuel et focus visibles | captures/switch-keyboard.png |
| Slider, clavier sans survol nécessaire | Fin, Début puis Droite aboutissent à 1 sur [0,100], pas 1 | captures/slider-keyboard.png |
| Panel, composition | Action enfant atteinte, conteneur sans arrêt propre dans le parcours | captures/panel-keyboard.png |

Tests d'événements Iced complémentaires : activation unique, refus d'activation disabled,
exclusion du champ disabled du focus, Slider borné et annulation d'une pression à la perte
de focus fenêtre. Ces tests ne remplacent pas les captures pour juger les détails visuels.

Compléments vérifiés : saisie de cent caractères sans destruction de la disposition
(captures/text-input-long.png), effacement par Ctrl+A/Retour arrière
(captures/text-input-empty.png). Copier/coller Unicode a été vérifié sur le widget natif
avec un presse-papiers en mémoire, sans lire ni modifier celui du bureau. Le glissement
borné et l'annulation à la perte de fenêtre ont été vérifiés par événements Iced réels.

La tentative d'injection d'un clic pointeur via le compositeur n'a pas démontré un
glissement natif : la capture retenue est seulement slider-hover.png. Ne pas la présenter
comme une preuve de glissement. Les combinaisons graphiques exhaustives restent distinctes
de ces preuves ciblées ; voir acceptance.md.

Deux régressions supplémentaires sont couvertes : la réactivation d'un champ disabled ne
restaure pas son ancien focus ; un reset annule une activation en attente avant l'événement
suivant, même sans redraw intermédiaire. Les tests ont échoué avant correction, puis sont
repris dans la vérification finale.

# Essai Aurora interactif — 2026-11-05

Exemple isolé, sans modification des composants ni de l’acceptation de la galerie.
Le shader dessine le panneau et les lumières ; le contrôle Milotic assure le clic,
le focus et l’activation clavier. La position du pointeur est transmise par une
mouse_area englobante, car Stack masque le curseur des couches sous le bouton.

## Contrôles exécutés

- `devenv shell -- env ICED_TEST_BACKEND=wgpu cargo test --locked -p component-gallery --example aurora -- --nocapture` : 4 tests réussis.
- Rendu Vulkan hors écran : NVIDIA GeForce RTX 4060, pilote 595.71.05.
  Shader validé, frames à 0/1/30 secondes, texture RGBA8 640 × 360, échelle 1.
- Simulator iced_test : clic puis Entrée sur le bouton (deux activations),
  émission des coordonnées du pointeur ; aucune entrée envoyée au bureau.
- Pause/reprise/redémarrage et redéclenchement de l’onde vérifiés avec des temps injectés.
- Capture du panneau complet : 1000 × 740 logiques, échelle 2, wgpu,
  Instrument Sans chargé depuis les polices devenv. Animation à 30 s,
  impulsion initiale à 0,25 s (révisée ensuite à 0,03 s), position du halo et transitions du contrôle fixées.
- `cargo fmt --all -- --check` et Clippy de la cible exemple avec
  `--locked -- -D warnings`, dans devenv : succès.

Capture candidate inspectée :
`target/aurora-candidates/panel-1793907584345005725-wgpu.png`.
Les coins du panneau ont été corrigés pour tenir compte de la conversion sRGB.
La capture est une candidate, sans approbation artistique ni référence créée.

## Limites

Aucune fenêtre ouverte. Plein écran Wayland, navigation Tab réelle, performances,
charge GPU et qualité du mouvement restent à apprécier manuellement.
Le test clavier vérifie Entrée après focus par clic ; il ne prouve pas le parcours
Tab de l’application. Le suivi visuel du halo repose sur le shader et les messages
de coordonnées, sans comparaison automatisée entre deux positions de survol.
La préférence système de mouvement réduit n’est pas connectée à cet exemple ;
Pause arrête aurore et impulsions et conserve le survol statique.
Géométrie du bouton fixe et dupliquée dans WGSL : transmettre les bornes du layout
avant de transformer cette expérience en composant réutilisable.

## Révision bouton et saisie — 2026-11-05

La durée d’impulsion de 1,2 s est remplacée par le token feedback (120 ms),
avec la courbe standard et l’accent du Design. L’éclair reste dans le bouton.
Aucun token ni fait de marque modifié. Le champ de saisie Milotic est ajouté.

Les quatre tests passent après modification : extinction à 120 ms, progression
intermédiaire, redéclenchement, pause, rendu Vulkan et saisie accentuée « é »
transmise à l’état applicatif, clic et Entrée. Clippy passe.
Capture candidate inspectée :
`target/aurora-candidates/panel-1793908715406686858-wgpu.png`.
Le champ est focus dans cette capture ; elle ne prouve pas l’exclusivité du focus.
Les opérations de focus au clic sont reprises de la galerie et restent à
apprécier en recette réelle. La coupure de l’aurore n’est pas corrigée ici.

## Focus animé et panneau ouvrable — 2026-11-05

- Bordure du champ : interpolation contour → accent sur feedback (120 ms),
  courbe standard, sans mouvement de géométrie ni délai de saisie.
- Panneau sous la scène : déploiement de hauteur sur travel (240 ms), même courbe.
  Le bouton inverse la trajectoire depuis la valeur courante ; Échap ferme.
- Réutilisation du suivi portail de la galerie. Préférence Reduce ou Unknown :
  aurore statique, transitions immédiates. Pause impose aussi le mode réduit ;
  Reprendre ne lève pas la préférence système.
- Six tests réussis avec ICED_TEST_BACKEND=wgpu, dans devenv : comportement
  existant, clic du déclencheur, focus intermédiaire puis terminé, inversion
  continue du panneau et application immédiate de la réduction du mouvement.
  Les préférences sont injectées ; le portail réel n’est pas testé.
- Clippy avec -D warnings et fmt --check : succès.
- Capture ouverte inspectée :
  target/aurora-candidates/panel-1793909957534054879-wgpu.png.
  Même viewport/police/échelle que précédemment. Elle montre le focus et le
  panneau ouverts à valeurs fixes, sans prouver une transition native.
  Le Simulator n’applique pas les messages Input à la vue pendant la capture :
  le texte du panneau reste celui de l’état initial.
- Aucune recette de bureau ou mesure de fluidité exécutée. La coupure de
  l’aurore reste hors de cette modification.

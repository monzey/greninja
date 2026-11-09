# Aurora

Exemple autonome Iced/wgpu : panneau arrondi avec aurore et particules,
bouton avec halo suivant le pointeur et feedback lumineux au clic ou à Entrée/Espace après
focus (Tab / Maj+Tab). Pause arrête l’aurore et supprime les impulsions,
en conservant un survol statique. Recommencer remet les temps à zéro.
La fenêtre démarre en plein écran. Aucun changement à la
galerie ni nouvelle dépendance.

Depuis la racine du dépôt :

```sh
devenv shell -- env ICED_BACKEND=wgpu cargo run --locked --release -p component-gallery --example aurora
```

Fermer avec le raccourci habituel du gestionnaire de fenêtres.

Vérifications hors écran :

```sh
devenv shell -- env ICED_TEST_BACKEND=wgpu cargo test --locked -p component-gallery --example aurora -- --nocapture
devenv shell -- cargo clippy --locked -p component-gallery --example aurora -- -D warnings
devenv shell -- cargo fmt --all -- --check
```

Le test GPU exige Vulkan, rend à 640 × 360, échelle 1, sans police ni fenêtre,
aux instants 0, 1 et 30 secondes. Il vérifie la validation GPU et les pixels
opaques/non noirs, et écrit une capture candidate à 30 secondes dans
`target/aurora-candidates/aurora-30s.png`. Il ne remplace aucune référence
approuvée. Les différences entre pilotes ne font pas l'objet d'une comparaison
pixel à pixel.

Les tests de l’exemple se trouvent dans
`milotic/apps/component-gallery/tests/support/aurora.rs`. Un Simulator iced_test vérifie
le clic puis Entrée sur le contrôle Milotic et produit une capture du panneau
complet à 1000 × 740 logiques, échelle 2, avec Instrument Sans fourni par devenv.
Les captures sont nommées `target/aurora-candidates/panel-*-wgpu.png` :
elles restent candidates, sans comparaison ni approbation automatique.

Le shader dessine le fond et les effets du bouton dans une seule passe.
La géométrie du bouton est partagée par convention (240 × 56, retrait de 40 px)
entre la vue et le shader ; elle devra être transmise depuis le layout avant
une intégration générique. Le panneau de cet essai a une hauteur fixe de 460 px.
La préférence système de mouvement réduit est suivie via le même portail que
la galerie. Réduction demandée ou préférence inconnue : rendu statique et
changements d’état immédiats. Pause force aussi ce comportement ; Reprendre
ne peut pas outrepasser la préférence système.

Le passage en plein écran sous Wayland, la navigation Tab réelle, la fluidité
et la charge GPU restent à apprécier manuellement. La simulation procédurale est déterministe et basée sur le temps,
sans simulation physique ni assets externes.

Le feedback utilise `motion.duration.feedback` (120 ms) et
`motion.easing.standard` depuis le Design Milotic, sans durée propre au shader.
L’accent du bouton vient de `color.accent.default`. L’effet reste dans le bouton,
conformément à « Doux, rapide […] Pas d’effet exagéré ».
Le champ « Nom de l’expérience » utilise le text_input Milotic (saisie, sélection,
bordure de focus). Les clics et Tab emploient les opérations de focus existantes.


Le focus du champ interpole la bordure du contour vers l’accent en 120 ms
(`motion.duration.feedback`). Le panneau « Détails de l’expérience » se déplie
en 240 ms (`motion.duration.travel`), avec la courbe `motion.easing.standard`.
Le bouton « Afficher / Masquer les détails » inverse la transition sans saut ;
Échap ferme le panneau. Son texte reprend le nom saisi. Sans mouvement, il
s’ouvre et se ferme immédiatement. Aucun token supplémentaire.

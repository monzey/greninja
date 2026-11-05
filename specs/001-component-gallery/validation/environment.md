# Environnement de validation

Date : 2026-11-04.

- Environnement Nix/devenv déclaré dans `devenv.nix` et `devenv.yaml`, entrées verrouillées dans `devenv.lock`.
- `cargo check --workspace` : réussi depuis `devenv shell` pour la fenêtre minimale.
- rustc 1.99.0 (b940084d7 2026-09-28), cargo 1.99.0 (5f94df478 2026-08-27).
- Iced 0.14.0 ; iced_widget 0.14.2 ; ashpd 0.13.13 (voir Cargo.lock).
- Familles Instrument Sans et IBM Plex Mono présentes dans le paquet Google Fonts déclaré ; chargement applicatif pas encore réalisé.
- Fenêtre minimale ouverte, identifiée par Hyprland : titre « () - Iced », xwayland=false. Build et exécution natifs Wayland réussis ; recette des composants en attente.

Ce relevé ne constitue pas une validation de livraison.

## Galerie composée

- Build, tests et Clippy exécutés depuis devenv avec Cargo.lock ; fichiers de verrouillage
  conservés pour reproduire les dépendances exactes.
- Hyprland actif : 0.55.2, commit 39d7e209c79d451efab1b21151d5938289da838d.
- Fenêtres de galerie observées : `xwayland=false`, tailles 672×540 et 1100×900.
- Polices chargées explicitement depuis les fichiers du paquet Google Fonts Nix ;
  Instrument Sans pour l'interface et IBM Plex Mono pour les valeurs inspectées.
- Le moteur Iced est construit avec wgpu et tiny-skia. L'information native retournée par Iced confirme
  `Vulkan · NVIDIA GeForce RTX 4060`, également affichée dans la galerie.
  nvidia-smi confirme le pilote actif 595.71.05. Nix 2.34.7 ; devenv 2.4.0.
  Ces informations viennent du système actif, pas du seul contenu de Bonsly.
- Le portail Settings ne fournit pas reduced-motion ; voir us3.md.

La première capture à coordonnées périmées a été rejetée et supprimée. Les captures
conservées ont été inspectées et montrent la galerie elle-même.

## Tests hors écran — 2026-11-05

`iced_test` 0.14.0 et tiny-skia 0.14.1, explicitement vérifiés dans le support de test.
Les mêmes fichiers de polices Nix sont chargés. Viewport physique des candidats :
1000×900, facteur 1 ou 2. Aucun accès au portail réel dans ce programme de test.
Voir headless.md ; ces images ne prouvent pas un rendu Vulkan ou Wayland.

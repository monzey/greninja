# Extension Button 002 — 2026-11-06

Preuves détaillées : `docs/history/button-animations/validation/`.

- Effets uniquement sur Button, actifs par défaut ; clic/Enter/Space immédiats, feedback centré, halo local, interruptions et réduction.
- Parcours iced_test de galerie : activation, comparaison indépendante, profils, préférences injectées, replay et reset passent.
- Les dix références visuelles approuvées et SHA256SUMS sont inchangés ; leur comparaison réussit. Les captures supplémentaires restent sous target/.
- Les six tests Aurora passent ; le prototype n’a pas été remplacé par le composant ni transformé en référence artistique.
- Le pont Linux Button expose nom/rôle/états/actions ; collecte et transport vérifiés sur bus AT-SPI isolé. Aucun test ordinaire ne se connecte au bus personnel. La galerie entière et un lecteur d’écran réel ne sont pas déclarés validés.
- Recette manuelle Wayland/Hyprland/portail non exécutée. L’approbation artistique des nouveaux effets reste en attente.

Journal de la suite complète : target/button-motion-verified.log. Compléments de rendu et redimensionnement : target/button-motion-additional-checks.log.

## Suivi Button R2 — planification du 2026-11-06

La révision `docs/history/button-animations/implementation.md` prévoit une diffusion depuis le relâchement souris et une nouvelle matrice de validation ; les preuves et coches antérieures restent historiques R1. Les nouvelles captures devront aller dans `target/button-motion-r2-candidates/`, sans remplacer les références approuvées. Le travail R2 sera détaillé au prochain passage tasks et ses résultats consignés dans `docs/history/button-animations/validation/r2/README.md`. Aucun contrôle R2 exécuté à ce stade.

Suivi après implémentation R2 (2026-11-06) : tâches techniques T034–T055 réalisées ; comparateur de galerie et dix SHA256 approuvés vérifiés, références intactes. Matrices R2 tiny-skia/wgpu dans `target/button-motion-r2-candidates/`, preuves dans `docs/history/button-animations/validation/r2/`. Approbation artistique et recette native restent ouvertes (T056–T059) ; aucun résultat historique requalifié en approbation R2.

# Rendu — preuves hors écran

Date : 2026-11-06.

- tiny-skia imposé et vérifié par son nom ; seconde passe wgpu/Vulkan imposée, sans fallback silencieux.
- Adaptateur réellement utilisé par les captures GPU : NVIDIA GeForce RTX 4060, NVIDIA 595.71.05, Vulkan ; format Rgba8UnormSrgb, MSAA 4. Métadonnées complètes dans `target/button-motion-candidates/metadata-wgpu.txt`.
- Instrument Sans chargé depuis devenv ; viewport composant 640 × 360 logique, échelles 1 et 2. L’adaptateur GPU est construit avec les paramètres du moteur headless Iced verrouillé pour conserver ses métadonnées.
- Repos, deux survols, focus, pressed, activation échantillonnée, fin d’activation, reduced, disabled, deux instances et bouton étroit. Chaque frame est rendue deux fois et comparée exactement. APNG de revue en complément des PNG statiques.
- Corpus existant de galerie : 1000 × 900 physiques, paramètres du comparateur inchangés. Les dix références et SHA256SUMS n’ont pas été remplacés. Le comparateur approuvé passe.

Une première divergence à 200 % provenait d’un masque supplémentaire aux bornes du bouton ; le rendu a été corrigé et le comparateur a ensuite réussi. L’échec n’a pas été masqué par modification ou désactivation du test.

Inspection visuelle effectuée sur des captures GPU et galerie. Les captures restent candidates ; aucune approbation artistique inférée d’une réussite technique. Les temps de matrice incluent le rendu, les copies et l’encodage, pas une mesure de fluidité Wayland.

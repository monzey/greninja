# Rendu R2 — candidats hors écran

Dossier de sortie : `target/button-motion-r2-candidates/`. PNG aux échelles 100/200 %, trois survols, trois origines de clic × trois instants (12/36/72 ms), timeline clavier, repos/focus/pressed/disabled/reduced, deux instances, bouton étroit et libellé large. Chaque état est rendu deux fois avec comparaison exacte dans son moteur. Les fichiers `activation-preview-*-*.png` sont des APNG de revue, leur répétition n’existe pas dans le composant.

Paramètres : Instrument Sans fourni par devenv, viewport composant 640 × 360 logique. Les boutons sont placés explicitement ; une partie du libellé large peut être découpée par le viewport. Comparateur de galerie distinct : références existantes à 1000 × 900 physiques, non remplacées.

GPU de la passe corrigée : NVIDIA GeForce RTX 4060, driver 595.71.05, Vulkan, Rgba8UnormSrgb, MSAA 4 ; données effectivement enregistrées dans `metadata-wgpu.txt`. Temps complet GPU, encodage compris, dans `timing-wgpu.txt` ; ce temps n’est pas une mesure de fluidité native. Même distinction pour tiny-skia (`metadata-tiny-skia.txt`, `timing-tiny-skia.txt`).

Borne structurelle : 57 nœuds horizontaux, huit portions par bande et au plus 48 bandes, donc 384 quads lumineux. Le fond et le contour de focus s’ajoutent séparément. La photographie reste à 2 736 f32 au maximum, plus un tampon temporaire de remplacement borné.

Revue technique : les premières images à gradient vertical ont été écartées et remplacées par la passe corrigée (angle π/2). Les images GPU corrigées du clic haut-gauche et du bouton large ont été examinées : disparition des bandes verticales, texte/focus conservés. Les tests de jonctions et de croissance des pixels restent les preuves fonctionnelles. Cette inspection ne vaut pas approbation artistique.

Les anciennes références et candidats R1 sont conservés. Voir [checks.md](checks.md) pour le verdict des commandes finales et [design-decisions.md](design-decisions.md) pour les décisions ouvertes. Le coût logiciel de la matrice est sensiblement supérieur au coût GPU ; aucune fluidité native logicielle n’est attestée.

Approbation artistique utilisateur obtenue après présentation du rendu corrigé, le 2026-11-06 (« oui c’est tout bon »). Cette décision ne vaut pas recette native exécutée.

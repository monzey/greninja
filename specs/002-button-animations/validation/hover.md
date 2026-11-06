# Survol — preuves hors écran

Date : 2026-11-06.

Le vrai Button produit des pixels différents entre deux positions locales du pointeur. Dix sorties/rentrées conservent l’image à l’instant de l’inversion. Au repos survolé, une seconde supplémentaire ne change aucun pixel et la demande d’image vaut Wait.

Les tests vérifient le viewport partiel et un redimensionnement pendant le feedback sans action supplémentaire ni dessin hors viewport. Le centre et le repère restent ceux du layout complet. Le test de découpage tiny-skia tolère une unité RGBA8 entre deux viewport différents pour l’arrondi de gradient ; les captures répétées à viewport constant sont comparées exactement.

Le rendu emploie au plus 48 bandes et huit points de gradient par bande ; chaque bande découpe un quad arrondi complet. La première version à quads minces montrait des lignes, corrigées avant la production finale. Aucun mesh ni shader spécifique ajouté au Button.

Mesure observée : durée totale des matrices, encodage PNG inclus, dans `target/button-motion-candidates/timing-{tiny-skia,wgpu}.txt`. Cela documente le coût de la validation, sans garantir de fréquence native ou de charge GPU réelle. Les surfaces sont revues dans les captures candidates ; le plafond de lumière respecte au moins 4,5:1 pour le libellé sur les deux surfaces existantes, en composition sRGB et linéaire.

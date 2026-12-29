# Candidats de mouvement et lumière — 2026-11-06

T003 : paramètres candidats définis, aucune approbation artistique.

Sources consultées : `.agents/skills/brand-director/references/art-direction.md`, `token-contract.md`, `tokens/brand.tokens.json`. Principes : réponse immédiate, lumière pour profondeur, mouvement au repos absent, état lisible sans animation.

- Profil par défaut : motion.duration.feedback et motion.easing.standard. Les valeurs résolues de Design permettent les trois durées/deux courbes de la galerie.
- Enveloppe : montée puis extinction dans une seule durée, phases de moitié égale ; renouvellement depuis l’intensité courante. Ce partage est un candidat de mouvement, sans nouveau token approuvé.
- Halo : couleur color.accent.default modulée par l’alpha de color.accent.quiet, plafonné si nécessaire pour préserver 4,5:1 de contraste du libellé ; champ doux intérieur lié au pointeur, étendue calculée à partir de la hauteur courante du bouton.
- Feedback : même famille d’accent, champ centré et fixe dont l’intensité évolue ; aucune dépendance au point de clic et aucun déplacement de géométrie.
- Composition : fond surface, effet intérieur, texte puis contour du focus. Au repos aucun contour décoratif ajouté. Les états pressed/focus restent distincts et statiques sous réduction.
- Tessellation technique : au plus 48 bandes, 8 points de dégradé par bande, quads natifs partagés tiny-skia/wgpu. Chaque bande découpe le même quad arrondi complet ; le viewport ne redéfinit ni centre ni rayon.

Les coefficients du champ, les proportions de phases et l’aspect des bandes sont candidats, pas faits de marque. Une revue de captures doit déterminer leur qualité et si un rôle sémantique manque. Aucun token ajouté ; T030 reste ouverte. Aucune capture candidate ne devient référence implicitement.

## Candidats soumis à revue

`target/button-motion-candidates/hover-left-200-wgpu.png` et `activation-preview-200-wgpu.png` ont été présentés à l’utilisateur. Une demande d’approbation est en attente ; silence ne vaut pas approbation. Les autres états et échelles sont dans le même dossier. T030 reste ouverte.

# Survol R2 — preuves hors écran

Le foyer est indépendant de la diffusion et suit la position normalisée du pointeur dans le layout complet. La dernière position de sortie ne sert qu’à l’extinction du survol.

Le test de pixels sur bouton 320 × 48 vérifie trois positions (0,1/0,2 ; 0,5/0,5 ; 0,9/0,8), un maximum d’au moins deux unités RGB par rapport au rendu sans effet, une décroissance vers le bord éloigné et au moins un maximum dans un pas de grille par axe du pointeur. Les plateaux de quantification sont acceptés uniquement si un maximum reste local ; un champ uniforme échoue à la décroissance. Un contrôle sur les jonctions intérieures borne l’écart entre pixels horizontaux adjacents à trois unités RGB.

Les tests du vrai Button conservent dix inversions, continuité au même instant, survol fixe une seconde et Wait, focus, réduction, viewport et resize. Les captures ajoutent trois survols et un libellé large. Les grilles restent au plus 57 × 48 et les quads lumineux au plus 8 × 48 = 384 (borne structurelle du code, pas un débit mesuré).

La première revue GPU a révélé un gradient vertical incorrect : angle corrigé à π/2, puis test de jonctions et captures régénérées. Seuls les nouveaux fichiers de la passe finale sont à examiner. Résultats : [checks.md](checks.md). Aucun avis artistique approuvé.

Approbation artistique utilisateur obtenue après présentation du rendu corrigé, le 2026-11-06 (« oui c’est tout bon »). Cette décision ne vaut pas recette native exécutée.

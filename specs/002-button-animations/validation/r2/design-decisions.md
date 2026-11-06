# Décisions candidates R2

Statut : apparence R2 approuvée explicitement par l’utilisateur le 2026-11-06 (« oui c’est tout bon »), après présentation de l’aperçu animé et du clic haut-gauche corrigés. Les candidats R1 restent refusés.

- Rôle : foyer de survol local et diffusion d’activation. Couleur `color.accent.default`, plafond `color.accent.quiet` corrigé pour conserver 4,5:1 dans les deux compositions ; aucun nouveau token.
- Profil effectif : Design résolu, défaut `motion.duration.feedback` / `motion.easing.standard`. Les autres durées/courbes de galerie restent consommées.
- Candidat de diffusion : rayon initial 12 % de la hauteur, progression jusqu’au coin le plus éloigné sur 70 % de la durée, montée du gain sur 15 %, extinction sur les derniers 30 %. Proportions approuvées pour cette implémentation R2 ; elles ne créent pas de nouveau token normatif.
- Continuité : photographie du seul champ diffusé, raccord selon la courbe effective et extinction au terme du dernier profil ; survol indépendant.
- Direction consultée : « L’état change progressivement, sans disparition puis réapparition brutale » ; « Le statique reste immobile » ; « La préférence système de réduction du mouvement prime ».
- Revue technique initiale : les premières captures montraient des bandes verticales dues à l’angle 0 (gradient vertical dans Iced). Orientation horizontale corrigée ; ajout d’un contrôle de jonctions. Ces premières images ne sont pas des candidats finaux.

La décision utilisateur valide le foyer, le dégradé et la propagation/extinction du rendu R2 présenté. Aucun remplacement des références approuvées n’est nécessaire : le comparateur passe déjà et les dix sommes SHA256 sont intactes. La recette native Wayland reste distincte et non exécutée.

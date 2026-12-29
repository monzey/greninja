# Modèle d’état — Button R2

État privé par identité du Button ; aucune modification de sa signature publique.

| Entité | Champs et invariants |
| --- | --- |
| Origine | Position normalisée finie dans [0,1]², calculée depuis le layout complet ; centre pour activation sans coordonnées. |
| Survol | Transition existante, cible et pointeur normalisé courant ; indépendant de la diffusion. |
| Diffusion | Origine figée, début monotone, durée/courbe effectives, rayon croissant en distance locale et gain d’extinction ; contribution nulle à la fin. |
| Photographie | Au plus 57 × 48 intensités du champ de diffusion visible, dimensions d’échantillonnage et poids de raccord ; une seule photographie persistante. |
| Effects | Survol, diffusion optionnelle, photographie optionnelle et temps échantillonné ; aucun journal de clics. |

## Transitions

- Activation valide : publier immédiatement le message ; figer la position du relâchement ou le centre ; si une diffusion existe, photographier sa contribution courante au même instant, puis démarrer le raccord. Le replay démarre seulement l’effet.
- Avancement : poids de l’ancienne photographie décroissant vers zéro, nouvelle diffusion croissante spatialement puis éteinte. Le champ composé est identique avant/après interruption à temps et dimensions constants.
- Mouvement après clic : actualiser le survol sans modifier l’origine de diffusion.
- Resize : conserver les coordonnées normalisées, rééchantillonner la photographie et calculer les distances avec les nouvelles dimensions complètes.
- Réduction, désactivation, remplacement d’identité ou génération : annuler la diffusion et sa photographie immédiatement ; stabiliser les états statiques conformément au contrôle existant.
- Fin : supprimer l’état temporel terminé et cesser les demandes d’image. Ne pas rejouer une activation lors du retour du mouvement.

Dimensions nulles/non finies : aucun rendu lumineux ; ne pas produire de coordonnées invalides. Découpage par viewport indépendant de l’origine et des arrondis. La somme survol/diffusion/pressed est bornée avant le plafond de contraste. Les actions accessibles en attente restent consommées une seule fois par le mécanisme existant.

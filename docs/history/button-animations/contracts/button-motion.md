# Contrat de comportement — Button R2

La signature publique `button(id, label, enabled, message, design)` reste inchangée. Les détails de grille et de rendu sont privés ; ce contrat est indépendant d’Iced.

1. Le survol montre un foyer lumineux local suivant le pointeur, avec décroissance de lumière à distance.
2. Une activation souris valide démarre une diffusion depuis le point du relâchement. Son étendue croît vers les bords, puis elle s’éteint. Le pointeur déplacé ensuite ne déplace pas cette origine.
3. Entrée, Espace et activation accessible sans coordonnées produisent une diffusion centrée. Le replay est centré et n’émet pas d’action applicative.
4. Chaque activation valide publie exactement une action immédiatement ; l’animation ne retarde pas cette publication. Les annulations, répétitions et états désactivés conservent leurs règles existantes.
5. Dix activations successives à des positions différentes restent immédiates ; le champ visible ne saute pas lors des interruptions. Aucun historique non borné ni file d’animations. Retour au repos dans la durée du profil depuis la dernière activation.
6. Origines relatives au layout complet ; viewport et défilement ne les recentrent pas. Le resize conserve leur position relative. Aucun débordement hors forme arrondie ou viewport.
7. Durée, courbe et couleurs proviennent des rôles existants ; réduction prioritaire et immédiate, états statiques lisibles, focus visible et contraste conservés. Aucune animation ou demande d’image autonome au repos.
8. Deux instances ont des états indépendants ; un changement d’identité ne transmet ni focus, ni armement, ni lumière à la nouvelle identité.

Les preuves attendues sont décrites dans [quickstart.md](../quickstart.md). Les anciens candidats sont refusés ; un rendu techniquement correct n’est pas une approbation artistique.

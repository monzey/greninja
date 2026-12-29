# Décisions et candidats de la première galerie

Les sources normatives restent la direction artistique, le contrat et `tokens/brand.tokens.json`.
Aucune décision artistique n'est adoptée par cette galerie.

| Question | Candidats inspectables | Sources et impact | Statut |
| --- | --- | --- | --- |
| Association des surfaces, contours et états | `color.surface.default` / `color.surface.raised` ; sans contour / `color.contour.default` / `color.contour.strong` | Direction Couleur/Forme ; distinction de la cible, du focus et des états | Expérimental, non adopté |
| Densité et profondeur des exemples | `space.compact` / `space.standard` / `space.ouvert` ; `font.body` / `font.label` ; rayons existants de contrôle et de panneau | Direction Espace/Typographie/Forme ; lisibilité et rythme | Expérimental, non adopté |
| Durée et courbe par interaction | Trois rôles `motion.duration.*` et deux rôles `motion.easing.*` existants | Direction Mouvement ; continuité et réactivité | Expérimental, non adopté |

La composition native n'ajoute aucun token. Le Slider utilise `space.micro` pour la piste et
`radius.compact` pour la poignée, le Switch compose un indicateur avec les espacements existants.
Ces associations sont des candidats de démonstration, pas des règles de composants adoptées.
Les contrôles utilisent le focus existant en accent ; le contenu du panneau reste structurel.
Le Switch inactif emploie canvas pour la piste et le contour fort (alias de l’accent)
pour la poignée. Le rail inactif du Slider emploie également `color.contour.strong`.
La recette a rejeté le contour discret comme indicateur essentiel : son contraste tombe
sous 3:1 sur les surfaces, ou après composition du retour d’appui sur le Switch.
Le contour fort conserve plus de 3:1 dans ces cas. Ces associations restent des candidats
expérimentaux ; elles n’adoptent aucune nouvelle règle de composant ni aucun token.

La convention rem vers 16 unités logiques est une adaptation technique ; elle ne modifie
aucune valeur source. Les ombres flottantes ne sont pas utilisées par cette fenêtre ordinaire.

Un écart de contraste ou une association non couverte doit rester visible dans la revue.
Le caractère expérimental n'autorise pas à déclarer conforme un contraste sous le seuil retenu.

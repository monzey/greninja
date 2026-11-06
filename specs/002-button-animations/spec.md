# Feature Specification: Animations du Button réutilisable

**Feature Branch**: Aucune branche créée ; dossier indépendant de la branche courante.

**Created**: 2026-11-06

**Status**: Révision R2 implémentée et vérifiée hors écran ; apparence approuvée par l’utilisateur, recette native en attente, anciens candidats refusés.

**Input**: Ajouter au composant Button réutilisable de Milotic les animations expérimentées dans Aurora : éclairage au survol et feedback à l’activation, à la souris comme au clavier. Respecter les tokens de mouvement et la réduction des animations. Garder l’action immédiate, supporter les interruptions et rester immobile au repos. Aurora est une référence expérimentale dont l’apparence n’est pas approuvée.

**Révision R2 — 2026-11-06**: « modifie les animations du bouton ; je veux qu’il y ait une espèce de lumière qui suive la souris au survol du bouton. Au clic, cette lumière se diffuse à partir de la position de la souris. »

## État de la révision

Cette révision modifie la fonctionnalité existante `002-button-animations`. Elle remplace le feedback souris centré par une diffusion lumineuse depuis le point du clic. Le survol doit rendre perceptible un foyer lumineux local qui suit la souris ; l’activation fait croître son étendue, puis la lumière s’éteint.

Les candidats précédents sont refusés et ne doivent pas être approuvés au titre de R2. Le plan et les contrats sont réalignés sur R2 ; leur conception précédente est conservée dans `history/r1-design.md`. Les tâches R2 sont définies dans `tasks.md` ; la liste R1 est conservée dans `history/r1-tasks.md`. Les preuves existantes hors `validation/r2/` retracent R1 et ne valident pas les nouveaux critères. Le statut des nouvelles preuves est suivi dans `validation/r2/README.md`. Les anciennes coches et réussites ne prouvent pas le respect des nouveaux critères. T030 reste ouverte ; aucune référence approuvée ne doit être remplacée implicitement.

## Clarifications

### Session 2026-11-06

- Q: Les effets Aurora doivent-ils être activés par défaut sur tous les boutons ou seulement lorsqu’on les demande explicitement ? → A: Activés par défaut sur tous les boutons compatibles.

- Q: Lors d’une activation au clavier, où le feedback lumineux doit-il apparaître sur le bouton ? → A initiale : effet centré pour les activations souris et clavier. **Historique uniquement : la partie souris est remplacée par R2 ci-dessous ; le centre reste retenu pour le clavier.**

### Révision R2 — 2026-11-06

- Demande : une lumière suit la souris au survol ; au clic, cette lumière se diffuse depuis la position de la souris. Cette instruction remplace la décision antérieure de centrer le feedback souris.
- Comportement conservé par hypothèse : les activations clavier et accessibles sans position de pointeur produisent la même diffusion depuis le centre du bouton.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Confirmer chaque activation (Priority: P1)

Une personne clique sur une zone du bouton et voit la lumière se diffuser depuis ce point sur sa surface. Au clavier, la diffusion part du centre. Dans les deux cas, l’action prend effet immédiatement.

**Why this priority**: Le feedback confirme l’action sans ralentir ni modifier le comportement du bouton.

**Independent Test**: Cliquer en haut à gauche, au centre et en bas à droite d’un bouton isolé, puis activer par Entrée et Espace ; vérifier le nombre d’actions, l’origine et l’expansion de chaque diffusion, puis son extinction.

**Acceptance Scenarios**:

1. **Given** un bouton actif, **When** un clic valide est relâché dans sa zone, **Then** une seule action est émise immédiatement et une diffusion lumineuse commence au point du relâchement ; son étendue augmente vers les bords du bouton puis elle s’éteint, sans retarder l’action.
2. **Given** un bouton focalisé, **When** Entrée ou Espace est relâchée après une pression valide, **Then** une seule action est émise et la même diffusion lumineuse se développe depuis le centre du bouton, indépendamment de la position du pointeur.
3. **Given** une diffusion en cours, **When** dix activations valides successives surviennent à des endroits différents avant stabilisation, **Then** dix actions sont émises ; chaque activation renouvelle le feedback depuis sa nouvelle origine avec un raccord continu de la lumière déjà visible, sans accumulation durable ni file d’attente d’effets.
4. **Given** un bouton désactivé ou une pression annulée, **When** une activation est tentée, **Then** aucune action ni diffusion de confirmation n’est produite ; l’indication de pression cesse.
5. **Given** une diffusion déclenchée par clic, **When** la souris se déplace ou sort du bouton, **Then** son origine reste attachée au point du clic ; le survol suit séparément la position courante ou disparaît à la sortie, sans déplacer la diffusion déjà déclenchée.
6. **Given** une activation accessible sans coordonnées de pointeur, **When** son action est demandée, **Then** elle conserve son résultat fonctionnel et déclenche, si le mouvement est autorisé, une diffusion centrée sans réutiliser une ancienne position de souris.

### User Story 2 - Identifier la zone survolée (Priority: P2)

Une personne déplace le pointeur sur un bouton et perçoit un foyer lumineux proche de la souris, avec une lumière qui décroît autour de ce foyer. Son déplacement indique la zone manipulée tout en gardant le libellé et le focus lisibles.

**Why this priority**: La lumière renforce l’identification de l’interaction sans modifier la géométrie ou la cible du bouton.

**Independent Test**: Entrer, déplacer puis sortir le pointeur sur un bouton isolé ; vérifier la continuité et la stabilisation des états.

**Acceptance Scenarios**:

1. **Given** un bouton actif non survolé, **When** le pointeur entre puis se déplace dans sa zone, **Then** un foyer lumineux perceptible apparaît près du pointeur ; la luminosité décroît avec l’éloignement du foyer et la zone la plus lumineuse suit le déplacement de la souris, sans déplacer le bouton ni le contenu voisin.
2. **Given** une transition de survol en cours, **When** le pointeur sort puis rentre, **Then** chaque transition repart de la valeur visible et rejoint le nouvel état sans saut de luminosité.
3. **Given** un pointeur immobile au-dessus du bouton, **When** la transition est terminée, **Then** l’éclairage reste fixe sans animation autonome.
4. **Given** un bouton focalisé et survolé, **When** il est activé puis perd le survol, **Then** le focus reste visible et les états survol, pression et activation demeurent distinguables.

### User Story 3 - Utiliser le bouton sans mouvement (Priority: P1)

Une personne demandant une réduction du mouvement conserve une réponse immédiate et des états compréhensibles, sans animation temporelle.

**Why this priority**: La compréhension et l’activation du bouton ne doivent pas dépendre d’un effet animé.

**Independent Test**: Activer la réduction avant et pendant un effet, puis parcourir et activer le bouton à la souris et au clavier.

**Acceptance Scenarios**:

1. **Given** la réduction effective du mouvement, **When** le bouton est survolé, pressé ou activé, **Then** les états sont indiqués immédiatement et statiquement, sans effet transitoire animé ; chaque activation valide conserve son résultat observable.
2. **Given** un effet en cours, **When** la réduction devient effective, **Then** l’effet cesse et le bouton rejoint immédiatement l’état statique correspondant, sans perdre d’action ni déplacer le focus.
3. **Given** la réduction système active, **When** une préférence locale autorise le mouvement, **Then** la réduction système reste prioritaire.
4. **Given** des effets terminés ou supprimés par réduction, **When** aucun événement nouveau ne survient, **Then** le bouton ne demande plus d’images pour ses animations.

### Edge Cases

- Sortie du pointeur pendant la pression, relâchement hors cible, perte de focus et répétition automatique du clavier : conserver les règles d’annulation et d’activation existantes.
- Désactivation pendant un effet : arrêter le feedback et afficher immédiatement l’état désactivé sans action supplémentaire.
- Activations alternant souris, clavier et accès sans pointeur : chaque clic utilise son propre point ; les autres modes repartent du centre sans réutiliser une ancienne position de souris.
- Mouvement entre pression et relâchement : le point du relâchement valide est l’origine de diffusion ; un relâchement hors cible reste annulé.
- Clic près des bords et des coins : l’origine ne se recentre pas ; la lumière est contenue dans la forme arrondie et ne déborde pas sur les voisins.
- Déplacement ou sortie de la souris après un clic : le foyer du survol évolue, l’origine de la diffusion déclenchée reste fixe dans le bouton.
- Clics rapprochés à des positions différentes : raccorder visuellement le renouvellement sans effacer brutalement la lumière visible, sans retarder les actions ni conserver un historique infini d’effets.
- Plusieurs boutons simultanés : seuls les boutons concernés changent d’état ; aucun effet partagé involontairement.
- Bouton redimensionné ou interface mise à l’échelle : l’origine reste attachée au même emplacement relatif du bouton ; l’effet s’adapte à la nouvelle forme sans déplacer le contenu. Un découpage partiel par le viewport ne déplace pas cette origine.
- Suppression du bouton pendant un effet : aucune action différée ni animation restante attachée au bouton supprimé.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: Le Button réutilisable DOIT activer par défaut l’éclairage local de survol et le feedback bref d’activation sur tous les boutons compatibles, sans activation explicite par l’application, sans dépendre du décor, du panneau ou de la scène Aurora (US1, US2).
- **FR-002**: Sur un bouton actif survolé, l’éclairage DOIT présenter un foyer local perceptible au voisinage du pointeur, avec une luminosité décroissante autour de lui ; ce foyer DOIT suivre les déplacements de la souris. Après sortie, le survol DOIT rejoindre l’état non survolé selon le profil retenu (US2).
- **FR-003**: Toute activation valide par clic, Entrée ou Espace DOIT déclencher exactement une action et, si le mouvement est autorisé, une diffusion lumineuse. À la souris, son origine DOIT être le point du relâchement valide ; au clavier ou lors d’une activation accessible sans coordonnées, elle DOIT être le centre du bouton (US1).
- **FR-004**: L’animation NE DOIT introduire aucun délai volontaire dans l’action, bloquer une interaction suivante ou modifier les règles existantes de validation, annulation et répétition clavier (US1).
- **FR-005**: Toute interruption ou inversion DOIT conserver un raccord continu avec la lumière visible. Une nouvelle activation DOIT renouveler la séquence de feedback depuis son origine propre ; la lumière précédente ne disparaît pas brutalement, les actions restent immédiates et aucun historique durable ni file d’attente d’effets ne s’accumule. Après la dernière activation, le feedback rejoint le repos dans la durée du profil retenu (US1, US2).
- **FR-006**: Les effets DOIVENT utiliser les tokens sémantiques existants pour les propriétés couvertes. Tout rôle manquant DOIT être documenté et résolu selon les sources de marque avant approbation visuelle ; aucune valeur expérimentale Aurora ne devient normative implicitement (US1, US2).
- **FR-007**: La réduction du mouvement DOIT supprimer ces animations temporelles, arrêter celles en cours et conserver immédiatement les états statiques et les actions. La préférence système de réduction prime sur l’autorisation locale (US3).
- **FR-008**: Une fois les transitions terminées, annulées ou supprimées, le bouton NE DOIT demander aucune nouvelle image pour ses animations. Un survol immobile reste fixe (US2, US3).
- **FR-009**: Les effets DOIVENT préserver libellé, contraste, focus visible, navigation clavier, cible d’interaction et disposition à toutes les échelles prises en charge. Aucun état essentiel ne repose seulement sur la couleur ou le mouvement (US1–US3).
- **FR-010**: Les effets DOIVENT rester indépendants entre boutons. Désactivation et suppression arrêtent les effets concernés ; une pression annulée ne déclenche pas de feedback de réussite (US1–US3).
- **FR-011**: L’intégration DOIT fournir des exemples vérifiables de survol, activation souris/clavier, interruptions, désactivation et réduction, accompagnés de preuves fonctionnelles distinctes de la validation artistique. Une capture candidate ou un rendu réussi ne vaut pas approbation (US1–US3).
- **FR-012**: Les noms, rôles, états et actions accessibles du bouton DOIVENT être préservés. Les limites de l’adaptation aux technologies d’assistance DOIVENT être documentées ; le report propre à la première galerie ne constitue pas une dérogation pour le contrat réutilisable (US1, US3).
- **FR-013**: Une diffusion déclenchée DOIT s’étendre progressivement depuis son origine vers les bords, puis s’éteindre. Son étendue lumineuse croît de manière perceptible pendant sa phase de propagation ; son origine reste fixe dans le repère du bouton malgré les mouvements ultérieurs du pointeur. L’effet reste contenu dans sa forme arrondie et dans la portion visible, sans modifier sa géométrie ou celle des voisins (US1).

### Sources, périmètre et décisions visuelles

Sources normatives : [direction artistique](../../.agents/skills/brand-director/references/art-direction.md), [contrat de tokens](../../.agents/skills/brand-director/references/token-contract.md), [tokens](../../tokens/brand.tokens.json) et [constitution](../../.specify/memory/constitution.md).

Chemins pertinents à examiner sans dupliquer leurs valeurs : `motion.duration.feedback`, `motion.duration.transition`, `motion.easing.standard`, `motion.easing.direct`, `color.accent.default`, `color.accent.quiet`, `color.surface.default`, `color.surface.raised`, `color.text.primary`, `color.text.on-accent`, `color.contour.strong`, `radius.compact` et `border.width.hairline`. Leur présence ne signifie pas que toutes les associations sont approuvées.

| Question | Sources concernées | Impact | Statut |
| --- | --- | --- | --- |
| Quelle étendue et quelle intensité rendent le foyer de survol clairement perceptible selon les dimensions du bouton ? | Direction : profondeur, accent, retenue ; tokens couleur et forme | Localisation de la souris, lisibilité et contraste | Rôle résolu : foyer local suivant la souris. Réglages ouverts : comparer de nouveaux candidats R2. |
| Quel dégradé, quelle portée et quelle extinction pour la diffusion lumineuse ? | Direction : réponse, continuité, accès ; tokens couleur/mouvement | Propagation perceptible depuis l’origine, confinement et contraste | Origines résolues : point du clic à la souris, centre sans pointeur. Propagation résolue : étendue croissante vers les bords puis extinction. Réglages visuels à valider sur des candidats R2. |
| Quels profils existants associer à chaque effet ? | Direction : mouvement ; `motion.duration.*`, `motion.easing.*` | Réactivité, continuité et confort | Ouvert : choisir et justifier au plan, vérifier en revue visuelle. |

Ces décisions n’empêchent pas de planifier les comparaisons, mais doivent être résolues avant de déclarer l’apparence finale approuvée. Le périmètre exclut le fond animé, les particules et les animations de panneau Aurora, ainsi que toute refonte des autres composants ou création implicite de tokens.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: Pour chacun des trois modes clic, Entrée et Espace, dix activations valides produisent exactement dix actions, y compris pendant un feedback précédent ; les tentatives désactivées ou annulées en produisent zéro.
- **SC-002**: L’action est émise et, hors réduction du mouvement, le feedback est démarré pendant le traitement de l’activation valide, sans délai volontaire. Le feedback devient visible à la première image où le temps a progressé dans son enveloppe active, sans attendre la fin de l’effet.
- **SC-003**: Dix inversions rapides de survol et dix activations à des positions différentes gardent un raccord continu de la lumière visible, produisent les dix actions attendues et rejoignent le repos dans le profil retenu après la dernière activation, sans effet en attente.
- **SC-004**: Après la durée du profil retenu pour la dernière transition, un bouton immobile reste visuellement identique pendant une seconde et ne demande aucune image supplémentaire pour ses effets.
- **SC-005**: Avec réduction active avant ou pendant un effet, 100 % des scénarios d’activation restent fonctionnels, les animations temporelles cessent dès la prise en compte de la préférence et le focus reste inchangé.
- **SC-006**: La revue des états repos, survol, focus, pression, activation et désactivation, avec et sans réduction, confirme la lisibilité et la stabilité de la disposition aux échelles prises en charge ; chaque décision visuelle est tracée comme ouverte ou approuvée, et aucune ouverte n’est présentée comme approuvée.
- **SC-007**: Deux boutons utilisés successivement ne partagent aucun effet : activer ou survoler l’un ne modifie jamais l’état de l’autre.
- **SC-008**: Pour trois clics distincts en haut à gauche, au centre et en bas à droite, le départ de chaque diffusion correspond au point respectif du clic. Déplacer ensuite le pointeur ne déplace pas cette origine. Entrée, Espace et une activation accessible sans coordonnées démarrent chacun au centre.
- **SC-009**: Pour chaque origine testée, trois instants successifs de la phase de propagation montrent une étendue lumineuse croissante vers les zones plus éloignées de cette origine ; après le profil retenu, la diffusion est éteinte. Aucun éclairage ne déborde de la forme du bouton ni de sa portion visible. À trois positions de survol, le foyer lumineux se déplace dans le même sens que la souris et reste localisable.

## Assumptions

- Les règles d’activation et de focus du Button existant sont conservées ; ce travail ajoute un retour visuel à ces interactions.
- À la souris, « au clic » conserve la validation au relâchement existante : le point du relâchement valide est retenu comme origine. Une simple pression ne déclenche pas de diffusion de confirmation.
- Pour le clavier et les activations accessibles sans coordonnées, la diffusion reste centrée. Cette hypothèse conserve le comportement déjà retenu pour ces modes.
- La diffusion est une expansion lumineuse depuis l’origine avec extinction progressive. La largeur du dégradé et le détail de sa forme restent des choix artistiques à revoir ; aucune valeur de rayon, durée ou intensité arbitraire n’est imposée par cette révision.
- Le survol continue à suivre la position courante de la souris pendant une diffusion ; cette dernière garde son origine propre. Au redimensionnement, l’origine garde son emplacement relatif dans le bouton.
- « À la souris comme au clavier » concerne l’activation et son feedback ; le survol reste une interaction du pointeur et le clavier conserve une indication de focus distincte.
- La réduction supprime les animations temporelles de cette fonctionnalité ; des états statiques et le résultat de l’action suffisent à confirmer l’interaction.
- Les effets sont activés par défaut pour les variantes existantes applicables ; les ajustements visuels par variante seront justifiés sans refonte de leur rôle.
- Aurora fournit une preuve expérimentale de faisabilité, pas une définition artistique approuvée ni un choix imposé de technique de rendu.
- Les contrats et préférences existants de la galerie sont des dépendances à réutiliser, sans modifier les artefacts de `001-component-gallery` dans cette phase de spécification.

# Feature Specification: Première Component Gallery de Milotic

**Feature Branch**: Aucune branche créée ; branche actuelle `master`.

**Created**: 2026-11-04

**Status**: Draft — alignée sur la constitution 2.0.0, validée pour reprise de planification.

**Input**: Créer une application native pour visualiser, tester et comparer Button, Text Input, Switch, Slider et Panel, leurs variantes, états, mouvement et accessibilité sous Linux, selon les références Milotic, avec des expérimentations artistiques réversibles et sans dépendance à Hyprland ni à Wayland Layer Shell.

**Amendement de périmètre**: Pour cette première galerie, les lecteurs d'écran et l'exposition aux technologies d'assistance sont reportés conformément à la constitution 2.0.0. La navigation clavier complète, le focus visible, les contrastes, la mise à l'échelle et la réduction du mouvement restent obligatoires.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Inspecter et manipuler les cinq composants (Priority: P1)

En tant que concepteur ou développeur de Milotic, je parcours les cinq composants et manipule des exemples réels pour vérifier leur apparence et leur comportement.

**Why this priority**: Une galerie apporte d'abord la preuve que ses composants fonctionnent dans leurs principaux états.

**Independent Test**: Ouvrir la galerie, visiter les cinq composants et réaliser les interactions ci-dessous sans service externe.

**Acceptance Scenarios**:

1. **Given** la galerie ouverte, **When** je sélectionne successivement Button, Text Input, Switch, Slider et Panel, **Then** chacun présente son rôle, ses exemples manipulables, ses variantes disponibles et ses états applicables identifiés.
2. **Given** un Button actif, **When** je l'active à la souris ou au clavier, **Then** un résultat observable confirme chaque activation ; désactivé, il ne déclenche aucune action.
3. **Given** un Text Input, **When** je saisis, sélectionne, remplace puis efface du texte, **Then** le contenu suit mes actions ; un exemple d'erreur associe une explication au champ et un exemple désactivé refuse l'édition.
4. **Given** un Switch et un Slider, **When** je bascule le premier puis ajuste le second à la souris et au clavier, **Then** leur valeur est visible et correspond à leur état ; le Slider respecte ses bornes et son pas ; désactivés, ils gardent leur valeur.
5. **Given** un Panel contenant du texte et des contrôles, **When** je l'inspecte et utilise son contenu, **Then** sa surface, ses espacements et sa hiérarchie sont observables et ses enfants restent fonctionnels sans rendre le conteneur artificiellement interactif.
6. **Given** un contrôle actif, **When** je le survole, le presse, lui donne le focus puis le désactive, **Then** les états applicables sont identifiables ; quitter ou annuler l'interaction ne laisse aucun état transitoire bloqué.

### User Story 2 - Comparer et expérimenter les décisions visuelles (Priority: P2)

En tant que responsable du design system, je compare des exemples équivalents et des options explicitement expérimentales, sans transformer un essai en règle de marque.

**Why this priority**: La comparaison doit éclairer les décisions sans créer une référence visuelle concurrente.

**Independent Test**: Comparer deux exemples du même composant, modifier une option expérimentale, puis restaurer la référence et vérifier que les sources restent inchangées.

**Acceptance Scenarios**:

1. **Given** deux exemples de contenu identique, **When** je compare leurs surfaces, contours, espacements ou typographies, **Then** ils sont visibles simultanément et leurs différences ainsi que les rôles de tokens concernés sont identifiables.
2. **Given** une décision artistique ouverte, **When** j'essaie une option, **Then** elle est marquée expérimentale, sa question et son impact sont consultables, et la référence reste accessible.
3. **Given** un exemple sélectionné, **When** je change au clavier un candidat de surface, contour, espacement ou typographie, **Then** cet exemple se met à jour, les chemins de tokens et le statut « Expérimental » sont visibles, et la valeur fonctionnelle de l'autre exemple reste inchangée.
4. **Given** plusieurs essais, **When** je réinitialise les exemples ou relance la galerie, **Then** je retrouve la référence ; ni les tokens ni la direction artistique n'ont été modifiés par ces essais.

### User Story 3 - Observer le mouvement et la réduction du mouvement (Priority: P2)

En tant que concepteur, je répète les interactions pour évaluer les durées et courbes existantes dans leur contexte réel.

**Why this priority**: Le mouvement fait partie du retour fonctionnel de Milotic et doit rester compatible avec un usage sans animation.

**Independent Test**: Répéter une transition avec les profils existants, puis avec le mouvement réduit, et vérifier l'état final et la disponibilité des interactions.

**Acceptance Scenarios**:

1. **Given** une interaction animée, **When** je la déclenche puis l'inverse avant sa fin, **Then** la réponse reste immédiate, la transition ne bloque pas la commande suivante et l'état final correspond à la dernière action.
2. **Given** les profils de mouvement existants, **When** je sélectionne une durée et une courbe pour l'essai, **Then** leurs chemins de tokens sont identifiables et la transition peut être rejouée sans animation permanente au repos.
3. **Given** la réduction du mouvement demandée par le système ou activée dans la galerie, **When** je manipule les composants, **Then** les mouvements inconfortables sont supprimés ou réduits et chaque état reste compréhensible ; un réglage de galerie ne neutralise pas la préférence système.

### User Story 4 - Vérifier le clavier, l'accessibilité et le rendu Linux (Priority: P1)

En tant que personne validant Milotic, je parcours toutes les actions de la galerie au clavier et examine la lisibilité, les contrastes, la mise à l'échelle et la réduction du mouvement dans l'environnement Linux réel.

**Why this priority**: L'accessibilité et le rendu natif conditionnent l'acceptation des cinq composants.

**Independent Test**: Exécuter le parcours des cinq composants, la comparaison, les réglages et la réinitialisation sans souris ; vérifier le focus, les contrastes, le mouvement réduit et la lisibilité à deux échelles d'affichage.

**Acceptance Scenarios**:

1. **Given** la galerie ouverte, **When** je parcours ses contrôles avec Tab et Maj+Tab, **Then** l'ordre est cohérent, le focus visible et aucune zone ne piège la navigation ; les contrôles désactivés ne sont pas activables et sont exclus du parcours d'activation.
2. **Given** le focus sur un contrôle, **When** j'utilise Entrée ou Espace pour Button, Espace pour Switch, les flèches et Début/Fin pour Slider, ou les commandes usuelles d'édition pour Text Input, **Then** les actions et valeurs attendues sont obtenues sans souris.
3. **Given** les exemples et commandes de galerie, **When** je vérifie leurs libellés, valeurs, erreurs et états, y compris sans animation et sans distinction des couleurs, **Then** leur fonction et leur état restent compréhensibles ; les erreurs sont indiquées par du texte associé visuellement au contrôle concerné.
4. **Given** une session Linux réelle, **When** je redimensionne la fenêtre et passe de 100 % à 200 % d'échelle, **Then** les contenus essentiels et contrôles restent lisibles et atteignables, avec défilement si nécessaire.

### Edge Cases

- Un état non applicable, notamment pressed ou disabled sur un Panel purement structurel, est indiqué comme tel ; il n'est pas simulé comme une capacité réelle.
- Un focus combiné au survol ou à la pression reste identifiable ; la désactivation pendant une interaction annule toute activation en attente et arrête la manipulation.
- Le Slider reste dans ses bornes, y compris après des commandes répétées et un relâchement hors de sa zone ; ses bornes, son pas et sa valeur courante sont consultables.
- Un texte vide, long ou accentué dans Text Input ne détruit pas la disposition et reste éditable ; un libellé ne dépend pas du seul texte indicatif.
- Une fenêtre étroite ou une mise à l'échelle élevée ne rend pas les commandes de comparaison ou de réinitialisation inaccessibles.
- Une police indisponible, un token non résolu ou une préférence système indétectable est signalé comme limite ; aucun rendu de repli n'est présenté comme une validation de référence.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: La galerie DOIT être une application native de bureau Linux, utilisable dans une fenêtre ordinaire, sans dépendance fonctionnelle à Hyprland ni à Wayland Layer Shell. L'observation sous Hyprland reste un contexte de validation, pas une condition d'utilisation.
- **FR-002**: Elle DOIT proposer les cinq composants et les comportements définis dans l'histoire 1, avec valeurs ou résultats observables et réinitialisation des exemples.
- **FR-003**: Chaque composant DOIT présenter une matrice nommée de ses variantes et états : normal, hover, pressed, focus et disabled lorsque applicables ; Text Input inclut vide, rempli et erreur, Switch les deux valeurs, Slider minimum, intermédiaire et maximum, Panel un contenu composé. Toute non-applicabilité DOIT être expliquée.
- **FR-004**: Les états interactifs DOIVENT pouvoir être atteints par interaction réelle. Les éventuels aperçus figés DOIVENT être explicitement distingués des exemples fonctionnels et ne constituent pas une preuve d'interaction.
- **FR-005**: La galerie DOIT permettre une comparaison simultanée d'au moins deux exemples équivalents, en identifiant les différences de surface, contour, espacement et typographie et leurs références sémantiques.
- **FR-006**: Les propriétés couvertes par les tokens existants DOIVENT utiliser leurs rôles sémantiques. Les références visuelles ci-dessous font autorité ; les valeurs ne DOIVENT pas être recopiées dans cette spécification comme nouvelles règles.
- **FR-007**: Toute variante non définie, correspondance de token manquante ou décision ouverte DOIT être recensée avec sa question, ses sources, son impact et son statut. La galerie DOIT proposer pour chaque exemple des commandes accessibles au clavier permettant de choisir des candidats de surface, contour, espacement et typographie parmi les tokens existants, sans éditeur libre de tokens. Les essais DOIVENT être marqués expérimentaux, réversibles et limités à la session, sans écriture dans les sources de marque ni adoption automatique.
- **FR-008**: Les essais de mouvement DOIVENT permettre de sélectionner et rejouer les durées et courbes existantes sur des changements d'état réels, en affichant les tokens choisis et en conservant des interactions interrompables.
- **FR-009**: La préférence système de réduction du mouvement DOIT primer ; la galerie DOIT aussi permettre de tester ce mode et indiquer si la préférence système n'a pas pu être déterminée. La réduction est effective si la préférence système demande la réduction, si elle est inconnue, ou si la réduction locale est activée.
- **FR-010**: Toutes les actions de galerie et de composants DOIVENT être accessibles au clavier selon l'histoire 4, avec focus visible, ordre cohérent et absence de piège. Un Panel structurel ne DOIT pas ajouter d'arrêt de focus inutile.
- **FR-011**: Chaque contrôle DOIT être identifiable par un libellé visible ; sa valeur, lorsqu'elle existe, et ses états essentiels DOIVENT être perceptibles. Les erreurs DOIVENT être expliquées par du texte associé visuellement au contrôle concerné. Les informations essentielles DOIVENT rester compréhensibles sans couleur ni animation. L'exposition de ces informations aux technologies d'assistance et la prise en charge des lecteurs d'écran sont hors du périmètre de cette version.
- **FR-012**: La validation DOIT contrôler les contrastes du texte et des indicateurs fonctionnels selon la section « Critères de contraste » sur chaque surface utilisée, la lisibilité à 100 % et 200 %, la réduction du mouvement avec priorité à la préférence système, et le parcours clavier complet avec focus visible. Les résultats DOIVENT distinguer vérification réussie, échec et contrôle non exécuté ; le report des lecteurs d'écran et des technologies d'assistance DOIT être indiqué séparément et ne DOIT pas être présenté comme une validation réussie.
- **FR-013**: La livraison DOIT comporter des preuves visuelles et fonctionnelles par composant, variante et état applicable, ainsi que le contexte Linux réellement testé, ses versions et ses limites ; aucun résultat prévu ne DOIT être déclaré testé.

### Critères de contraste

Le texte des contrôles actifs et les textes d'information DOIVENT atteindre un contraste minimal de 4,5:1 avec leur fond. Les indicateurs nécessaires pour identifier un contrôle actif, son état ou son focus DOIVENT atteindre 3:1 avec les couleurs adjacentes. Les contours purement décoratifs sont exclus de ce seuil ; aucun contour n'est imposé s'il n'est pas nécessaire à l'identification. Les composants désactivés DOIVENT rester identifiables, sans seuil numérique imposé à leur contenu désactivé. Mesurer les couleurs après composition des transparences sur les fonds réellement utilisés, sans arrondir un résultat inférieur au seuil pour le déclarer conforme. Ces seuils sont des critères de recette Milotic ; ils ne constituent pas une déclaration de conformité intégrale aux WCAG.

Ces critères s'appuient sur les recommandations W3C pour le [contraste du texte](https://www.w3.org/WAI/WCAG22/Understanding/contrast-minimum.html) et le [contraste non textuel](https://www.w3.org/WAI/WCAG22/Understanding/non-text-contrast.html), avec un seuil de texte Milotic uniforme de 4,5:1.

### Key Entities

- **Exemple de composant** : composant, contenu, variante, état, valeur ou résultat observable et références sémantiques utilisées.
- **Comparaison** : au moins deux exemples de contenu équivalent et les différences à examiner.
- **Décision ouverte / essai** : question artistique, sources concernées, options, impact, statut non validé et possibilité de retour à la référence.
- **Preuve de validation** : scénario, composant et état concernés, environnement, observation, résultat et limite éventuelle.

### Références et dépendances visuelles

- [Constitution Milotic](../../.specify/memory/constitution.md), notamment autorité des sources, contrats natifs et validation accessible.
- [Brand director](../../.agents/skills/brand-director/SKILL.md), [direction artistique](../../.agents/skills/brand-director/references/art-direction.md), [contrat de tokens](../../.agents/skills/brand-director/references/token-contract.md) et [tokens existants](../../tokens/brand.tokens.json).
- Surfaces et contenu : `color.canvas.default`, `color.surface.default`, `color.surface.raised`, `color.text.primary`, `color.text.muted`, `color.text.on-accent`.
- Interaction : `color.accent.default`, `color.accent.quiet`, `color.contour.default`, `color.contour.strong`, `color.etat.erreur` ; les autres rôles d'état seulement si un scénario le justifie.
- Composition : `space.micro`, `space.compact`, `space.standard`, `space.ouvert`, `space.etendu`, `radius.compact`, `radius.panel`, `border.width.hairline` ; `shadow.float` uniquement pour une élévation réellement flottante.
- Typographie : `font.family.sans`, `font.family.mono`, `font.heading`, `font.body`, `font.label`, `font.caption` ; `font.display` peut être inspecté comme échantillon, sans devenir une typographie de navigation.
- Mouvement : `motion.duration.feedback`, `motion.duration.transition`, `motion.duration.travel`, `motion.easing.standard`, `motion.easing.direct`.

### Décisions artistiques ouvertes

| Question | Sources concernées | Impact | Statut |
| --- | --- | --- | --- |
| Quelles variantes et associations de rôles retenir pour chaque composant, notamment hover, pressed et disabled ? | Direction : Couleur, Forme ; tokens de couleur et contour | Lisibilité et distinction des états des quatre contrôles ; composition de Panel | Ouvert : comparer des candidats clairement expérimentaux, sans créer implicitement de tokens de composant. |
| Quels espacements, contours et traitements de profondeur conviennent à chaque exemple ? | Direction : Espace, Forme ; `space.*`, `radius.*`, `border.width.hairline`, `shadow.float` | Densité, précision des cibles et imbrication | Ouvert : réutiliser les échelles existantes ; documenter tout rôle manquant. |
| Quelle association de durée et courbe convient à chaque changement d'état ? | Direction : Mouvement ; `motion.duration.*`, `motion.easing.*` | Réactivité, continuité et confort | Ouvert : tester les profils existants et la réduction du mouvement. |

Ces questions sont l'objet du laboratoire, pas des blocages de rédaction. Un candidat reste expérimental tant qu'une décision explicite n'a pas été adoptée selon les règles de marque. Un écart non résolu empêchant la validation visuelle d'un composant interdit de le déclarer terminé.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: Les cinq composants sont accessibles et manipulables dans une même session ; 100 % des comportements et états applicables de l'histoire 1 sont vérifiés avec un résultat observable.
- **SC-002**: Pour chacun des cinq composants, deux exemples peuvent être comparés simultanément et leurs références de surface, contour, espacement et typographie sont identifiables ; toute différence sans référence est signalée comme expérimentale ou manquante.
- **SC-003**: Un parcours complet permet de sélectionner les cinq composants, activer Button, éditer Text Input, basculer Switch, atteindre les bornes du Slider, comparer puis réinitialiser les exemples sans souris, sans piège et avec focus visible à chaque étape.
- **SC-004**: Chaque durée et chaque courbe de mouvement existante peut être essayée et rejouée ; dix inversions rapides d'une interaction ne bloquent aucune commande et aboutissent à la dernière valeur demandée. Le même parcours reste compréhensible avec mouvement réduit.
- **SC-005**: Après une série d'essais puis réinitialisation et relancement, 100 % des exemples reviennent à leur référence ; aucune source de marque n'a été modifiée.
- **SC-006**: Une revue des cinq composants sur Linux réel couvre leurs états applicables, les libellés et informations visibles, les contrastes selon les seuils définis dans « Critères de contraste », le parcours clavier complet avec focus visible, la réduction du mouvement et les échelles 100 % et 200 %. Aucun écart non résolu aux exigences maintenues n'est présenté comme conforme ; les preuves identifient les contrôles exécutés et leurs limites. Le report des lecteurs d'écran et des technologies d'assistance est explicite, sans déclaration d'accessibilité intégrale.

## Assumptions

- Les utilisateurs initiaux sont les personnes qui conçoivent, développent et valident Milotic ; aucun compte, réseau, partage ou stockage durable des essais n'est nécessaire en première version.
- Les variantes de composants ne sont pas encore normalisées par les sources existantes. La galerie présente des candidats identifiés, sans imposer un catalogue normatif ni inventer de nouvelles valeurs de marque.
- Panel est un conteneur de composition ; ouverture modale, fermeture, déplacement et intégration au bureau ne sont pas requis. Ses enfants portent les interactions pertinentes.
- La première version exclut l'intégration shell, les fonctions propres à Hyprland, Layer Shell, la génération de tokens, Generative UI, l'édition permanente de la marque et la validation d'autres plateformes.
- La validation de référence inclut Linux/Wayland sous Hyprland conformément à la constitution, sans couplage fonctionnel au compositeur. Les contraintes techniques et versions de l'adaptation native seront traitées dans le plan, séparément du contrat utilisateur.
- Les polices et tokens existants doivent être disponibles pour une validation fidèle. Les limites de leur chargement ou des exigences d'accessibilité maintenues devront être rendues explicites, jamais assimilées à une conformité.
- Le report des lecteurs d'écran et de l'exposition aux technologies d'assistance est limité à cette première galerie. Il ne reporte aucun comportement clavier : tout comportement manquant doit être réalisé et vérifié. La livraison ne sera pas présentée comme accessible aux lecteurs d'écran ni comme intégralement accessible.

# Tasks: Animations du Button réutilisable

**Input**: `specs/002-button-animations/` : spec.md, plan.md, research.md, data-model.md, contracts/button-motion.md et quickstart.md.
**Prerequisites**: Ces artefacts et `.specify/memory/constitution.md` gouvernent l’exécution.
**Tests**: Requis par FR-011, les scénarios et le plan. Écrire les vérifications de comportement avant leur implémentation et constater leur échec pertinent ; ne pas créer de tests miroir des détails privés.
**Organization**: Fondations, US1 (P1), US3 (P1), US2 (P2), validation transversale. Les numéros US restent ceux de la spécification.

## Format et chemins

Chaque tâche suit `- [ ] Tnnn [P?] [USn?] description avec chemin`. `[P]` autorise un travail indépendant dans les groupes indiqués après leurs prérequis ; il ne dispense pas des dépendances. Chemins relatifs à la racine du dépôt. Ne cocher que le travail effectivement réalisé et vérifié. Aucun test ne pilote le bureau personnel.

## Phase 1: Setup

**But**: Préparer les preuves sans réinitialiser le projet ni toucher aux changements existants.

- [X] T001 Enregistrer dans `specs/002-button-animations/validation/environment.md` les versions réellement utilisées de Rust/Cargo, les révisions devenv verrouillées, les versions Cargo.lock et les polices disponibles ; consulter `AGENTS.md`, conserver les modifications existantes et ne pas ouvrir de fenêtre.
- [X] T002 [P] Inventorier dans `specs/002-button-animations/validation/accessibility.md` l’exposition effective des noms, rôles, états et actions de Button depuis `crates/milotic-iced/src/components/button.rs` et `crates/milotic-iced/src/components/mod.rs` ; identifier le mécanisme disponible pour exposer ces informations aux technologies d’assistance et établir sa faisabilité ; si une adaptation ou dépendance manque, mettre à jour `specs/002-button-animations/plan.md` et décomposer T026 dans `specs/002-button-animations/tasks.md` avant l’implémentation, sans réduire FR-012 ni étendre le report de la première galerie.

## Phase 2: Foundational — prérequis communs

**But**: Temps déterministe, état propre au Button et rendu borné. Cette phase bloque les trois histoires.

- [X] T003 Définir dans `specs/002-button-animations/validation/design-decisions.md` les candidats de forme, intensité/étendue, proportions montée/extinction et profils feedback/standard en consultant les sources brand-director et `tokens/brand.tokens.json` ; distinguer candidats et décisions approuvées, tracer tout rôle manquant et sa résolution nécessaire avant intégration finale, sans introduire implicitement de token.
- [X] T004 Préparer dans `apps/component-gallery/tests/support/mod.rs` un worker de rendu réutilisable à moteur explicitement fixé, sans DISPLAY/WAYLAND_DISPLAY/DBUS_SESSION_BUS_ADDRESS, avec Instrument Sans, viewport composant 640 × 360 logique et échelles 1/2 ; conserver les usages tiny-skia existants et permettre une passe wgpu explicite sans fallback silencieux.
- [X] T005 Introduire la capacité privée Button dans `crates/milotic-iced/src/components/button_effects.rs`, la déclarer dans `crates/milotic-iced/src/components/mod.rs` et l’associer à `crates/milotic-iced/src/focus.rs` sans remplacer le tag de l’arbre ni perdre le focus aux reconstructions ; respecter « Une instance d’état appartient au nœud du Button dans l’arbre Iced, et survit aux reconstructions ordinaires de la vue. » et « Aucune donnée persistante ni service externe. » ; les autres contrôles restent sans effet Button.
- [X] T006 Échantillonner une seule fois le temps monotone dans `crates/milotic-iced/src/components/mod.rs` et faire consommer ce temps au dessin Button ; extraire les calculs internes à temps explicite dans `crates/milotic-iced/src/components/button_effects.rs`, sans API publique d’horloge ; ajouter les vérifications ciblées dans `crates/milotic-iced/tests/components.rs` et conserver les transitions des autres contrôles.
- [X] T007 Implémenter et vérifier dans `crates/milotic-iced/src/components/button_effects.rs` le calcul commun des bandes de quads/gradients dans le rectangle arrondi et le viewport : « Intensités et canaux couleur bornés ; valeurs et coordonnées finies. », « Si les dimensions sont nulles, aucun dessin ni division par zéro. », « Géométrie contenue dans les bornes arrondies et le viewport. » et « La subdivision de rendu est fixe et bornée, sans croissance liée aux actions passées. » ; tester les coins et bornes dégénérées, pas seulement le clipping rectangulaire.

**Checkpoint**: État isolé, instant reproductible, primitives de rendu finies et bornées. Les paramètres artistiques restent candidats jusqu’à T030.

## Phase 3: User Story 1 — Confirmer chaque activation (P1)

**Goal**: Une action immédiate et unique avec feedback centré interruptible, actif par défaut.
**Independent Test**: Vrai Button isolé ; dix clics, dix Entrée et dix Espace produisent chacun dix messages ; annulations/désactivation zéro ; deux instances indépendantes et extinction vérifiée.

### Tests

- [X] T008 [P] [US1] Ajouter dans `crates/milotic-iced/tests/button_motion.rs` les tests iced_test du vrai constructeur Button : signature inchangée, effets par défaut, activation valide au relâchement souris/Entrée/Espace, message et démarrage du feedback dans le traitement de l’activation sans délai volontaire, puis feedback visible à la première image où le temps a progressé dans son enveloppe active, répétition ignorée, pression annulée, perte de focus, deux instances et conservation après reconstruction ; comparer le feedback centré entre clics gauche/droite et clavier à état de survol/focus identique (FR-001/003/004/009/010, SC-001/002/007).
- [X] T009 [P] [US1] Ajouter dans un bloc `#[cfg(test)]` de `crates/milotic-iced/src/components/button_effects.rs` les tests unitaires à temps contrôlé de l’enveloppe privée, sans nouvelle API publique : début/montée/pic/extinction, dix renouvellements, renouvellement au pic et après extinction ; vérifier « L’enveloppe atteint zéro à la fin de la durée du profil depuis la dernière activation. » et « Au renouvellement, sa valeur au même instant reste identique ; ses phases futures sont remplacées. » (FR-005, SC-003).

### Implementation

- [X] T010 [US1] Implémenter dans `crates/milotic-iced/src/components/button_effects.rs` l’enveloppe unique montée/extinction suivant T003, sans file ni saut à zéro/un ; couvrir « Un renouvellement exactement au pic conserve ce pic avant extinction. », une seule enveloppe par instance et tous les profils existants ; faire passer T009.
- [X] T011 [US1] Activer la capacité privée par défaut depuis `crates/milotic-iced/src/components/button.rs` et déclencher le feedback dans les seules branches de publication réelle de `crates/milotic-iced/src/components/mod.rs` ; garder la signature publique et les messages existants, annuler les effets à désactivation/reset, conserver le feedback d’une action déjà effectuée lors d’une perte de focus et ne créer aucun timer applicatif.
- [X] T012 [US1] Composer fond, feedback intérieur centré, contenu puis focus dans `crates/milotic-iced/src/components/button.rs` et `crates/milotic-iced/src/components/mod.rs` avec le rendu T007 ; supprimer le masquage par fond opaque et le double lavis générique pour Button seulement ; employer centre/rayon du layout courant sans géométrie Aurora fixe ni lumière sur le libellé, et faire passer T008.
- [X] T013 [US1] Ajouter dans `apps/component-gallery/tests/button_motion.rs` un parcours autonome d’activations répétées avec état applicatif réel, alternance souris/clavier, suppression pendant feedback et deux boutons ; vérifier absence d’action différée et demande NextFrame active puis Wait au terme de l’enveloppe (FR-008/010/011).
- [X] T014 [US1] Exécuter les vérifications US1 et consigner les commandes/résultats et captures centrées reproductibles dans `specs/002-button-animations/validation/activation.md`, avec images sous `target/button-motion-candidates/` ; distinguer succès fonctionnel et apparence candidate.

**Checkpoint**: MVP technique de confirmation testable sans halo local. La réduction US3 est obligatoire avant livraison de ce MVP.

## Phase 4: User Story 3 — Utiliser le bouton sans mouvement (P1)

**Goal**: Réduction immédiate, états statiques compréhensibles et aucune animation autonome au repos.
**Independent Test**: Injecter Reduce/Unknown et réduction locale avant/pendant le feedback ; toutes les activations restent fonctionnelles, focus conservé, aucune reprise historique ni NextFrame après stabilisation.

### Tests

- [X] T015 [P] [US3] Ajouter dans `crates/milotic-iced/tests/button_motion.rs` les cas de réduction avant/pendant l’enveloppe, changement de Design dans diff sans tick supplémentaire, désactivation et reset ; vérifier arrêt immédiat, focus approprié, actions conservées, absence de reprise d’anciennes activations et fin des redraws pour les trois durées/deux courbes (FR-007/008, SC-005).
- [X] T016 [P] [US3] Ajouter dans `apps/component-gallery/tests/button_motion.rs` les parcours de préférences injectées Reduce/Unknown/NoPreference et réduction locale, priorité système, reset et replay sans fausse activation ; réutiliser `apps/component-gallery/src/settings.rs` sans modifier les préférences du bureau.

### Implementation

- [X] T017 [US3] Appliquer dans `crates/milotic-iced/src/components/mod.rs` et `crates/milotic-iced/src/components/button_effects.rs` la réduction dès diff et avant dessin : supprimer l’enveloppe, résoudre immédiatement les états statiques courants, arrêter la programmation d’images et ne rejouer aucun historique à la réautorisation ; garder le composant consommateur de Design.reduced sans abonnement portail propre.
- [X] T018 [US3] Raccorder si nécessaire dans `apps/component-gallery/src/session.rs` et `apps/component-gallery/src/gallery.rs` les préférences effectives et commandes de replay/génération existantes aux effets Button, sans nouvelle connexion D-Bus ; faire passer T015/T016 et conserver la priorité système Unknown/Reduce.
- [X] T019 [US3] Exécuter les contrôles US3 et enregistrer dans `specs/002-button-animations/validation/reduced-motion.md` les résultats, les états statiques et la preuve NextFrame→Wait ; ne pas présenter les préférences injectées comme un test du portail réel.

**Checkpoint**: US1 + US3 constitue le MVP livrable sous réserve des validations finales et artistiques applicables.

## Phase 5: User Story 2 — Identifier la zone survolée (P2)

**Goal**: Halo local au pointeur, transitions continues et repos fixe, sans altérer focus ou géométrie.
**Independent Test**: Entrer, déplacer, sortir/rentrer dix fois, puis rester immobile ; halo local, valeur continue aux inversions et aucune image autonome après le profil. Refaire sous réduction et aux échelles 1/2.

### Tests

- [X] T020 [P] [US2] Ajouter dans `crates/milotic-iced/tests/button_motion.rs` les tests du vrai Button pour positions locales gauche/droite, dix inversions, sortie pendant pression, halo statique sous réduction, un survol immobile pendant une seconde et deux boutons indépendants ; vérifier focus toujours visible, layout identique et aucun NextFrame au repos (FR-002/005/007/008/009, SC-003/004/007).
- [X] T021 [P] [US2] Ajouter dans `apps/component-gallery/tests/button_motion.rs` les scénarios de survol et captures à temps fixé sous redimensionnement, défilement et échelles 1/2 ; vérifier absence d’éclairage hors viewport/coins arrondis et distinguer variations du halo et invariance du feedback centré.

### Implementation

- [X] T022 [US2] Ajouter dans `crates/milotic-iced/src/components/button_effects.rs` la position normalisée « absente hors zone visible », la dernière position de sortie et la Transition de survol ; calculer les coordonnées et le centre dans le layout complet, en réservant l’intersection avec le viewport à la visibilité et au découpage ; conserver la valeur visible à chaque inversion, borner les coordonnées et employer le profil Design résolu sans changer le layout.
- [X] T023 [US2] Raccorder événements, réduction et dessin du halo dans `crates/milotic-iced/src/components/mod.rs` avec le calcul T007 : actualiser depuis le layout courant, conserver la position de sortie pendant extinction, stabiliser immédiatement sous réduction et limiter les redraws autonomes aux transitions/replay actifs ; faire passer T020/T021 sans modifier Switch/Slider/Text Input.
- [X] T024 [US2] Rendre les exemples de survol/activation/réduction manipulables et les chemins durée/courbe identifiables dans `apps/component-gallery/src/catalogue.rs`, `apps/component-gallery/src/gallery.rs` et `apps/component-gallery/src/session.rs` en réutilisant les commandes existantes ; ne pas exposer de compteur ni de tick de galerie dans l’API Button.
- [X] T025 [US2] Exécuter les contrôles US2 et enregistrer dans `specs/002-button-animations/validation/hover.md` les captures sous `target/button-motion-candidates/`, la stabilité pendant une seconde, le nombre borné de primitives et le coût observé tiny-skia/wgpu ; signaler toute approximation visuelle insuffisante avant de poursuivre l’intégration finale.

**Checkpoint**: Les trois histoires sont vérifiables indépendamment dans leurs scénarios et intégrées sans animation permanente.

## Phase 6: Polish & Cross-Cutting Concerns

- [X] T026 Exécuter séquentiellement les trois sous-étapes de la solution T002 : (1) collecte sémantique et identités stables via Operation::custom, (2) adaptateur Linux AccessKit/AT-SPI avec file de requêtes d’action et synchronisation du focus/suppression, (3) tests du schéma et des actions hors écran puis vérification du transport sur bus isolé ; préserver et corriger l’exposition accessible requise de Button dans `crates/milotic-iced/src/components/button.rs` et `crates/milotic-iced/src/components/mod.rs` ; ajouter les vérifications adaptées dans `crates/milotic-iced/tests/button_motion.rs` et compléter `specs/002-button-animations/validation/accessibility.md` avec preuves des noms/rôles/états/actions, sans confondre focus interne et lecteur d’écran ; si la pile empêche FR-012, tracer le blocage précisément et ne pas cocher cette tâche comme satisfaite ni inventer une dérogation.
- [X] T027 Compléter dans `apps/component-gallery/tests/button_motion.rs` la matrice hors écran tiny-skia puis wgpu explicitement sélectionné : repos, deux survols, focus, pression, milieu/fin d’activation, disabled, reduced et deux instances, échelles 1/2 ; produire des captures répétables dans `target/button-motion-candidates/`, vérifier le moteur réellement utilisé et consigner tout adaptateur indisponible comme contrôle non exécuté dans `specs/002-button-animations/validation/rendering.md`.
- [X] T028 Exécuter le comparateur existant de `apps/component-gallery/tests/gallery_visual.rs` et conserver `apps/component-gallery/tests/visual/` intact ; enregistrer les divergences dans `specs/002-button-animations/validation/rendering.md` sans ignorer/affaiblir le test, puis compléter sans écraser les travaux existants `specs/001-component-gallery/plan.md`, `specs/001-component-gallery/tasks.md` et `specs/001-component-gallery/validation/button-animations.md` si la stratégie ou le statut de validation de la galerie change.
- [X] T029 Exécuter fmt, Clippy et les tests verrouillés adaptés puis les vérifications complètes de `specs/002-button-animations/quickstart.md` dans devenv ; enregistrer commandes exactes, succès, échecs et limites dans `specs/002-button-animations/validation/checks.md`, y compris les non-régressions des autres contrôles et de l’exemple Aurora.
- [ ] T030 Soumettre les candidats concrets issus de `target/button-motion-candidates/` à la revue brand-director et à l’approbation artistique explicite ; consigner dans `specs/002-button-animations/validation/design-decisions.md` la résolution de chaque décision ouverte de `specs/002-button-animations/spec.md`, les contrastes/lisibilité et les ajustements nécessaires ; ne pas cocher tant que l’approbation manque et ne pas promouvoir implicitement de nouvelles valeurs en tokens.
- [ ] T031 Après T030 seulement, traiter les éventuelles nouvelles références explicitement approuvées dans `apps/component-gallery/tests/visual/` et son `SHA256SUMS`, puis réexécuter `apps/component-gallery/tests/gallery_visual.rs` et consigner le résultat dans `specs/002-button-animations/validation/rendering.md` ; si aucun remplacement n’est nécessaire, documenter ce constat. Aucun test ordinaire ne crée ni remplace de référence.
- [ ] T032 Documenter et recueillir la courte recette manuelle Linux/Wayland/Hyprland et portail dans `specs/002-button-animations/validation/manual-wayland.md` : navigation, confort des effets, préférence système, versions réellement utilisées et limites ; ne piloter ni clavier/souris/fenêtres ni préférences du bureau personnel sans demande explicite, et laisser la tâche ouverte si la recette n’est pas exécutée.
- [ ] T033 Consolider dans `specs/002-button-animations/validation/README.md` la couverture finale FR-001 à FR-012 et SC-001 à SC-007 avec liens vers preuves, contrôles manquants et décisions ; mettre à jour `specs/002-button-animations/quickstart.md` selon les commandes réellement disponibles et ne déclarer la fonctionnalité terminée qu’après résolution des échecs, décisions artistiques et obligations d’accès.

## Dependencies & Execution Order

### Graphe des phases

```text
Setup (T001–T002)
  → Fondations (T003–T007)
    → US1 (T008–T014, P1)
      → US3 (T015–T019, P1)
        → US2 (T020–T025, P2)
          → Validation transversale (T026–T033)
```

Les histoires sont testables isolément ; l’ordre d’intégration est volontairement séquentiel parce qu’elles modifient les mêmes fichiers. US3 valide d’abord le feedback US1 puis US2 complète ses vérifications de réduction du halo. Ne pas livrer US1 animée avant US3.

### Dépendances détaillées

- T001/T002 peuvent avancer indépendamment ; T002 constitue une porte préalable de faisabilité de l’accessibilité et impose, si nécessaire, la révision du plan et la décomposition de T026 avant toute implémentation. T003 s’appuie sur leur contexte. T004–T007 s’exécutent dans l’ordre pour éviter les modifications concurrentes de l’infrastructure et de Control.
- Après T007, T008/T009 peuvent être écrites ensemble ; elles doivent échouer sur le comportement absent avant T010–T012. T013 suit l’intégration ; T014 exige leur réussite.
- Après T014, T015/T016 sont indépendantes ; T017/T018 intègrent puis T019 vérifie.
- Après T019, T020/T021 sont indépendantes ; T022–T024 intègrent puis T025 vérifie.
- T026 et T027 suivent les histoires ; T028 et T029 évaluent ensuite l’état complet. T030 exige les candidats et résultats disponibles. Les corrections artistiques impliquent de rejouer les contrôles affectés avant T031.
- T031 dépend d’une décision explicite en T030. T032 peut être recueillie après les contrôles hors écran sans automatiser le bureau. T033 dépend de toutes les validations applicables ; les tâches non exécutées restent ouvertes.

## Parallel Examples

Ces possibilités décrivent le découpage des fichiers, sans demander de lancer des agents.

- Setup : T001 (`validation/environment.md`) et T002 (`validation/accessibility.md`).
- US1, après T007 : T008 (`crates/milotic-iced/tests/button_motion.rs`) et T009 (bloc `#[cfg(test)]` de `crates/milotic-iced/src/components/button_effects.rs`).
- US3, après T014 : T015 (tests du composant) et T016 (tests de galerie).
- US2, après T019 : T020 (tests du composant) et T021 (tests de galerie).

Ne pas paralléliser les implémentations qui écrivent `components/mod.rs`, `button_effects.rs` ou les mêmes suites de tests.

## Implementation Strategy

1. Préserver les modifications existantes, établir les preuves et la faisabilité d’accessibilité, puis les fondations sans nouvelle dépendance pour les animations ; réviser explicitement le plan et les tâches si T002 identifie des besoins d’accessibilité supplémentaires.
2. Construire US1 puis US3 pour le MVP technique : feedback centré, action immédiate et réduction obligatoire, sans halo local requis à ce stade.
3. Ajouter US2 : le halo ne doit pas changer le contrat d’activation déjà vérifié.
4. Exécuter la validation croisée, résoudre les décisions sur des candidats concrets et demander l’approbation uniquement lorsque le résultat est reviewable.
5. Conserver les comparaisons approuvées et la recette manuelle comme contrôles distincts. Un test réussi, une capture candidate ou un manque simplement documenté ne remplace pas une exigence satisfaite.

## Traçabilité et décompte

- US1 : T008–T014, 7 tâches ; FR-001/003/004/005/008/009/010/011, SC-001/002/003/007.
- US3 : T015–T019, 5 tâches ; FR-007/008/009/011, SC-004/005.
- US2 : T020–T025, 6 tâches ; FR-001/002/005/006/007/008/009/010/011, SC-003/004/006/007.
- Commun : T001–T007 et T026–T033, 15 tâches ; notamment FR-006/009/011/012 et SC-006.

Total : 33 tâches ; les marqueurs indiquent uniquement les contrôles effectivement exécutés. Les quatre groupes `[P]` n’ont pas de dépendance interne ; tous leurs prérequis restent obligatoires.

## État après exécution — 2026-11-06

T001–T029 exécutées ; preuves dans validation/. T030 reste ouverte en attente d’approbation artistique explicite. T031 attend cette décision ; les références actuelles passent et n’ont pas été remplacées. T032 reste ouverte : aucune recette de bureau autorisée/exécutée. T033 contient un état de couverture dans validation/README.md mais sa consolidation de clôture attend les validations restantes. Aucune checklist de qualité des exigences n’a été modifiée par implement.

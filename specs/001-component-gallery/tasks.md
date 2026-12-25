# Tasks: Première Component Gallery de Milotic

**Input**: Documents de `specs/001-component-gallery/` : [plan](plan.md), [spécification](spec.md), [recherche](research.md), [modèle](data-model.md), [contrat utilisateur](contracts/gallery.md), [adaptation Iced](contracts/iced-adaptation.md), [guide de validation](quickstart.md).

**Prerequisites**: Constitution 2.0.0 ; contrats et sources de marque existants. Aucune implémentation existante à remplacer.

**Tests**: Les validations fonctionnelles sont explicitement requises dans la spécification et la constitution. Les tâches incluent des tests ciblés et des recettes réelles ; aucun objectif de couverture arbitraire. Écrire les tests de contrat avant le comportement concerné et constater leur échec utile, puis les faire passer. Les chemins de tests correspondent à des tests à créer, pas déjà présents.

**Organization**: US1 et US4 sont P1 ; US2 et US3 P2. Les numéros US restent ceux de la spécification. Les phases de récit sont exécutables et vérifiables séparément après leurs prérequis déclarés ; la recette finale rassemble les interactions entre récits.

## Format: `[ID] [P?] [Story] Description`

Chaque tâche commence par une case non cochée et un identifiant séquentiel. `[P]` désigne uniquement un travail sur des fichiers distincts, après ses prérequis ; il ne dispense jamais de ceux-ci. Tous les chemins sont relatifs à la racine du dépôt.

## Path Conventions

Bibliothèque : `milotic/crates/milotic-iced/`. Application : `milotic/apps/component-gallery/`. Documents et preuves : `specs/001-component-gallery/`. Les tokens et sources artistiques restent en lecture seule ; toute décision manquante doit être signalée plutôt qu'inventée.

## Phase 1: Setup — workspace et environnement

**Objectif** : obtenir un environnement reproductible et une fenêtre native ordinaire.

- [X] T001 Créer le workspace à deux membres dans `Cargo.toml`, `milotic/crates/milotic-iced/Cargo.toml`, `milotic/crates/milotic-iced/src/lib.rs`, `milotic/apps/component-gallery/Cargo.toml` et `milotic/apps/component-gallery/src/main.rs` ; déclarer Iced 0.14.0 avec advanced/Tokio/Wayland/wgpu, serde/serde_json et ashpd 0.13.13 selon le plan, sans fork ni dépendance Hyprland/Layer Shell.
- [X] T002 Déclarer Rust stable compatible avec les dépendances, bibliothèques natives et paquets Instrument Sans/IBM Plex Mono dans `devenv.nix` et `devenv.yaml` ; exposer les chemins de polices, utiliser le pilote hôte et ignorer uniquement les artefacts de build dans `.gitignore`.
- [X] T003 Résoudre et verrouiller les dépendances dans `Cargo.lock` et `devenv.lock`, compiler et lancer la fenêtre de `milotic/apps/component-gallery/src/main.rs` depuis devenv ; consigner versions effectives et résultat Wayland dans `specs/001-component-gallery/validation/environment.md`, sans prétendre qu'une configuration Bonsly prouve l'état actif.

**Checkpoint** : fenêtre native ouvrable depuis l'environnement déclaré ; toute erreur de dépendance, police ou GPU est explicite.

## Phase 2: Foundational — tokens et mécanismes partagés

**Objectif** : établir les fondations utilisées par tous les récits. Fin de phase obligatoire avant les composants.

- [X] T004 Définir les tests de résolution et conversion dans `milotic/crates/milotic-iced/tests/tokens.rs` : alias composites, héritage de type, cycle, chemin absent, unités non prises en charge, OKLCH/alpha, rem et filet ; vérifier la contrainte « Chemin existant, alias sans cycle, type et unité pris en charge ; aucune valeur de marque dupliquée. »
- [X] T005 Implémenter dans `milotic/crates/milotic-iced/src/tokens.rs` la lecture embarquée du JSON existant, la résolution locale et les conversions du contrat Iced ; garder chemins et chaîne d'alias pour inspection, utiliser la racine technique 16 unités/rem et traiter le filet en pixel physique ; faire passer T004 sans générateur ni copie normative de valeurs.
- [X] T006 [P] Définir puis tester dans `milotic/crates/milotic-iced/src/focus.rs` les capacités Focusable/identifiants et l'annulation des pressions pour contrôles adaptés : attributs combinables enabled/hovered/focused/pressOrigin/dragging, événement traité une seule fois, annulation à la perte de focus/fenêtre ou désactivation ; ne pas créer de registre de focus concurrent aux champs natifs.
- [X] T007 Charger explicitement les familles et graisses de `devenv.nix` dans `milotic/apps/component-gallery/src/main.rs`, appliquer les rôles de `milotic/crates/milotic-iced/src/tokens.rs` et présenter les diagnostics tokens/polices ; contrôler les familles réellement chargées, sans repli silencieux ni téléchargement au lancement.

**Checkpoint** : tests des tokens réussis, rendu de texte de référence observable, capacités communes disponibles. T006 peut avancer pendant T004–T005 ; T007 attend T005 et T002.

## Phase 3: US1 — Inspecter et manipuler les cinq composants (P1)

**Objectif** : fournir les exemples réels et leurs principaux états, sans comparaison ni laboratoire de mouvement nécessaires.

**Test indépendant** : ouvrir les cinq vues, cliquer et manipuler leurs contrôles, vérifier résultats/valeurs, hover/pressed/focus/disabled, texte vide/rempli/erreur et enfants de Panel. Les activations clavier élémentaires font partie de chaque composant ; le parcours transversal est complété en US4.

### Tests de contrat

- [X] T008 [US1] Écrire les tests d'événements Iced et d'opérations réelles dans `milotic/crates/milotic-iced/tests/components.rs` pour Button, Text Input, Switch, Slider et Panel : activation unique, clavier focalisé, disabled sans modification, annulations, édition conservée, focus combiné au hover/pressed et absence de focus propre à Panel.

### Implémentation

- [X] T009 [P] [US1] Composer ou adapter Button dans `milotic/crates/milotic-iced/src/components/button.rs` : clic et Entrée/Espace au relâchement valide, focus visible, pression observable, répétition ignorée et aucune double émission ; exposer le composant sans compteur de galerie dans son API.
- [X] T010 [P] [US1] Adapter l'éditeur natif dans `milotic/crates/milotic-iced/src/components/text_input.rs` : libellé, chaîne Unicode, erreur optionnelle textuelle, sélection/presse-papiers/édition préservés, disabled exclu des opérations de focus et de l'édition ; conserver l'identifiant et le curseur aux reconstructions.
- [X] T011 [P] [US1] Composer ou adapter Switch dans `milotic/crates/milotic-iced/src/components/switch.rs` : booléen contrôlé par le consommateur, bascule unique clic/Espace, focus et pression observables, répétition ignorée, valeur conservée si disabled.
- [X] T012 [P] [US1] Implémenter Slider dans `milotic/crates/milotic-iced/src/components/slider.rs` avec souris et clavier focalisé indépendant du survol, flèches et Début/Fin, glissement annulable et disabled réel ; appliquer « minimum < maximum, pas > 0, valeurs finies, valeur bornée et alignée sur le pas depuis le minimum ; les exemples initiaux utilisent des bornes alignées sur le pas. »
- [X] T013 [P] [US1] Composer Panel dans `milotic/crates/milotic-iced/src/components/panel.rs` avec contenu et contrôles enfants, rôles de surface/espace/rayon existants et sans focus/pressed/disabled propres ; rendre l'absence de ces états explicable au catalogue.
- [X] T014 [US1] Exporter les composants dans `milotic/crates/milotic-iced/src/lib.rs` et `milotic/crates/milotic-iced/src/components/mod.rs`, puis faire passer tous les tests de `milotic/crates/milotic-iced/tests/components.rs` ; corriger les erreurs à leur source sans remplacer les événements réels par de simples tests de booléens.
- [X] T015 [US1] Créer les définitions, exemples initiaux et candidats dans `milotic/apps/component-gallery/src/catalogue.rs` et `milotic/apps/component-gallery/src/session.rs` : « Identifiant unique ; toute non-applicabilité expliquée. », « Une association non établie est expérimentale ; aucun booléen de galerie ne l'approuve. » ; stocker compteur Button, chaîne/erreur Text Input, booléen Switch, bornes/pas/valeur Slider et composition Panel uniquement en mémoire.
- [X] T016 [US1] Assembler les cinq vues et la navigation dans `milotic/apps/component-gallery/src/main.rs` à partir des composants adaptés : rôle, matrice nommée, états réels, résultats/valeurs et reset local ; distinguer les aperçus figés des interactions, les états non applicables de Panel et les candidats non normatifs.
- [X] T017 [US1] Exécuter le parcours US1 du guide sur Linux et consigner chaque état/candidat réellement vérifié dans `specs/001-component-gallery/validation/us1.md` avec captures dans `specs/001-component-gallery/validation/captures/` ; vérifier notamment texte long/accentué, annulation et bornes, corriger les défauts concernés avant de déclarer l'histoire réussie.

**Checkpoint** : les cinq composants fonctionnent et sont inspectables ; résultat documentaire distinct des validations non exécutées.

## Phase 4: US4 — Clavier complet, lisibilité et rendu Linux (P1)

**Objectif** : rendre le parcours des composants et commandes accessibles au clavier et vérifiables à deux échelles. Les commandes ajoutées en US2/US3 réutiliseront ce mécanisme, puis seront contrôlées à leur intégration.

**Test indépendant** : sur la galerie US1, naviguer entièrement sans souris dans les deux sens, manipuler les quatre contrôles, inspecter Panel, vérifier focus remis en vue, libellés, erreurs, contrastes et échelles 100 %/200 %. Le contrôle du mouvement et des commandes encore absentes sera effectué en recette finale.

### Tests de contrat

- [X] T018 [US4] Écrire les tests de parcours dans `milotic/crates/milotic-iced/tests/focus_navigation.rs` avec champ natif et contrôles adaptés : Tab/Maj+Tab, exclusion disabled, unicité du focus, destination visible, changement de page et « Si le contrôle focalisé disparaît ou devient désactivé, transférer au prochain contrôle actif, sinon au précédent ; s'il n'en existe aucun, supprimer le focus. »

### Implémentation et validation

- [X] T019 [US4] Compléter les opérations de traversée et de défilement dans `milotic/crates/milotic-iced/src/focus.rs` : un seul routage Tab, bouclage au niveau fenêtre si retenu, calcul du déplacement minimal selon bornes/offsets et préservation du curseur du champ ; faire passer T018 sans raccourci volant les touches d'édition.
- [X] T020 [US4] Intégrer focus, réagencement, défilement et libellés/valeurs/erreurs visibles dans `milotic/apps/component-gallery/src/main.rs` ; respecter navigation → commandes → exemples/enfants → réglages et conserver cet ordre à 200 % et en fenêtre étroite.
- [X] T021 [US4] Exécuter la revue clavier/contrastes/mise à l'échelle de la galerie US1 dans `specs/001-component-gallery/validation/us4.md` : mêmes états à 100 % et 200 %, alpha composé, seuils de spec.md « Critères de contraste » (texte actif/information 4,5:1 ; indicateurs fonctionnels/focus 3:1 ; contenu disabled sans seuil mais identifiable), filet physique et information compréhensible sans couleur ; documenter les écarts de sources sans modifier arbitrairement les tokens, corriger les défauts d'implémentation et séparer report du lecteur d'écran des exigences maintenues.

**Checkpoint** : le socle P1 est démontrable au clavier ; aucune conformité intégrale ou lecteur d'écran annoncée.

## Phase 5: US2 — Comparer et expérimenter (P2)

**Objectif** : comparer deux exemples équivalents et explorer les décisions ouvertes sans mutation des sources.

**Test indépendant** : pour chacun des cinq composants, afficher deux exemples, comparer leurs quatre dimensions visuelles, essayer un candidat, réinitialiser puis relancer ; valeurs indépendantes et empreintes des sources inchangées.

### Tests de contrat

- [X] T022 [US2] Écrire dans `milotic/apps/component-gallery/tests/comparison.rs` les tests de session de comparaison et reset : « Les deux exemples comparés ont le même contenu initial ; leurs valeurs de manipulation restent indépendantes. », options visuelles sans mutation de la valeur de l'autre exemple, reconstruction au relancement et absence de chemin d'écriture des sources de marque.

### Implémentation et validation

- [X] T023 [US2] Ajouter Comparison, essais de session et réinitialisation dans `milotic/apps/component-gallery/src/session.rs` : « Réinitialiser restaure les valeurs et associations initiales, sans modifier la préférence système. » et « Relancer reconstruit la session ; aucun fichier d'essais persistant. » ; faire passer T022, sans fonction d'adoption ni export de tokens.
- [X] T024 [US2] Documenter les trois OpenDecision initiales dans `milotic/apps/component-gallery/src/catalogue.rs` et `specs/001-component-gallery/decisions.md` avec question, sources, options, impact et statut ; respecter « aucune mutation vers « décidé » depuis l'application. » et conserver toute association non établie explicitement expérimentale.
- [X] T025 [US2] Ajouter la comparaison simultanée et l'inspection des différences de surfaces/contours/espaces/typographies dans `milotic/apps/component-gallery/src/main.rs`, avec chemins et valeurs résolues ; ajouter pour chaque exemple des commandes accessibles au clavier de sélection des candidats de surface, contour, espacement et typographie parmi les tokens existants, afficher leur statut « Expérimental », appliquer les changements uniquement à cet exemple et permettre leur réinitialisation, sans éditeur libre de tokens ; commandes clavier adaptées, références toujours accessibles et défilement/remise en vue fonctionnels en fenêtre étroite.
- [X] T026 [US2] Exécuter SC-002/SC-005 et le scénario US2 de modification d'options au clavier pour les quatre dimensions et chacun des cinq composants : changement de rendu observable, références et statut « Expérimental » visibles, autre exemple inchangé, restauration par reset ; comparer les empreintes des sources avant/après et consigner reset/relancement des cinq composants dans `specs/001-component-gallery/validation/us2.md` ; signaler les essais sans les adopter et corriger les défauts observés.

**Checkpoint** : comparaison et essais réversibles opérationnels, sans décision artistique implicite.

## Phase 6: US3 — Mouvement et réduction du mouvement (P2)

**Objectif** : rejouer les profils existants dans les interactions réelles et appliquer la priorité système.

**Test indépendant** : sélectionner les trois durées et deux courbes, répéter et inverser dix fois une transition, vérifier dernier état et repos ; tester réduction locale, système Reduce et Unknown sans dépendre des essais visuels US2.

### Tests de contrat

- [X] T027 [P] [US3] Écrire dans `milotic/crates/milotic-iced/tests/motion.rs` les tests à horloge contrôlée : résolution x de la cubique, bornes exactes, dépassement de position permis par direct, opacité/canaux bornés, inversion depuis la valeur visible, dix inversions, état fonctionnel immédiat et aucun redraw propre aux transitions au repos.
- [X] T028 [P] [US3] Écrire dans `milotic/apps/component-gallery/tests/settings.rs` les tests d'une source de préférences substituable : « Unknown | NoPreference | Reduce », les six combinaisons des trois états système avec réduction locale activée/désactivée selon la formule unique de data-model.md, priorité Reduce sur le réglage local, réduction effective en Unknown, changement pendant transition, erreur de suivi, nouvelle tentative et arrêt du flux à la fermeture.

### Implémentation et validation

- [X] T029 [P] [US3] Implémenter le module local de transition dans `milotic/crates/milotic-iced/src/motion.rs` à partir des chemins de durée/courbe résolus, horloge monotone et coefficients exacts ; assurer « L'état fonctionnel change immédiatement ; une inversion repart de la valeur visuelle courante. » et « Fin, réduction effective ou réinitialisation arrête les demandes d'images. » ; faire passer T027.
- [X] T030 [P] [US3] Implémenter lecture/suivi ashpd Settings via Tokio et diagnostics dans `milotic/apps/component-gallery/src/settings.rs` ; respecter « Réduction effective = système Reduce OU système Unknown OU réduction locale. » et « Unknown reste affiché comme inconnu ; tant que le système est inconnu, réduction active par prudence. » ; faire passer T028 sans intégration Hyprland ni écriture du portail.
- [X] T031 [US3] Appliquer les transitions à des changements réels dans `milotic/crates/milotic-iced/src/components/button.rs`, `milotic/crates/milotic-iced/src/components/text_input.rs`, `milotic/crates/milotic-iced/src/components/switch.rs` et `milotic/crates/milotic-iced/src/components/slider.rs` ; garder Panel immobile comme conteneur structurel, annuler les transitions en réduction/reset et demander seulement les images nécessaires sans retarder les messages fonctionnels.
- [X] T032 [US3] Ajouter dans `milotic/apps/component-gallery/src/main.rs` et `milotic/apps/component-gallery/src/session.rs` les commandes clavier de sélection/rejeu, les chemins des trois durées/deux courbes, la réduction locale et l'état système connu/inconnu ; reset conserve la préférence système, et aucune animation ne déplace le focus.
- [X] T033 [US3] Compléter la recette mouvement par tests hors écran et une courte vérification manuelle de lecture/suivi du portail, sans pilote du bureau personnel, dans `specs/001-component-gallery/validation/us3.md` ; joindre dix inversions, réduction pendant transition, instrumentation de repos et résultat du backend réel, consigner « non exécuté » si le système ne permet pas un contrôle, sans l'assimiler à une réussite.

**Checkpoint** : mouvement rejouable, interrompable et réductible ; limites du portail explicites.

## Phase 7: Polish & Cross-Cutting Concerns

**Objectif** : réunir les preuves de livraison sans étendre le périmètre.

- [X] T034 Rejouer les interactions croisées dans `milotic/apps/component-gallery/tests/session.rs` : changement de page ou reset pendant pression/transition, comparaison puis mouvement, valeurs indépendantes, suppression de cible focalisée et préférences conservées ; corriger les régressions dans les modules concernés et vérifier fmt/clippy/tests locked depuis devenv.
- [X] T035 Exécuter la recette finale avec E2E/captures hors écran, approbation explicite des références et courte revue manuelle Linux/Wayland, sans automatiser le bureau personnel : `specs/001-component-gallery/quickstart.md` sur Linux/Wayland sous Hyprland et compléter `specs/001-component-gallery/validation/acceptance.md`, `specs/001-component-gallery/validation/environment.md` et `specs/001-component-gallery/validation/captures/` avec la matrice composant/candidat/état, parcours clavier intégrant US2/US3, contrastes selon les seuils et exceptions de spec.md « Critères de contraste », échelles, mouvement et versions réelles ; distinguer réussi/échoué/non exécuté et report explicite des technologies d'assistance.
- [X] T036 Vérifier la cohérence de `specs/001-component-gallery/decisions.md`, `specs/001-component-gallery/validation/acceptance.md` et `specs/001-component-gallery/quickstart.md` avec les commandes et résultats effectifs ; résoudre les écarts applicables avant de déclarer un composant terminé, laisser les options artistiques non adoptées comme expérimentales et rendre explicite tout contrôle restant non exécuté.

## Phase 8 : Validation hors écran — révision du 2026-11-05

- [X] T037 Inscrire la règle de non-pilotage du bureau dans `AGENTS.md`, extraire l’état/update/vue dans `milotic/apps/component-gallery/src/gallery.rs` et le chargement partagé dans `src/fonts.rs`, conserver le lancement dans `src/main.rs` et les exports dans `src/lib.rs`.
- [X] T038 Ajouter `iced_test` aux dépendances de développement verrouillées, rendre les composants sélectionnables par texte/identifiant sans réintroduire le focus disabled, puis vérifier quatre parcours réels dans `milotic/apps/component-gallery/tests/gallery_e2e.rs` et leur runtime isolé dans `tests/support/mod.rs`.
- [X] T039 Ajouter `milotic/apps/component-gallery/tests/gallery_visual.rs` : produire dix PNG hors écran déterministes aux deux échelles sous `target/`, séparer la comparaison en lecture seule des références, échouer si une référence manque/diffère et documenter leur approbation dans `tests/visual/README.md` ; aucune image n’est approuvée par cette tâche.
- [X] T040 Aligner `plan.md`, `research.md`, `quickstart.md` et les preuves avec cette stratégie ; vérifier fmt, Clippy et tests verrouillés, dont le refus d’une référence manquante. T033/T035 restent distinctes de la mise en place de l’outillage.

T038 et T039 attendent T037 ; T040 attend leurs résultats. Ces tâches ne valident pas
rétroactivement les captures natives rejetées et ne clôturent pas la recette finale.

## Dependencies & Execution Order

### Phase Dependencies

```text
Setup T001–T003
  → Fondations T004–T007
    → US1 T008–T017 (P1)
      → US4 T018–T021 (P1)
        → US2 T022–T026 (P2) ─┐
        → US3 T027–T033 (P2) ─┴→ Intégration/recette T034–T036
```

US2 et US3 peuvent être conçues/testées séparément après le socle P1. Leur intégration modifie main.rs/session.rs : sérialiser T025 et T032, ainsi que T023 et T032. Ordre linéaire recommandé : US1 → US4 → US2 → US3 ; les marqueurs P n'imposent pas le recours à des agents.

### Within Each User Story

- US1 : T008 avant T009–T013 ; ces cinq tâches utilisent des fichiers distincts et attendent la fin des fondations. T014 attend les cinq ; T015 → T016 → T017 après T014.
- US4 : T018 → T019 → T020 → T021. Aucun parallélisme d'implémentation dans cette tranche : focus et intégration se vérifient ensemble.
- US2 : T022 → T023 → T024 → T025 → T026. T024 peut être préparée à partir du catalogue US1 mais reste séquentielle pour limiter les conflits.
- US3 : T027 → T029 et T028 → T030 sont deux chaînes indépendantes. T031 et T032 attendent les deux chaînes ; T033 attend leur intégration complète. Les modifications communes restent séquentielles.
- Final : T034 → T035 → T036. Ne cocher une tâche de recette qu'après son exécution réelle ; si un accès manque, documenter le contrôle non exécuté et laisser le critère concerné ouvert.

## Parallel Examples

### US1

Après T008 et fondations terminées, T009 Button et T010 Text Input peuvent avancer en parallèle ; T011 Switch, T012 Slider et T013 Panel sont également indépendantes par fichier. T014 centralise les exports et les tests, sans modifications concurrentes de lib.rs/mod.rs.

### US4

Pas de paire de tâches marquée P : exécuter T018 puis T019 puis T020, et enfin la recette T021. Une validation à deux échelles ne devient pas un travail parallèle si elle dépend de corrections en cours.

### US2

Pas de tâche marquée P dans ce récit : modèle, catalogue et vue sont une petite chaîne. Les tests T022 peuvent être préparés en parallèle des tests de mouvement T027/T028, après le socle P1, car leurs fichiers sont distincts et ils ne dépendent pas de leur implémentation mutuelle.

### US3

T027 (tests de courbes) et T028 (tests de préférences) peuvent avancer ensemble ; après leurs contrats respectifs, T029 (motion.rs) et T030 (settings.rs) peuvent avancer ensemble. T031/T032 intègrent ensuite les deux capacités séquentiellement.

## Implementation Strategy

### MVP first

Livrer d'abord Setup + fondations + US1 : les cinq composants manipulables forment un premier incrément démontrable. US1 inclut déjà le clavier propre aux composants ; US4 complète le parcours global et la preuve de lisibilité. Le socle P1 recommandé pour une première revue est donc US1 + US4. Ce MVP ne constitue pas encore la livraison complète demandée, qui inclut US2/US3 et la recette finale.

### Incremental Delivery

Valider chaque checkpoint avant d'ajouter le récit suivant. Ajouter comparaison puis mouvement sans casser les cinq exemples. Les décisions artistiques ouvertes restent des données du laboratoire et ne sont jamais approuvées par une case de tâche cochée. L'absence de lecteur d'écran est un report de périmètre, pas une réussite de conformité.

## Traceability & Validation

| Exigence / critère | Tâches principales |
| --- | --- |
| FR-001 : fenêtre native indépendante | T001–T003, T035 |
| FR-002–FR-004 : cinq composants et états réels ; SC-001 | T008–T017 |
| FR-005 : comparaison ; SC-002 | T022–T026 |
| FR-006 : références existantes | T004–T007, T015, T024–T025 |
| FR-007 : décisions et essais ; SC-005 | T022–T026, T036 |
| FR-008 : mouvement ; SC-004 | T027, T029, T031–T033 |
| FR-009 : préférence système | T028, T030, T032–T033 |
| FR-010 : clavier complet ; SC-003 | T006, T008–T014, T018–T021, T025–T026, T032–T035 |
| FR-011 : informations perceptibles | T010, T015–T016, T020–T021, T035 |
| FR-012–FR-013 : validation et preuves ; SC-006 | T017, T021, T026, T033–T036 |

Validation documentaire initiale, avant implémentation : 36 tâches, identifiants séquentiels, chemins explicites et étiquettes US dans toutes les phases de récit. US1 : 10 ; US4 : 4 ; US2 : 5 ; US3 : 7 ; Setup/Fondations : 7 ; final : 3. Toutes les cases restent ouvertes ; aucune implémentation ou recette n'a été réalisée par cette commande.

## État après implémentation

40 tâches sur 40 clôturées. Les dix captures ont été approuvées puis comparées
avec succès. L’utilisateur a confirmé la validation globale le 2026-11-05 :
« tout est validé pour moi on peut commit ». T033 et T035 sont clôturées sur cette
acceptation manuelle déclarée et les preuves existantes, sans nouvelle campagne
native de l’agent ni affirmation d’une matrice exhaustive automatisée.
28 tests réussis, aucun ignoré ; fmt et Clippy vérifiés. Voir
validation/acceptance.md pour l’attribution et les limites des preuves.

## Essai autonome Aurora — hors périmètre de l’acceptation galerie

- [x] T041 Créer un panneau shader et une action interactive dans `milotic/apps/component-gallery/examples/aurora/`, avec contrôles et focus Milotic.
- [x] T042 Vérifier hors écran le rendu Vulkan, le clic/Entrée, pause/reprise et l’impulsion ; produire des candidats et documenter les limites dans `validation/aurora.md`.
- [ ] T043 Apprécier manuellement le rendu, la fluidité, Tab et le plein écran Wayland avant toute intégration aux composants.

- [x] T044 Aligner le feedback du bouton sur les tokens 120 ms / courbe standard et ajouter un champ Milotic ; vérifier la saisie accentuée et la fin du feedback hors écran.
- [x] T045 Ajouter le focus animé (feedback) et un panneau ouvrable (travel) dans Aurora ; reprendre le suivi de mouvement réduit et vérifier les transitions interrompues hors écran.

## Validation complémentaire — Button 002

- [X] T046 Vérifier l’extension Button de `specs/002-button-animations/` avec les parcours de galerie, les références existantes inchangées et le transport accessible isolé ; enregistrer les résultats dans `specs/001-component-gallery/validation/button-animations.md` sans assimiler les captures candidates à une approbation artistique ni les tests isolés à une recette du bureau.

## Suivi Button R2 — planification du 2026-11-06

La révision `specs/002-button-animations/plan.md` prévoit une diffusion depuis le relâchement souris et une nouvelle matrice de validation ; les preuves et coches antérieures restent historiques R1. Les nouvelles captures devront aller dans `target/button-motion-r2-candidates/`, sans remplacer les références approuvées. Le travail R2 sera détaillé au prochain passage tasks et ses résultats consignés dans `specs/002-button-animations/validation/r2/README.md`. Aucun contrôle R2 exécuté à ce stade.

Suivi R2 : les tâches actives sont désormais T034–T059 dans `specs/002-button-animations/tasks.md` ; T054 porte la mise à jour des preuves de galerie. Les anciennes coches ne valident pas R2.

Suivi après implémentation R2 (2026-11-06) : tâches techniques T034–T055 réalisées ; comparateur de galerie et dix SHA256 approuvés vérifiés, références intactes. Matrices R2 tiny-skia/wgpu dans `target/button-motion-r2-candidates/`, preuves dans `specs/002-button-animations/validation/r2/`. Approbation artistique et recette native restent ouvertes (T056–T059) ; aucun résultat historique requalifié en approbation R2.

## Réorganisation du dépôt — 2026-11-08

- [X] Regrouper la bibliothèque et la galerie sous `milotic/`, adapter le workspace,
  les chemins embarqués, les sorties candidates et la documentation active.
- [X] Documenter le projet `shell/` et la dépendance unidirectionnelle vers Milotic.
- [X] Vérifier metadata, fmt, Clippy, la suite complète de tests et les empreintes
  des références ; consigner les résultats dans `validation/reorganisation.md`.

## Intégration shell — 2026-11-09

- [X] Ajouter le package consommateur `milotic-shell` et une composition de
  démonstration via l’API publique Milotic, sans connexion au bureau.
- [X] Tester hors écran le clic, Entrée et la reconstruction de l’état avec
  `iced_test` ; consigner le résultat dans `validation/shell-integration.md`.

## Extension shell-bar — 2026-11-11

Le pont AccessKit Linux et ses tests de transport privé sont désormais partagés dans `milotic/crates/milotic-iced/src/accessibility/linux.rs`, sous feature `linux-accessibility`. La galerie le réexporte ; ses références visuelles restent inchangées. La suite workspace, fmt et Clippy passent après extraction. Les nouveaux scénarios de barre et leurs limites natives sont documentés dans `specs/003-shell-bar/validation/`. L’état historique « shell sans exécutable » décrit l’étape antérieure ; le shell dispose désormais d’un exécutable layer-shell. Aucune recette du bureau personnel exécutée.

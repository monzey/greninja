# Tasks: Première barre du shell Milotic

**Input** : [spec.md](spec.md), [plan.md](plan.md), [research.md](research.md), [data-model.md](data-model.md), [contracts/](contracts/), [quickstart.md](quickstart.md).
**Date** : 2026-11-10.
**Tests** : explicitement demandés par la spécification ; tests hors écran, transports factices et AT-SPI privé, complétés par une recette manuelle distincte.
**Organisation** : infrastructure commune, puis US1/P1, US2/P2 et US3/P3. Aucune tâche exécutée par cette génération.

## Format et conventions

Chaque tâche suit `- [ ] TNNN [P?] [USn?] description avec chemin`. Les chemins sont relatifs à la racine du dépôt. `[P]` indique un travail dans des fichiers distincts, seulement après les prérequis de sa phase ; il n’autorise pas à ignorer les dépendances explicites ci-dessous.

Utiliser devenv et les dépendances verrouillées ; respecter les modifications existantes. Ne pas ouvrir de fenêtre ni connecter les tests au bureau personnel. Les nouvelles versions de dépendances sont les choix du plan à vérifier, pas des compatibilités déjà prouvées.

Écrire les tests de chaque parcours avant sa logique, constater un échec pertinent, puis les faire passer ; une erreur de compilation liée à une API absente ne constitue pas seule un test fonctionnel probant. Toute tâche manuelle exige une session dédiée et un déclenchement explicite ; sinon la laisser non cochée avec sa limite consignée. La commande implement seule n’autorise pas à piloter le bureau personnel.

## Phase 1 : Setup

**But** : lever les prérequis de compilation sans fenêtre de bureau.

- [X] T001 Rendre utilisable l’environnement `devenv shell` sans modifier les préférences système, relever Rust/Cargo et les lockfiles dans `specs/003-shell-bar/validation/environment.md`, et documenter tout blocage d’accès au runtime/cache Nix ; n’ajuster `devenv.nix` que si une dépendance déclarative manque réellement.
- [X] T002 Ajouter dans `shell/Cargo.toml` les dépendances prévues `iced_layershell =0.19.1`, `chrono =0.4.45`, Tokio `=1.54.1` et serde_json avec les fonctionnalités nécessaires, mettre à jour volontairement `Cargo.lock`, puis vérifier sous devenv le graphe/MSRV et un chemin minimal Iced `=0.14.0` + Milotic + backend compilable ; consigner les commandes dans `specs/003-shell-bar/validation/checks.md` sans migrer Iced ni forker le backend en cas d’échec.
- [X] T003 Vérifier dans `shell/src/wayland.rs` par un adaptateur minimal compilé les API de la version verrouillée pour identifier les sorties, créer/retirer des surfaces ciblées, modifier la zone exclusive et le mode clavier ; consigner dans `specs/003-shell-bar/validation/checks.md` la distinction entre compilation des API et comportement réel non testé, et réviser `specs/003-shell-bar/plan.md` avant de poursuivre si ces capacités manquent.

**Porte** : T001–T003 doivent réussir avant la fondation. Aucune assertion de hotplug réel ou de focus effectif n’est déduite de la compilation.

## Phase 2 : Fondations communes

**But** : fournir l’état testable et les outils réutilisés par les trois parcours, sans y implémenter toute leur logique.

- [X] T004 Définir dans `shell/src/lib.rs` les types communs, événements et effets du réducteur sans connexion native à la construction ; porter les invariants de `specs/003-shell-bar/data-model.md` : ShellState « Un seul état confirmé partagé ; aucune persistance », Output « Autorité de présence : Wayland ; nom utilisé pour joindre Hyprland, pas un index de liste », BarSurface « Au plus une surface par sortie ; zone réservée égale à la hauteur ; aucun focus passif » ; prévoir les interfaces des adaptateurs et conserver le test existant `shell/tests/milotic_integration.rs`.
- [X] T005 [P] Créer dans `shell/tests/support/mod.rs` le support d’exécution isolée sans DISPLAY, WAYLAND_DISPLAY, HYPRLAND_INSTANCE_SIGNATURE ni bus de session personnel, les sorties/temps simulés et sockets temporaires ; fixer tiny-skia, polices devenv, viewport et échelle, avec bus privé uniquement pour les tests AT-SPI.
- [X] T006 [P] Extraire le pont Linux existant de `milotic/apps/component-gallery/src/accessibility.rs` vers `milotic/crates/milotic-iced/src/accessibility/linux.rs`, l’exposer depuis `milotic/crates/milotic-iced/src/accessibility.rs` par une feature optionnelle dans `milotic/crates/milotic-iced/Cargo.toml`, adapter la galerie et ses manifestes en conservant AccessKit `=0.25.2` et accesskit_unix `=0.24.1`, puis exécuter ses tests sémantiques/AT-SPI existants ; n’introduire aucun type Hyprland ou Layer Shell dans ce pont.

**Porte** : fondations et non-régression galerie vérifiées. T005 et T006 peuvent avancer ensemble après T004, sans mutation simultanée des manifestes par T002.

## Phase 3 : US1 — Afficher et arrêter la barre (P1, MVP)

**But** : un exécutable volontaire, barre supérieure et horloge, réservation/restitution de l’espace sans vol de focus.
**Test indépendant** : horloge et cycle simulés hors écran ; lancement et arrêt manuels à un puis deux écrans statiques, application gardant le focus. Ce MVP ne dépend pas des espaces de travail de US2.

### Tests à écrire avant la logique

- [X] T007 [P] [US1] Écrire dans `shell/tests/cli.rs` les tests du contrat `specs/003-shell-bar/contracts/shell-cli.md` pour aide/version, arguments invalides, absence d’affichage, lancement sans IPC restant non fatal, quit/signaux et nettoyage, codes 0/1/2/3, socket locale v1 bornée à 4096 octets et 2 secondes, permissions 0700/0600, refus de symlinks/propriétaire incorrect et gestion d’instance active/socket périmée sans démarrer une autre instance.
- [X] T008 [P] [US1] Écrire dans `shell/tests/clock.rs` les tests de HH:MM local 24 heures, frontière de minute, retour arrière, fuseau et reprise simulés, publication inchangée pendant une même minute ; vérifier l’invariant ClockState « Valeur partagée entre surfaces ; changement d’heure autorisé dans les deux sens ».
- [X] T009 [P] [US1] Écrire dans `shell/tests/session_state.rs` les tests de démarrage avec zéro/une/deux sorties statiques, création unique, hauteur/zone exclusive et fermeture simulées, erreur d’affichage distincte de l’IPC absent, modes clavier None au lancement et aux actualisations ; utiliser uniquement les traces d’effets et ne pas les présenter comme preuve Wayland.

### Implémentation et intégration

- [X] T010 [US1] Implémenter dans `shell/src/lib.rs` les transitions initiales Output/BarSurface et arrêt de US1 : identité stable, états Pending/Ready/Closing, surfaces indépendantes de l’IPC, diagnostics d’affichage, fermeture et restitution demandée pour toutes les surfaces sans écriture persistante.
- [X] T011 [P] [US1] Implémenter dans `shell/src/clock.rs` la source de temps injectable et l’adaptateur chrono local, échantillonné chaque seconde et recalculé après reprise ; publier uniquement les changements de HH:MM en conservant l’invariant ClockState testé par T008.
- [X] T012 [P] [US1] Implémenter dans `shell/src/control.rs` le serveur/client Unix de contrôle, validation v1, limites et droits testés par T007, quit avec attente de fermeture, refus d’une seconde instance et nettoyage prudent des sockets périmées ; réserver la commande focus de US2 sans la déclarer déjà fonctionnelle.
- [X] T013 [US1] Implémenter dans `shell/src/wayland.rs` les sorties initiales et surfaces Top ancrées haut/gauche/droite, largeur confiée au compositeur, hauteur calculée et zone exclusive positive correspondante, marges nulles, clavier None, gestion d’échec et destruction ; ne pas utiliser de fenêtre ordinaire comme repli ni toucher aux autres barres.
- [X] T014 [US1] Composer dans `shell/src/bar.rs` la surface compacte Milotic avec heure protégée à droite et zone de navigation encore indisponible, à partir des chemins existants de `specs/003-shell-bar/contracts/bar-ui.md`, mouvement réduit et aucune valeur artistique hors tokens ; calculer la hauteur depuis les contrôles et espacements réels.
- [X] T015 [US1] Ajouter `shell/src/main.rs` et relier CLI, état, horloge, contrôle et surfaces en tâches/subscriptions non bloquantes, traiter SIGINT/SIGTERM et quit avec nettoyage des adaptateurs/socket ; vérifier aide/version sans initialiser le backend, affichage absent fatal et IPC absent dégradé selon `specs/003-shell-bar/contracts/shell-cli.md`.
- [X] T016 [US1] Raccorder dans `shell/src/bar.rs` et `shell/src/main.rs` le pont Linux partagé avec racine nommée par écran, heure et statut textuels sans annonce d’alerte à chaque tick ; étendre dans `milotic/crates/milotic-iced/src/accessibility/linux.rs` le test AT-SPI privé existant pour vérifier le nom de surface et le texte de l’horloge ; conserver la vérification du cycle de fermeture dans `shell/tests/session_state.rs`.
- [X] T017 [US1] Exécuter sous devenv les tests US1 et `shell/tests/milotic_integration.rs`, vérifier le rendu initial hors écran dans `shell/tests/bar_visual.rs` et consigner commandes, résultats et limites dans `specs/003-shell-bar/validation/headless.md` ; corriger tout échec avant de déclarer le MVP automatisé validé.
- [ ] T018 [US1] Sur déclenchement explicite dans une session Hyprland dédiée, vérifier lancement <3 s, arrêt <2 s, réservation/libération avec fenêtre maximisée, horloge locale et focus conservé sur un puis deux écrans statiques, heure/fuseau/veille et configuration inchangée ; consigner les résultats réels ou les cas non exécutés dans `specs/003-shell-bar/validation/manual-wayland.md` (FR-001/002/003/008/012, SC-001/007).

**Checkpoint** : MVP logiciel après T017 ; acceptation réelle de US1 seulement après T018. Ne pas cocher T018 sur la seule base des tests hors écran.

## Phase 4 : US2 — Consulter et changer d’espace (P2)

**But** : espaces propres à chaque écran, état actif confirmé, activation par clic/clavier et technologies d’assistance.
**Test indépendant** : snapshots et sockets factices pour liste/tri/confirmation et navigation hors écran ; recette réelle pour changement d’espace et engagement/restitution du clavier.

### Tests à écrire avant la logique

- [X] T019 [P] [US2] Écrire dans `shell/tests/ipc.rs` les tests du contrat `specs/003-shell-bar/contracts/hyprland-adapter.md` : snapshots monitors/workspaces cohérents, abonnement avant lecture, événement pendant lecture, parsing fragmenté, noms avec virgules/sauts de ligne, filtrage spécial, doublons/identifiants invalides et champ de sortie obligatoire absent refusant le snapshot, association manquante sur un écran ne bloquant pas les autres, cible disparue, refus et acquittement sans activation optimiste ; utiliser uniquement des sockets factices.
- [X] T020 [P] [US2] Écrire dans `shell/tests/bar_interactions.rs` les parcours `iced_test` à deux écrans simulés : tri par numéro puis adresse nommée, indice textuel actif, clic/Entrée/Espace, Tab/Maj+Tab/Échap, maintien du focus lors d’actualisations, nom long complet et défilement vers un contrôle focalisé sans masquer l’heure ; confirmer le refus d’action sur cible périmée.
- [X] T021 [P] [US2] Écrire dans `shell/tests/control_focus.rs` les tests v1 de focus --output, sortie/instance absente, navigation indisponible, attente de confirmation native plutôt que simple réception, expiration interne du focus à 1 seconde avec retour None et réception de focus-failed avant l’expiration du transport à 2 secondes, confirmation tardive ne réengageant pas le clavier, unicité de l’engagement et arrêt pendant une demande.
- [X] T022 [P] [US2] Écrire dans `shell/tests/accessibility.rs` les tests AT-SPI privés pour racines distinctes, noms complets, rôles, actif/disabled, actions Click/Focus routées à la bonne surface et ancienne génération rejetée ; vérifier qu’une action Focus demande aussi l’engagement natif et qu’un Click seul ne maintient pas une capture clavier.

### Implémentation et intégration

- [X] T023 [US2] Implémenter dans `shell/src/lib.rs` Workspace, Snapshot, ConnectionState et PendingActivation avec les invariants « Identité unique dans un snapshot ; espaces spéciaux filtrés ; nom non utilisé pour générer une commande », « Publication cohérente après lecture réussie des espaces et moniteurs ; pas de fusion partielle sur erreur », « Actions autorisées uniquement en Ready et pour une sortie associée ; horloge indépendante » et « Une commande en vol à la fois ; aucune activation optimiste ; abandon si périmée » ; accepter uniquement la confirmation de génération courante, signaler après 1 seconde sans confirmation et resynchroniser.
- [X] T024 [US2] Implémenter dans `shell/src/hyprland.rs` les requêtes JSON monitors/workspaces, flux d’invalidation et activation par identité confirmée (numéro ou adresse nommée), avec encodage adapté au protocole, jointure par nom de sortie avec indisponibilité limitée aux écrans non associés, distinction du champ de sortie obligatoire absent invalidant le snapshot entier, et aucune interpolation de libellé ; enregistrer les fixtures du schéma de référence dans `shell/tests/fixtures/hyprland/` et leur provenance dans `specs/003-shell-bar/validation/environment.md`, sans interroger le bureau personnel ; sérialiser les requêtes, regrouper les événements sur 50 ms maximum, fermer chaque connexion ponctuelle, borner requête à 500 ms, réponse à 1 Mio et ligne événementielle à 64 Kio.
- [X] T025 [US2] Étendre `shell/src/bar.rs` avec boutons Milotic triés par écran, indicateur textuel « actif » distinct de pressed, rangée défilante, troncature avec nom complet accessible, infobulle au survol et libellé complet au focus clavier, horloge de largeur stable ; préserver les rôles/tokens de `specs/003-shell-bar/contracts/bar-ui.md` et désactiver les actions hors Ready.
- [X] T026 [US2] Implémenter KeyboardSession dans `shell/src/lib.rs` et le chemin de focus dans `shell/src/control.rs` et `shell/src/wayland.rs` : « Zéro ou une surface engagée ; demande native ne vaut pas focus obtenu », engagement volontaire Exclusive, focus du contrôle après confirmation, Tab/Maj+Tab et activation via opérations Milotic, Échap/perte de focus vers None avec annulation de pressed, échéance interne de 1 seconde produisant focus-failed avant les 2 secondes du transport et confirmations tardives ignorées sans réengagement, sans binding installé ni capture passive.
- [X] T027 [US2] Étendre `milotic/crates/milotic-iced/src/accessibility/linux.rs` avec les nœuds sémantiques nécessaires aux deux consommateurs et raccorder `shell/src/bar.rs` : AccessibleSurface « Identités distinctes entre surfaces ; nœuds supprimés avec leur surface ; actions périmées rejetées », nom complet, état actif/indisponible, horloge et statut ; router Click/Focus vers les événements de surface sans types Hyprland dans Milotic, synchroniser focus natif/accessibilité et conserver des rectangles relatifs à la surface.
- [X] T028 [US2] Relier dans `shell/src/main.rs` le client Hyprland, snapshots et effets d’activation, les demandes de contrôle/AT-SPI et événements clavier ; conserver une UI réactive, des espaces associés à leur écran et aucune modification locale de l’actif avant confirmation.
- [X] T029 [US2] Exécuter sous devenv les tests IPC, contrôle, interactions, AT-SPI privé et non-régression galerie, compléter `specs/003-shell-bar/validation/headless.md` et `specs/003-shell-bar/validation/accessibility.md` avec résultats et limites, sans confondre le transport privé et une lecture d’écran réelle.
- [ ] T030 [US2] Sur déclenchement explicite dans une session dédiée, réaliser 10 changements depuis la barre et 10 externes avec état confirmé <1 s, activation clavier et sortie Échap sur chaque écran, absence de vol de focus et lecture d’écran réelle des noms/états/actions ; consigner délais, versions, refus/cibles disparues et limites dans `specs/003-shell-bar/validation/manual-wayland.md` et `specs/003-shell-bar/validation/accessibility.md` (FR-004/005/008/009, SC-002/005).

**Checkpoint** : navigation automatisée validée après T029 ; la conformité clavier native/lecteur d’écran requiert T030 et ne bénéficie pas du report de la galerie.

## Phase 5 : US3 — Supporter les changements de session (P3)

**But** : aucune surface orpheline, état dégradé compréhensible et reprise automatique après changement d’écrans ou panne IPC.
**Test indépendant** : traces de sorties et transport factice avec temps contrôlé ; recette dédiée pour hotplug et interruption réelle isolée.

### Tests à écrire avant la logique

- [X] T031 [P] [US3] Compléter `shell/tests/session_state.rs` pour retrait/retour, absence de toute sortie, changement d’échelle, surface créée tardivement après retrait, nettoyage idempotent, annulation du focus et des activations ciblées ; vérifier que Wayland reste l’autorité de présence quand Hyprland est absent.
- [X] T032 [P] [US3] Ajouter dans `shell/tests/ipc_recovery.rs` les scénarios EOF, flux silencieux/requête bloquée, timeouts, réponse/ligne excessive, file de notifications pleine à 256 éléments puis saturée à la 257e avec consommateur suspendu, indicateur de resynchronisation hors file non perdu, événements inconnus/rafales, reconnexion et ancienne génération ; simuler les délais et vérifier horloge indépendante, invalidation sans snapshot partiel et reprise seulement après abonnement et snapshot valides.
- [X] T033 [P] [US3] Étendre dans `milotic/crates/milotic-iced/src/accessibility/linux.rs` le test de transport AT-SPI privé existant avec les vérifications de retrait/recréation d’arbre par sortie, racines sans collisions, état indisponible et reprise, focus natif perdu et rejet d’actions visant d’anciens nœuds.

### Implémentation et intégration

- [X] T034 [US3] Étendre `shell/src/lib.rs` et `shell/src/wayland.rs` pour réconcilier ajout/retrait/échelle des sorties, nettoyer surfaces/arbre/focus/commandes ciblées, gérer zéro sortie et fermer une création tardive devenue sans cible ; préserver l’invariant « Au plus une surface par sortie ; zone réservée égale à la hauteur ; aucun focus passif » et recalculer hauteur/réservation après changement d’échelle.
- [X] T035 [US3] Implémenter dans `shell/src/hyprland.rs` et `shell/src/lib.rs` la reprise : EOF immédiat, santé toutes les 2 secondes sans requête concurrente, temporisation 500 ms, tentative de reconnexion espacée d’au moins 1 seconde, génération invalidée à la perte, file bornée à 256 notifications sans charges utiles, vidage à la 257e avec indicateur de resynchronisation complète conservé hors file et lecture en cours invalidée, réponse ancienne ignorée et Ready seulement après flux/snapshot valides ; ne jamais faire dépendre les surfaces et l’heure de l’IPC.
- [X] T036 [US3] Adapter `shell/src/bar.rs` à « Espaces indisponibles », diagnostics textuels et accessibles, désactivation des actions dépendantes, heure continue et reprise sans faux état actif ; perte de contrôle focalisé vers voisin disponible ou libération du clavier si aucun contrôle ne reste.
- [X] T037 [US3] Relier dans `shell/src/main.rs`, `shell/src/control.rs` et `milotic/crates/milotic-iced/src/accessibility/linux.rs` la suppression/recréation d’arbre et les réponses de focus lors du retrait d’écran ou d’une panne, annuler les demandes périmées et garantir l’absence de réengagement passif au retour.
- [X] T038 [US3] Exécuter les scénarios de cycle/transport/accessibilité de US3 et les parcours US1/US2 sous devenv ; consigner temps simulés, limites des traces et résultats dans `specs/003-shell-bar/validation/headless.md` et `specs/003-shell-bar/validation/accessibility.md`.
- [ ] T039 [US3] Sur déclenchement explicite dans une session dédiée, effectuer 10 cycles d’ajout/retrait du second écran avec stabilisation <3 s, puis une interruption IPC isolée de 30 secondes démarrée entre les secondes 40 et 45 d’une minute avec indisponibilité <3 s et reprise <5 s, changement effectif de HH:MM pendant la panne avec heure/secondes de début et fin consignées (rejouer si la frontière n’a pas été traversée), absence de doublon/focus volé et retrait/reprise lisibles au lecteur d’écran ; consigner dispositif, mesures, configurations inchangées et cas non exécutés dans `specs/003-shell-bar/validation/manual-wayland.md` (FR-006/007/009, SC-003/004/005/007).

**Checkpoint** : reprise simulée après T038 ; T039 apporte la preuve d’intégration réelle, sans reconfigurer le compositeur personnel pour provoquer une panne.

## Phase 6 : Finition et contrôles transversaux

**But** : consolider les preuves sans transformer un contrôle non exécuté en résultat acquis.

- [X] T040 Étendre `shell/tests/bar_visual.rs` à la matrice largeur logique 640/1920 × échelle 1/2, tiny-skia/polices devenv/heure figés, états normal/actif/focus/indisponible/débordement et mouvement réduit ; exécuter les vérifications de lisibilité et contraste ≥4,5:1 pour texte et ≥3:1 pour focus/éléments nécessaires, produire uniquement des candidats sous `target/visual-candidates/shell-bar/` et consigner les résultats dans `specs/003-shell-bar/validation/headless.md` (FR-010, SC-006).
- [X] T041 Revoir les candidats et la composition de `shell/src/bar.rs` contre les sources de brand-director et `tokens/brand.tokens.json`, consigner rôle/chemin/alias et écarts dans `specs/003-shell-bar/validation/design-decisions.md`, résoudre tout rôle manquant via brand-director avant intégration et distinguer cette revue d’une approbation utilisateur des captures ; aucune référence de galerie remplacée automatiquement.
- [X] T042 Exécuter depuis devenv `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings` et `cargo test --workspace --locked`, corriger les régressions dans `shell/` et les consommateurs du pont partagé puis enregistrer commandes et résultats dans `specs/003-shell-bar/validation/checks.md`.
- [X] T043 Mettre à jour `shell/README.md`, `specs/003-shell-bar/quickstart.md` et `specs/003-shell-bar/validation/environment.md` avec commandes effectivement disponibles, versions/lockfiles utilisés, limites d’accessibilité et distinction automatisation/recette ; synchroniser `specs/003-shell-bar/plan.md` si la réalisation a modifié la stratégie de validation.
- [X] T044 Vérifier la couverture finale FR-001 à FR-013 et SC-001 à SC-007 dans `specs/003-shell-bar/validation/checks.md`, la dépendance unidirectionnelle dans `Cargo.toml` et `shell/Cargo.toml`, l’absence des fonctions exclues et de configuration/autostart modifiés ; rattacher chaque résultat à une preuve exécutée et laisser toute recette manquante non cochée dans `specs/003-shell-bar/tasks.md` sans déclarer l’acceptation complète.

## Dépendances et ordre d’exécution

```text
T001 → T002 → T003 → T004 → (T005 || T006)
     → US1 automatisée T007–T017 → US2 automatisée T019–T029
     → US3 automatisée T031–T038 → finition T040–T044

Recettes distinctes :
T017 → T018
T029 → T030
T038 → T039
T018 + T030 + T039 + T040–T044 → acceptation complète
```

- US1 utilise seulement les fondations ; elle livre un incrément horloge autonome sans attendre les espaces.
- US2 réutilise les surfaces et le lancement de US1 ; ses scénarios IPC/interactions se testent néanmoins indépendamment avec fixtures. US3 réutilise les adaptateurs de US1/US2 ; elle ne les recrée pas.
- Les tâches manuelles ne bloquent pas le développement hors écran des parcours suivants ; elles bloquent leurs déclarations d’acceptation réelle. T044 reste une revue de preuves et ne permet pas de cocher les recettes absentes.
- Dans US1 : T007/T008/T009 avant leur implémentation ; après T010, T011 et T012 peuvent avancer ensemble ; T013/T014 avant T015, puis T016/T017. T006 précède T016.
- Dans US2 : T019–T022 avant la logique ; T023 puis T024–T027, séquentiellement pour éviter les fichiers partagés ; T028 intègre, T029 vérifie.
- Dans US3 : T031–T033 avant T034–T037 ; mutations séquentielles des fichiers partagés, puis T038.
- T040 précède T041 ; T042 porte sur le code final après les corrections de revue, T043 après les résultats disponibles, T044 en dernier. Une correction de code tardive exige de rejouer les contrôles affectés.

## Exemples de parallélisation

Ces exemples décrivent des possibilités d’exécution, pas des agents lancés ni une obligation de déléguer.

- **US1** : T007 `shell/tests/cli.rs`, T008 `shell/tests/clock.rs`, T009 `shell/tests/session_state.rs` en parallèle après les fondations ; ensuite T011 `shell/src/clock.rs` et T012 `shell/src/control.rs` après T010.
- **US2** : T019 `shell/tests/ipc.rs`, T020 `shell/tests/bar_interactions.rs`, T021 `shell/tests/control_focus.rs` et T022 `shell/tests/accessibility.rs` en parallèle après US1 automatisée. Ne pas paralléliser les implémentations qui touchent `shell/src/lib.rs` ou `shell/src/bar.rs`.
- **US3** : T031 `shell/tests/session_state.rs`, T032 `shell/tests/ipc_recovery.rs` et T033 `shell/tests/accessibility_lifecycle.rs` en parallèle après US2 automatisée. T034–T037 restent séquentielles à cause des fichiers partagés.

## Traçabilité

| Exigences / résultats | Tâches principales |
|---|---|
| FR-001, FR-012 ; SC-001, SC-007 | T007, T010, T012, T013, T015, T018, T044 |
| FR-002, FR-006 ; SC-001, SC-003 | T003, T009, T013, T018, T031, T034, T039 |
| FR-003 | T008, T011, T017, T018, T039 |
| FR-004, FR-005 ; SC-002 | T019, T020, T023, T024, T025, T028, T029, T030 |
| FR-007 ; SC-004 | T032, T035, T036, T038, T039 |
| FR-008 ; SC-005 | T009, T018, T020, T021, T026, T030, T034, T037, T039 |
| FR-009 ; SC-005 | T006, T016, T022, T027, T029, T030, T033, T037, T039 |
| FR-010 ; SC-006 | T014, T025, T034, T040, T041 |
| FR-011, FR-013 | T004, T006, T024, T027, T042, T044 |

## Stratégie de livraison

1. Vérifier devenv, compilation et capacités du backend ; en cas d’échec, réviser le plan plutôt que poursuivre sur une supposition.
2. Livrer le MVP US1 après ses tests ; ne pas l’annoncer validé sous Wayland tant que T018 n’a pas été exécutée.
3. Ajouter US2, puis US3, en maintenant les tests des incréments précédents et de la galerie.
4. Consolider matrice visuelle, revue artistique, fmt/Clippy/tests et documentation. Conserver distincts les candidats visuels et références approuvées.
5. Déclarer la fonctionnalité complètement acceptée uniquement avec les preuves réelles requises, notamment lecteur d’écran et focus natif ; aucun report constitutionnel implicite.

## Statut de génération

44 tâches : 3 setup, 3 fondations, 12 US1, 12 US2, 9 US3 et 5 transversales. Les marqueurs ci-dessus reflètent uniquement les travaux et contrôles exécutés ; les recettes réelles T018/T030/T039 restent distinctes. Aucun hook avant/après tasks enregistré en l’absence de `.specify/extensions.yml`.

## Environnement VM dédié — 2026-11-11

Le pilote `shell/tests/vm/default.nix` décrit une VM NixOS jetable, Nixpkgs fixé
par devenv.lock, Hyprland et GPU virtio. Voir `shell/tests/vm/README.md`. Aucun
profil Bonsly importé ; contrôle uniquement des périphériques virtuels invités.
Le partage de target est en lecture seule. KVM absent ici : le mode TCG ne
fournit pas une mesure représentative des seuils de performance natifs. Le
test de démarrage de cette VM reste distinct de la recette complète et ne
suffit pas à cocher T018/T030/T039. Les résultats réellement obtenus sont
consignés dans validation/manual-wayland.md.

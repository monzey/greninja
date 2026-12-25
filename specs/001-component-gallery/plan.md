# Implementation Plan: Première Component Gallery de Milotic

**Branch**: `master` (branche Git réelle ; `001-component-gallery` est l'identifiant retourné par setup-plan) | **Date**: 2026-11-04 | **Spec**: [spec.md](spec.md)

**Input**: `specs/001-component-gallery/spec.md`, alignée sur la constitution 2.0.0.

**Status**: Phases 0 et 1 terminées ; implémentation disponible. Les preuves et contrôles restant ouverts sont décrits dans validation/acceptance.md.

## Summary

Construire une application native Linux en fenêtre ordinaire pour les cinq composants, avec comparaison de deux exemples, inspection des références, sélection au clavier des candidats de surface/contour/espacement/typographie par exemple, essais artistiques de session et mouvement rejouable. Un workspace Cargo contient une bibliothèque d'adaptation Iced et son application de galerie. Les adaptateurs complètent focus, clavier et désactivation des widgets ; l'éditeur Text Input reste celui d'Iced. Les tokens existants sont consommés en lecture seule.

Le blocage précédent est levé au niveau de la conception par le report explicite des lecteurs d'écran. Le clavier, le focus visible et les vérifications visuelles restent obligatoires et font partie du travail planifié.

## Technical Context

**Language/Version**: Rust canal stable fourni par Nix/devenv, compatible avec le MSRV Iced 1.88 minimum et les dépendances résolues ; version effective verrouillée et enregistrée au premier build. Aucun nightly.

**Primary Dependencies**: Iced 0.14.0 (advanced, Tokio, Wayland, wgpu, sysinfo), serde/serde_json 1.x pour la lecture locale des tokens ; ashpd 0.13.13 avec Settings et backend Tokio. Versions transitives exactes dans Cargo.lock ; aucune dépendance Git ni fork. Pas de crate d'animation additionnelle.

**Storage**: Mémoire uniquement pour les essais et valeurs ; JSON de marque embarqué en lecture seule ; preuves de recette sous le dossier de fonctionnalité. Ni réseau applicatif ni base de données.

**Testing**: cargo test, fmt et clippy ; tests d’événements/opérations de widgets, logique des tokens/courbes et tests de session ; E2E `iced_test =0.14.0` hors écran et captures tiny-skia reproductibles. Les PNG approuvés vivent dans `milotic/apps/component-gallery/tests/visual/` ; candidats et rendus actuels sous `target/visual-candidates/`. Une courte recette manuelle complète Linux/Wayland et portail. Aucun pilotage automatique du bureau personnel sans demande explicite. Lecteurs d'écran et arbre accessible exclus de cette version.

**Target Platform**: Linux/Wayland, Hyprland comme environnement de référence pour la recette ; aucune dépendance Hyprland ou Layer Shell. GPU hôte utilisé via l'environnement Nix approprié ; autres plateformes non validées.

**Project Type**: Bibliothèque et application de bureau dans un workspace Cargo.

**Performance Goals**: Mise à jour fonctionnelle dès l'événement, aucune attente d'animation ; dix inversions rapides sans perte d'action ; aucune demande de redraw d'animation au repos. Mesurer le rendu sur la machine réelle ; aucune fréquence garantie non testée.

**Constraints**: FR-001 à FR-013, références de marque et constitution 2.0.0 ; aucune adoption automatique des candidats ; focus remis en vue à 200 % ; préférence système prioritaire, réduction effective si système Reduce ou Unknown ou réduction locale activée ; état inconnu signalé.

**Scale/Scope**: Cinq composants, deux exemples comparables par vue, trois durées et deux courbes existantes ; un seul utilisateur local, sans historique persistant ni création de tokens.

## Constitution Check

Contrôle avant phase 0 : PASS pour le périmètre révisé. Contrôle après phase 1 : PASS de conception, sans dérogation supplémentaire. Il ne vaut pas preuve de livraison.

| Principe / contrainte | Avant recherche | Après conception et preuve attendue |
| --- | --- | --- |
| I — Autorité visuelle | Sources identifiées | PASS : références dans spec.md ; candidats nommés expérimentaux, revue contre les sources. |
| II — Contrats indépendants | Spécification portable | PASS : contracts/gallery.md portable ; détails Rust/Iced isolés dans iced-adaptation.md. |
| III — Composition | Deux membres Cargo justifiés | PASS : widgets natifs et adaptateurs limités aux capacités manquantes ; aucune abstraction multiplateforme anticipée. |
| IV — Tokens et décisions | Sources inchangées | PASS : lecture embarquée, alias résolus, décisions ouvertes suivies et jamais adoptées par la galerie. |
| V — Validation accessible applicable | Report constitutionnel vérifié | PASS : clavier complet, focus, contrastes selon les seuils de spec.md, échelle, mouvement réduit prévus avec scénarios ; aucune déclaration de lecteur d'écran. |
| Rust stable, Iced, Cargo, Nix/devenv | Contraintes conservées | PASS : dépendances publiées et verrouillage prévus ; versions réelles à joindre aux preuves. |
| Linux/Wayland et indépendance shell | Cible claire | PASS : fenêtre ordinaire ; recette sous Hyprland sans API Hyprland. |

Les choix artistiques ouverts de la spécification restent ouverts ; aucune valeur nouvelle n'est introduite par le plan. Un écart artistique empêchant la validation d'un composant devra être résolu avant de le déclarer terminé, sans empêcher la construction du laboratoire expérimental.

## Project Structure

### Documentation (this feature)

```text
specs/001-component-gallery/
├── spec.md
├── checklists/requirements.md
├── plan.md
├── research.md
├── data-model.md
├── contracts/
│   ├── gallery.md
│   └── iced-adaptation.md
└── quickstart.md
```

`tasks.md` suit la progression ; validation/ contient les preuves et limites de recette.

### Source Code (repository root)

Structure implémentée (voir le dépôt pour les tests supplémentaires) :

```text
Cargo.toml
Cargo.lock
devenv.nix
devenv.yaml
devenv.lock
milotic/crates/milotic-iced/
├── Cargo.toml
├── src/
│   ├── lib.rs
│   ├── tokens.rs
│   ├── motion.rs
│   ├── focus.rs
│   └── components/          # button, text_input, switch, slider, panel
└── tests/                   # conversions et événements/opérations de widgets
milotic/apps/component-gallery/
├── Cargo.toml
├── src/
│   ├── main.rs              # lancement de la fenêtre et subscriptions réelles
│   ├── lib.rs
│   ├── gallery.rs           # état, update et vue partagés avec les tests
│   ├── fonts.rs             # chargement partagé des polices
│   ├── catalogue.rs
│   ├── session.rs
│   └── settings.rs          # portail et préférences de mouvement
└── tests/                   # session, gallery_e2e.rs, gallery_visual.rs, support/ et visual/
tokens/brand.tokens.json    # Source existante, inchangée
```

**Structure Decision**: La bibliothèque porte seulement l'adaptation des cinq composants et leurs capacités communes. L'application porte catalogue, comparaison, essais et portail système. Les tests unitaires peuvent rester dans les modules ; seuls les tests traversant l'API publique nécessitent tests/. Pas de serveur, générateur, plugin ni troisième crate.

## Complexity Tracking

Aucune violation constitutionnelle ni dérogation. Les adaptateurs de focus, l'évaluation des courbes et la lecture des alias répondent à des exigences concrètes ; réutiliser tout mécanisme Iced suffisant avant d'ajouter un comportement.

## Séquence de réalisation à décliner en tâches

1. Déclarer le workspace et devenv, résoudre/verrouiller dépendances et polices, ouvrir une fenêtre Wayland ordinaire.
2. Lire/valider les tokens ; poser le focus commun et une preuve clavier minimale intégrant un champ natif et un bouton adapté, disabled et remise en vue inclus.
3. Compléter les cinq composants et leurs tests de comportement ; construire catalogue et comparaison avec références visibles et essais réinitialisables.
4. Appliquer profils de mouvement exacts et préférence système ; tester interruption et absence d'animation au repos.
5. Exécuter la recette de quickstart.md, traiter les écarts et joindre les preuves réelles par état et candidat. Ne pas déclarer terminé un composant avec écart applicable non résolu.

Hooks before_plan/after_plan : aucun, fichier `.specify/extensions.yml` absent aux contrôles.

## Révision de validation — 2026-11-05

L’intégration de tests ne modifie ni les exigences produit ni la constitution.
`iced_test` et `png` sont uniquement des dépendances de développement verrouillées.
`Gallery` est partagée par le binaire et les tests, sans duplication de vue.
Les widgets adaptés exposent leur conteneur identifié et leur texte aux opérations
Iced pour permettre des sélecteurs fiables, tout en excluant le focus disabled.

Les E2E utilisent Emulator/Mode::Zen et exécutent les tâches de focus réelles.
Le support de test relaie les événements bruts comme listen_with : iced_test 0.14
ne les diffuse pas aux subscriptions d’événements. Les subscriptions système sont
absentes du programme de test. La saisie est rejouée caractère par caractère pour
reconstruire l’éditeur entre les messages ; l’émulateur 0.14 les batcherait sinon.

Les captures sont initialement des candidats, jamais des références approuvées par
le générateur. Le test de comparaison échoue sur toute référence manquante ou tout
écart. Les résultats hors écran restent distincts de la recette réelle et du report
des lecteurs d’écran. Les tentatives de matrice native interrompues ne sont pas des
preuves validées ; leurs fichiers sont écartés sous target/validation/rejected-native/.

## Essai isolé de shader interactif — 2026-11-05

L’exemple `aurora` ajoute un panneau animé et un bouton adapté Milotic,
sans modifier la galerie. Sa validation GPU est distincte des références
tiny-skia : Vulkan hors écran et Simulator iced_test/wgpu, polices devenv,
viewport et échelle fixes, captures candidates sous `target/aurora-candidates/`.
Les tests résident dans `milotic/apps/component-gallery/tests/support/aurora.rs`
et sont compilés par la cible exemple. Voir `validation/aurora.md`.

L’essai est étendu au focus du champ (feedback 120 ms) et à un panneau
dépliable (travel 240 ms), avec la Transition existante. La réduction du mouvement
est suivie par la subscription portail existante ; elle prime sur Reprendre.
Les tests injectent des préférences et des instants, sans appeler le portail.

## Validation complémentaire du Button — fonctionnalité 002

L’extension `specs/002-button-animations/` ajoute au Button réutilisable le halo local et un feedback centré par défaut, avec temps de test contrôlé, réduction et arrêt des demandes d’images. Les autres composants ne reçoivent pas ces effets. Les captures supplémentaires sont des candidats sous target/button-motion-candidates ; les références existantes et leur comparateur restent inchangés et passent.

La galerie native Linux raccorde les sémantiques Button à un pont AccessKit/AT-SPI. Les tests ordinaires ne démarrent pas ce pont ; un test dédié utilise un bus isolé, un runtime privé et des réglages en mémoire. Cette couverture partielle des boutons ne constitue pas une validation lecteur d’écran de toute la galerie. Les preuves 002 distinguent transport isolé, approbation artistique et recette Wayland/portail réelle toujours non exécutée. Voir validation/button-animations.md.

## Suivi Button R2 — planification du 2026-11-06

La révision `specs/002-button-animations/plan.md` prévoit une diffusion depuis le relâchement souris et une nouvelle matrice de validation ; les preuves et coches antérieures restent historiques R1. Les nouvelles captures devront aller dans `target/button-motion-r2-candidates/`, sans remplacer les références approuvées. Le travail R2 sera détaillé au prochain passage tasks et ses résultats consignés dans `specs/002-button-animations/validation/r2/README.md`. Aucun contrôle R2 exécuté à ce stade.

Suivi après implémentation R2 (2026-11-06) : tâches techniques T034–T055 réalisées ; comparateur de galerie et dix SHA256 approuvés vérifiés, références intactes. Matrices R2 tiny-skia/wgpu dans `target/button-motion-r2-candidates/`, preuves dans `specs/002-button-animations/validation/r2/`. Approbation artistique et recette native restent ouvertes (T056–T059) ; aucun résultat historique requalifié en approbation R2.

## Réorganisation du dépôt — 2026-11-08

Le design system et sa galerie vivent désormais sous `milotic/`. Le projet
consommateur est réservé sous `shell/`, sans exécutable à ce stade. Le workspace,
le lockfile, devenv et les sources de marque restent communs à la racine.
La stratégie de validation hors écran reste inchangée ; les captures candidates
restent sous `target/` à la racine. Les documents sous `history/` conservent
les chemins historiques. Voir `validation/reorganisation.md` pour les contrôles.

## Intégration consommatrice — 2026-11-09

Le package `milotic-shell` sous `shell/` consomme l’API publique de `milotic-iced`.
Une composition de démonstration vérifie le chargement des tokens, Button et Panel,
les messages souris/clavier et la reconstruction conditionnelle de la vue.
Le test `shell/tests/milotic_integration.rs` utilise Simulator, tiny-skia, les polices
de devenv et un viewport 640 × 240 dans un processus isolé du bureau. Il complète
les tests de composants et de galerie sans remplacer leur validation visuelle.
Aucun protocole layer-shell ou Hyprland n’est exercé.

## Extension shell-bar — 2026-11-11

Le pont AccessKit Linux et ses tests de transport privé sont désormais partagés dans `milotic/crates/milotic-iced/src/accessibility/linux.rs`, sous feature `linux-accessibility`. La galerie le réexporte ; ses références visuelles restent inchangées. La suite workspace, fmt et Clippy passent après extraction. Les nouveaux scénarios de barre et leurs limites natives sont documentés dans `specs/003-shell-bar/validation/`. L’état historique « shell sans exécutable » décrit l’étape antérieure ; le shell dispose désormais d’un exécutable layer-shell. Aucune recette du bureau personnel exécutée.

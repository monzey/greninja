# Implementation Plan: Première barre du shell Milotic

**Branch**: Git réel `master` ; identifiant de fonctionnalité renvoyé par setup-plan : `003-shell-bar`.
**Date**: 2026-11-09 | **Spec**: [spec.md](spec.md)
**Input**: `specs/003-shell-bar/spec.md`
**Status**: Implémentation et contrôles automatisés terminés ; recettes réelles T018/T030/T039 non exécutées.

## Summary

Transformer la composition de démonstration en exécutable `milotic-shell`, avec une barre supérieure par écran, horloge locale et navigation entre espaces ordinaires. Conserver les vues Milotic testables sans bureau ; ajouter un adaptateur Layer Shell et un client IPC Hyprland séparés. Sélectionner `iced_layershell =0.19.1`, compatible dans ses contraintes déclarées avec Iced `=0.14.0`, sous réserve de la porte de compilation préalable décrite dans [research.md](research.md).

Réutiliser les boutons, opérations de focus et sémantique existants. Extraire le petit pont Linux AccessKit de la galerie dans un module optionnel de `milotic-iced`, puis l’adapter aux surfaces multiples sans introduire de crate supplémentaire. Conserver les tests de la galerie lors de cette extraction. La lecture d’écran et le focus réel restent des conditions d’acceptation, sans dérogation implicite.

## Technical Context

**Language/Version**: Rust 1.99.0 et Cargo 1.99.0 vérifiés via devenv hors sandbox ; édition 2024, minimum déclaré Rust 1.88.

**Primary Dependencies**: `wayland-client =0.31.15` pour observer les sorties (le backend ne transmet pas XdgInfoChanged à l’application) ; `winit-core` et `winit-common` verrouillés en 0.31.0-beta.2 pour éviter une incompatibilité de iced_exdevtools avec beta.4. Iced `=0.14.0`, `milotic-iced` local ; ajout prévu `iced_layershell =0.19.1`, `chrono =0.4.45` (heure locale). Réutiliser les versions déjà verrouillées de Tokio `=1.54.1`, AccessKit `=0.25.2`, accesskit_unix `=0.24.1` et serde_json. Les nouvelles dépendances seront ajoutées et verrouillées pendant l’implémentation, pas dans ce plan.

**Storage**: Aucune donnée persistante ; état en mémoire et socket de contrôle temporaire sous XDG_RUNTIME_DIR. Aucune configuration utilisateur écrite.

**Testing**: Tests unitaires du réducteur et parseurs ; sockets Unix factices ; `iced_test =0.14.0`, tiny-skia et polices devenv ; AT-SPI sur bus privé ; fmt, Clippy et tests workspace avec lockfile. Recette Wayland/Hyprland et lecteur d’écran strictement manuelle dans une session dédiée.

**Target Platform**: Linux/Wayland, Hyprland comme référence. Aucun examen ni pilotage du bureau actif nécessaire au plan.

**Project Type**: Exécutable de shell de bureau, membre du workspace existant.

**Performance Goals**: Apparition <3 s, arrêt <2 s ; espaces confirmés <1 s ; écrans <3 s ; panne reconnue <3 s et reprise <5 s. Ce sont les objectifs SC-001 à SC-004, pas des mesures.

**Constraints**: Aucun vol passif du focus, aucune modification de configuration ou autostart. Mode clavier explicite par commande de contrôle ; sortie Échap. Mouvement réduit par défaut. Aucun poll graphique permanent ; horloge échantillonnée chaque seconde, vue actualisée seulement si minute modifiée. IPC sérialisé et asynchrone hors thread de rendu, file limitée à 256 notifications avec resynchronisation hors file à la 257e. Défaut d’association d’une sortie limité à sa barre ; seule une donnée JSON invalide invalide le snapshot entier. Attente interne du focus limitée à 1 s pour répondre avant l’expiration du transport à 2 s.

**Scale/Scope**: Une instance, une barre par sortie active ; recette à un/deux écrans, largeurs logiques 640/1920, échelles 1/2. Espaces ordinaires existants seulement ; pas de réglages, notifications, tray ou lanceur.

## Constitution Check

*Contrôle initial avant recherche puis réévaluation après conception.*

| Principe / porte | Avant recherche | Après conception |
|---|---|---|
| I — Sources visuelles | PASS : sources identifiées | PASS conception : tokens recensés dans le contrat UI, aucun token ajouté |
| II — Contrat indépendant / adaptation native | PASS : contrat utilisateur distinct du backend | PASS conception : contrats utilisateur et adaptateurs séparés |
| III — Composition | PASS : Milotic consommé par shell | PASS conception : boutons/focus/sémantique réutilisés, pont extrait pour deux consommateurs réels |
| IV — Tokens / décisions explicites | PASS : réutilisation imposée | PASS conception : pas de valeur artistique arbitraire ni de nouveau rôle ; capture candidate à revoir |
| V — Clavier et technologies d’assistance | Recherche requise, aucune exemption | PASS conception : pont existant identifié, extensions définies ; conformité réelle non prouvée avant tests AT-SPI et recette lecteur d’écran |
| Périmètre Layer Shell | PASS : besoin explicite et spec dédiée | PASS : première surface nécessaire à FR-002 ; pas d’élargissement du design system |
| Environnement / preuves | PASS : Nix/devenv et Cargo.lock conservés | Limite d’exécution : devenv bloqué par permissions locales ; aucune compilation ni recette revendiquée |

Aucune violation constitutionnelle retenue dans la conception ; aucune conformité de l’implémentation revendiquée. Les portes suivantes interdisent de considérer la fonctionnalité terminée :

1. Compiler un chemin minimal Iced/Milotic/Layer Shell avec le lockfile mis à jour, puis confirmer les opérations multi-surfaces et de focus offertes par la version verrouillée. Si incompatible, revenir au plan avant de changer Iced ou forker un backend.
2. Préserver les tests de galerie après extraction du pont ; prouver identité par surface, état actif/indisponible, actions et retrait via AT-SPI privé.
3. Vérifier engagement/restitution du clavier, réservations et cycle des écrans dans une session Wayland dédiée, puis lecteur d’écran réel. Un échec ne devient pas un report automatique : résoudre ou proposer une décision explicite avant acceptation.

## Project Structure

### Documentation (this feature)

```text
specs/003-shell-bar/
├── spec.md
├── plan.md
├── research.md
├── data-model.md
├── quickstart.md
├── contracts/
│   ├── shell-cli.md
│   ├── bar-ui.md
│   └── hyprland-adapter.md
└── checklists/requirements.md
```

Le suivi d’exécution est dans [tasks.md](tasks.md).

### Source Code (repository root, cible proposée)

```text
shell/
├── Cargo.toml
├── README.md
├── src/
│   ├── main.rs          # CLI / démarrage / arrêt
│   ├── lib.rs           # état, événements et effets testables
│   ├── bar.rs           # composition Milotic par écran
│   ├── wayland.rs       # surfaces Layer Shell, sorties, focus natif
│   ├── hyprland.rs      # snapshots, événements et commandes IPC
│   ├── control.rs       # engagement clavier / arrêt explicites
│   └── clock.rs         # lecture de l’heure locale, source simulable
└── tests/
    ├── milotic_integration.rs
    ├── bar_interactions.rs
    ├── session_state.rs
    ├── ipc.rs
    ├── accessibility.rs
    └── bar_visual.rs
milotic/crates/milotic-iced/src/
├── accessibility.rs     # opérations sémantiques existantes
└── accessibility/      # pont Linux extrait, feature optionnelle
    └── linux.rs
milotic/apps/component-gallery/src/accessibility.rs
                         # consommateur adapté au pont partagé
```

**Structure Decision**: Garder le package shell et le workspace actuels. Aucun client Hyprland dans Milotic ; le pont partagé reçoit des nœuds et actions sémantiques, jamais des types Hyprland ou Layer Shell. Le shell détient un état unique ; les adaptateurs émettent des événements et exécutent des effets typés. Pas de framework générique de services ni de stockage.

## Phase 0 — Recherche

[research.md](research.md) résout les choix documentaires : backend proposé, IPC Unix direct, horloge locale, accès clavier volontaire, pont AT-SPI existant et séparation des preuves. Les vérifications de compilation et d’intégration non exécutées restent des portes de réalisation explicites.

## Phase 1 — Conception et contrats

- [data-model.md](data-model.md) définit états, identités et transitions.
- [contracts/bar-ui.md](contracts/bar-ui.md) définit composition, tokens, clavier et sémantique.
- [contracts/shell-cli.md](contracts/shell-cli.md) définit lancement, contrôle volontaire et arrêt.
- [contracts/hyprland-adapter.md](contracts/hyprland-adapter.md) définit snapshots, fraîcheur, commandes et reprise.
- [quickstart.md](quickstart.md) décrit les contrôles futurs et la couverture FR/SC, sans les présenter comme exécutés.

## Complexity Tracking

Pas de dérogation constitutionnelle. La socket de contrôle répond à l’exigence concrète d’entrée clavier sans prise de focus passive ni installation de raccourci. Le pont partagé évite la duplication d’un mécanisme existant entre galerie et shell.

## Adaptations vérifiées pendant l’implémentation

- Les sorties sont observées avec wayland-client sur la même connexion que le backend ; les surfaces ciblent un objet wl_output, pour éviter un repli sur un autre écran si le nom disparaît. Une vérification préalable des protocoles produit un diagnostic avant le backend.
- L’identité d’espace est `WorkspaceId::Number` ou `WorkspaceId::Named` : aucun entier synthétique pour les adresses nommées. Le protocole JSON à adresses détermine l’encodage Lua `hl.dsp.focus`, le schéma historique conserve son dispatch classique. Voir les sources et fixtures dans validation/environment.md.
- Le pont AT-SPI partagé expose des textes nommés, états sélectionnés et actions Focus/Click par surface. Son test privé couvre deux racines et le retrait d’une racine ; cela ne prouve pas le lecteur d’écran réel.
- Le banc visuel utilise le rendu hors écran explicitement aux échelles 1/2 : Simulator::snapshot fixe lui-même 2, donc n’est pas utilisé pour prétendre mesurer l’échelle 1. Chargement unique des polices avant le renderer ; candidats uniquement sous target/.
- Les noms longs ont une infobulle au survol et sont développés au focus clavier, avec défilement horizontal vers le contrôle ciblé. La région d’horloge est protégée des couches de défilement. Aucun token ajouté.

## Environnement VM dédié — 2026-11-11

Le pilote `shell/tests/vm/default.nix` décrit une VM NixOS jetable, Nixpkgs fixé
par devenv.lock, Hyprland et GPU virtio. Voir `shell/tests/vm/README.md`. Aucun
profil Bonsly importé ; contrôle uniquement des périphériques virtuels invités.
Le partage de target est en lecture seule. KVM absent ici : le mode TCG ne
fournit pas une mesure représentative des seuils de performance natifs. Le
test de démarrage de cette VM reste distinct de la recette complète et ne
suffit pas à cocher T018/T030/T039. Les résultats réellement obtenus sont
consignés dans validation/manual-wayland.md.

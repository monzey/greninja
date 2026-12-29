# Guide de validation — Première barre du shell

## Statut

Le binaire et les tests hors écran sont implémentés. Résultats réellement exécutés et limites : [validation/checks.md](validation/checks.md), [validation/headless.md](validation/headless.md) et [validation/accessibility.md](validation/accessibility.md). La recette graphique reste non exécutée. L’environnement a été débloqué hors sandbox, voir [validation/environment.md](validation/environment.md).

## Préparer et compiler

Depuis la racine du dépôt, utiliser devenv et le lockfile. Le premier jalon a ajouté les dépendances choisies et mis volontairement Cargo.lock à jour, puis les commandes suivantes doivent fonctionner sans nouvelle résolution :

```sh
devenv shell -- rustc --version
devenv shell -- cargo tree -p milotic-shell --locked
devenv shell -- cargo check -p milotic-shell --all-targets --locked
devenv shell -- cargo fmt --all -- --check
devenv shell -- cargo clippy --workspace --all-targets --locked -- -D warnings
devenv shell -- cargo test --workspace --locked
```

Vérifier l’unification d’Iced 0.14 et le MSRV effectif du graphe. Si le backend sélectionné ne compile pas ou ne permet pas le cycle multi-surfaces et les changements de mode clavier, arrêter ce jalon et corriger le plan avant intégration. Ne pas migrer le workspace ou forker un backend sans réévaluation.

## Automatisation hors écran

```sh
devenv shell -- cargo test -p milotic-shell --locked
```

Les tests ouvrent un processus isolé sans DISPLAY, WAYLAND_DISPLAY, HYPRLAND_INSTANCE_SIGNATURE ni DBUS_SESSION_BUS_ADDRESS. Les parseurs/transports utilisent uniquement leurs propres sockets temporaires ; les tests AT-SPI démarrent un bus privé, avec les dépendances et conventions déjà utilisées par la galerie.

Contrôles cibles :

1. Heure figée et changement de minute ; correction après retour en arrière et changement de fuseau simulés ; aucune reconstruction inutile pour des secondes identiques.
2. Deux sorties, tri et filtrage des espaces, indice actif non exclusivement coloré ; sélection par clic/Entrée/Espace, refus et confirmation sans activation optimiste.
3. Tab/Maj+Tab, focus visible, défilement vers le contrôle focalisé, nom long complet accessible et heure protégée.
4. Cycle sorties/surfaces simulé : ajout, retrait, retour, création tardive et nettoyage idempotent ; les traces d’effets ne valent pas preuve de surfaces Wayland réelles.
5. Sockets factices : protocoles fragmentés, snapshot invalidé, silence, EOF, timeout, refus, reconnexion, données et actions d’une ancienne génération ; défaut d’association limité à une sortie sans bloquer les autres ; file pleine à 256 notifications et saturation à la 257e, avec resynchronisation garantie. Vérifier aussi focus-failed à l’échéance interne de 1 seconde, avant l’expiration du transport à 2 secondes, et le rejet d’une confirmation tardive.
6. AT-SPI privé : noms/rôles/actif/disabled, actions routées à la bonne surface, rejet de nœuds périmés, suppression d’arbre et synchronisation du focus.
7. Rendu tiny-skia, polices devenv, HH:MM fixé, viewport 640 et 1920 de largeur logique, échelles 1 et 2. Capturer les états normal/actif/focus/indisponible/débordement sous `target/visual-candidates/shell-bar/`. Vérifier contrastes selon le contrat UI ; aucun remplacement de référence approuvée.
8. Après extraction du pont, conserver les tests galerie et les opérations sémantiques existantes au vert. Les tests logiciels n’attestent pas le confort d’un lecteur d’écran réel.

## Recette Linux/Wayland dédiée — uniquement sur déclenchement explicite

Prérequis : session de test Hyprland distincte du bureau personnel, sans barre concurrente, un puis deux écrans de test, clavier, lecteur d’écran et bus AT-SPI disponibles. Identifier versions réelles du compositeur, Rust, Iced, backend, environnement devenv et lockfiles ; ne pas déduire le système actif du contenu d’un dépôt de configuration.

Commandes cibles dans cette session uniquement :

```sh
devenv shell -- cargo run -p milotic-shell --locked -- --help
devenv shell -- cargo run -p milotic-shell --locked
```

Dans un autre terminal de la même session, après lancement :

```sh
devenv shell -- cargo run -p milotic-shell --locked -- focus --output NOM_REEL
devenv shell -- cargo run -p milotic-shell --locked -- quit
```

Remplacer NOM_REEL par le connecteur de l’écran de recette. Ces commandes ne sont pas exécutées pendant la planification.

- Mesurer apparition et arrêt ; maximiser une fenêtre et vérifier la réservation puis la restitution de l’espace. Confirmer qu’une application garde le focus au lancement et aux rafraîchissements.
- Réaliser 10 changements par la barre et 10 externes ; mesurer délai jusqu’à l’état confirmé. Refuser une commande ou retirer sa cible et vérifier l’absence de faux état actif.
- Engager volontairement le clavier, parcourir tous les espaces, activer puis quitter par Échap ; vérifier que la session rend réellement le clavier à une application et ne conserve aucune capture. Refaire sur le second écran et via une action d’assistance Focus.
- Effectuer 10 cycles d’ajout/retrait du second écran, vérifier absence de doublon, bonnes associations et échelles distinctes ; respecter le seuil de stabilisation.
- Interrompre pendant 30 s la communication IPC du processus de test, en démarrant entre les secondes 40 et 45 de l’heure locale observée, via un dispositif isolé de recette, sans arrêter ni reconfigurer le compositeur personnel. Vérifier indisponibilité <3 s, changement effectif de HH:MM pendant la panne et reprise <5 s. Consigner HH:MM et les secondes au début/à la fin, ainsi que l’heure affichée au passage de minute ; rejouer le scénario s’il ne traverse pas cette frontière. Une simple simulation du modèle ne prouve pas ce transport réel ; si aucun dispositif isolé n’est disponible, marquer cette vérification non exécutée.
- Tester heure/fuseau et reprise dans l’environnement de recette sans changer les préférences de l’hôte personnel ; sinon noter les cas non exécutés.
- Vérifier avec lecteur d’écran noms complets, états actif/indisponible, activation/focus et retrait d’écran. L’inspection AT-SPI privée seule ne clôt pas SC-005.
- Vérifier absence de modification des configurations système, de shell et d’autostart ; ne pas conserver de copie de données personnelles dans les preuves.

## Couverture et preuves à consigner

Créer pendant l’implémentation `validation/checks.md`, `validation/headless.md`, `validation/accessibility.md`, `validation/manual-wayland.md` et `validation/environment.md` dans ce dossier. Pour chaque contrôle : commande/scénario, environnement, résultat, date et limites. Ne cocher que les contrôles exécutés ; distinguer candidat visuel, référence approuvée et observation manuelle.

| Exigences | Preuve automatisée cible | Preuve réelle nécessaire |
|---|---|---|
| FR-001, FR-012 ; SC-001, SC-007 | CLI, arrêt simulé, diagnostics, limites d’écriture | lancement/arrêt, espace restitué, configurations inchangées |
| FR-002, FR-006 ; SC-001, SC-003 | réconciliation sorties/surfaces et effets | réservation effective, hotplug, échelles |
| FR-003 | horloge injectée, fuseau et reprise simulés | heure locale, changement et veille de la session de test |
| FR-004, FR-005 ; SC-002 | tri, filtrage, clic/clavier, refus et confirmation IPC factice | changements réels depuis barre et outils externes |
| FR-007 ; SC-004 | EOF, silence, temporisation, reprise et générations | interruption isolée du transport, délais et heure continue |
| FR-008 ; SC-005 | ordre de focus, Échap, effets de mode clavier | acquisition/libération natives et absence de vol passif |
| FR-009 ; SC-005 | arbre/actions AT-SPI privé, suppression multi-surfaces | lecteur d’écran réel et focus natif |
| FR-010 ; SC-006 | tokens, contraste, captures candidates, débordement et réduction du mouvement | lisibilité sur sorties de test et revue artistique |
| FR-011, FR-013 | revue des dépendances et du périmètre, tests galerie conservés | revue finale de conformité |

## Étape suivante

Consulter les marqueurs de `journal de réalisation` et exécuter les recettes manuelles restantes uniquement sur déclenchement explicite dans une session dédiée. Les contrôles hors écran ne remplacent pas ces preuves ; aucune dérogation n’est accordée.

## Environnement VM dédié — 2026-11-11

Le pilote `shell/tests/vm/default.nix` décrit une VM NixOS jetable, Nixpkgs fixé
par devenv.lock, Hyprland et GPU virtio. Voir `shell/tests/vm/README.md`. Aucun
profil Bonsly importé ; contrôle uniquement des périphériques virtuels invités.
Le partage de target est en lecture seule. KVM absent ici : le mode TCG ne
fournit pas une mesure représentative des seuils de performance natifs. Le
test de démarrage de cette VM reste distinct de la recette complète et ne
suffit pas à cocher T018/T030/T039. Les résultats réellement obtenus sont
consignés dans validation/manual-wayland.md.

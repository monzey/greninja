# Contrôles d’implémentation

## 2026-11-10 — Setup T001 à T003

- Checklist requirements : 16/16 critères cochés, aucun changement de marqueur.
- `.gitignore` vérifié : target/devenv et fichiers Rust générés couverts ; aucune autre technologie détectée nécessitant un ignore spécifique.
- Première résolution de `cargo check -p milotic-shell --all-targets` : échec E0004 dans iced_exdevtools 0.19.1 avec winit-core beta.4 (enum devenu non_exhaustive).
- `cargo update -p winit-common --precise 0.31.0-beta.2` : résout aussi winit-core beta.2 ; pas de patch de source ni migration Iced.
- `devenv shell -- cargo check -p milotic-shell --all-targets --locked` : PASS, Iced/Milotic/backend compilables.
- Ajout d’un observateur wl_output v4 via wayland-client 0.31.15, déjà présent dans le graphe : le backend absorbe XdgInfoChanged sans le transmettre au programme.
- Compilation des opérations NewLayerShell ciblée par nom de sortie, ExclusiveZoneChange, KeyboardInteractivityChange et RemoveWindow : PASS, ainsi que de l’observateur de sorties.

Ces contrôles n’exécutent aucune connexion Wayland ni fenêtre ; aucun hotplug, focus ou lecteur d’écran réel n’est déclaré validé. Le minimum Rust 1.88 reste déclaré ; le graphe est résolu avec la politique Cargo de compatibilité Rust, mais aucun compilateur 1.88 n’a été exécuté.

## Vérification finale — 2026-11-11

Commandes exécutées dans devenv, sur le code final :

- `devenv shell -- cargo fmt --all -- --check` : PASS.
- `devenv shell -- cargo clippy --workspace --all-targets --locked -- -D warnings` : PASS.
- `devenv shell -- cargo test --workspace --locked` : PASS, aucune suite en échec ; journal local `target/shell-final-tests.log`.

| Exigences | Preuve exécutée | Limite restante |
| --- | --- | --- |
| FR-001/012 | CLI, contrôle local, diagnostics, signaux isolés | lancement/arrêt natifs T018 |
| FR-002/006 | session_state, cycle et sortie tardive | réservation/hotplug réels T018/T039 |
| FR-003 | clock, dates injectées et changement de minute | veille/fuseau réel T018 |
| FR-004/005 | IPC historique/Lua, interactions, confirmation et refus | 20 changements réels T030 |
| FR-007 | ipc_recovery, reconnexion et horloge indépendante | panne réelle 30 s T039 |
| FR-008 | navigation, control_focus, libération et délais | focus natif T018/T030/T039 |
| FR-009 | arbre sémantique et transport AT-SPI privé | lecteur d’écran réel T030/T039 |
| FR-010 | 20 candidats, contrastes et revue tokens | captures candidates non approuvées |
| FR-011 | modules séparés ; Milotic ne dépend pas du shell | revue statique uniquement |
| FR-013 | seules heure/navigation/contrôle local implémentées | aucune fonction exclue ajoutée |
| SC-001/002/003/004/005 | scénarios simulés ci-dessus | seuils de session réelle non attestés |
| SC-006 | matrice rendue 640/1920, échelles 1/2 | résultat hors écran |
| SC-007 | périmètre du diff, aucun fichier système/autostart touché | observation native T018/T039 absente |

La dépendance reste unidirectionnelle : shell → milotic-iced ; la galerie consomme le même pont optionnel. Aucun lancement graphique, configuration système, binding ou autostart modifié. Les références visuelles existantes de galerie passent sans remplacement. `.specify/extensions.yml` absent lors du contrôle final : aucun hook after_implement enregistré.

41/44 tâches réalisées ; T018/T030/T039 non exécutées. Acceptation complète non déclarée.


## Tentative de recette isolée — 2026-11-11

Weston headless logiciel démarre, mais Hyprland 0.55.2 échoue avant lancement du shell (`CBackend::create() failed!`). Détails dans manual-wayland.md. Cette tentative autorisée ne clôt aucune des tâches T018/T030/T039 et ne change pas les résultats automatisés précédents.

## VM dédiée — contrôle de démarrage réussi

Le pilote NixOS `shell/tests/vm/default.nix` est construit et son scénario exécuté
avec succès : Hyprland 0.57.1, GPU virtio invité, lancement réel de Milotic,
capture inspectée, arrêt via quit et socket nettoyé. Les contrôles de type et lint
Python du pilote passent. Détails et limites dans manual-wayland.md. Aucune
modification des sources Rust ; les trois recettes complètes restent ouvertes.

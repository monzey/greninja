# Environnement d’implémentation

Date : 2026-11-10.

- `devenv shell -- rustc --version` : Rust 1.99.0 (b940084d7, 2026-09-28).
- `devenv shell -- cargo --version` : Cargo 1.99.0 (5f94df478, 2026-08-27).
- Exécution hors sandbox nécessaire pour les caches Nix et le réseau ; aucune interface graphique lancée.
- SHA-256 devenv.lock : `55a80f9c816c46fb61e1e7d01be7d7cfc7a839b2beda511af590ccea1c0e8dd3`.
- SHA-256 Cargo.lock avant ajout des dépendances : `5b06a57f1f02a3ef8711013f7d6a216793be50eaabbbfe1442fd13c2040b1af2`.

La tentative isolant runtime/cache sous `/tmp` a échoué sur la résolution DNS de github.com. L’exécution autorisée hors sandbox a ensuite chargé l’environnement existant sans modifier sa configuration.

## Vérification finale — 2026-11-11

Même environnement devenv et compilateur que ci-dessus. SHA-256 Cargo.lock final : `2d78864936cda10a7160558132f9e97fd2cba48833d0afa66faa240d8086a1c0`.
Les fixtures IPC sont synthétiques, sans données du bureau personnel. Les schémas historiques et modernes sont distingués ; provenance et références officielles figurent dans `../contracts/hyprland-adapter.md`. Aucun compilateur Rust 1.88 exécuté.

## Environnement VM ajouté

Configuration déclarative dans shell/tests/vm/default.nix, même Nixpkgs verrouillé,
Hyprland 0.57.1 et GPU virtio. VM testée en émulation TCG sans /dev/kvm, en affichage
virtuel privé. Le lanceur invité fournit bibliothèques, polices et tiny-skia au
binaire partagé en lecture seule. Aucun changement du devenv.lock ou du profil
système actif. Procédure dans shell/tests/vm/README.md.

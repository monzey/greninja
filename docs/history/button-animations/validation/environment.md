# Environnement vérifié — 2026-11-06

T001 exécutée dans devenv, sans fenêtre.

- rustc 1.99.0 (b940084d7, 2026-09-28), édition du workspace 2024.
- cargo 1.99.0 (5f94df478, 2026-08-27).
- devenv 2.4.0, x86_64-linux.
- devenv.lock : devenv `9655d320b8f9df74dbecf681f52a7334574606c3`, nixpkgs `1d060086d60cb76a40cf37109f979d88a5bd6396`.
- Cargo.lock : iced/core/test 0.14.0, widget 0.14.2, winit 0.14.1, ashpd 0.13.13 ; aucune dépendance AccessKit ou AT-SPI.
- Instrument Sans variable (normal/italique) et IBM Plex Mono disponibles dans le répertoire de polices devenv.

Commande : `devenv shell -- sh -c 'rustc --version; cargo --version; devenv version; find "$MILOTIC_SANS_DIR" -type f -name "*.ttf" | head -6'`.
Le premier essai sandboxé ne pouvait pas joindre le démon Nix ; la vérification a réussi après accès approuvé au démon.

Le dépôt Git et .gitignore sont présents ; target, devenv, caches, secrets .env, logs et fichiers temporaires sont ignorés. Aucun outil Docker/Node/Terraform/Helm détecté ; aucun ignore spécifique ajouté. Les modifications existantes de 001 et Aurora sont conservées.

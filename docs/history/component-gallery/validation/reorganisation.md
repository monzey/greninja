# Réorganisation du dépôt — 2026-11-08

## Structure

- 50 fichiers déplacés de `crates/` et `apps/` sous `milotic/`, sans suppression.
- Cinq fichiers ajustés pour les chemins embarqués, les sorties sous `target/`
  ou la documentation de l’exemple Aurora.
- `shell/README.md` décrit le projet consommateur ; aucun shell exécutable ajouté.
- Workspace Cargo, dépendances verrouillées, devenv et sources de marque conservés.
- Documentation active mise à jour ; `history/` conserve les chemins historiques.

## Contrôles exécutés

Depuis la racine, dans `devenv shell` :

- `cargo metadata --no-deps --locked --format-version 1` : succès, deux membres
  existants résolus sous `milotic/`, répertoire de sortie racine `target/`.
- `cargo fmt --all -- --check` : succès après formatage des chemins adaptés.
- `cargo clippy --workspace --all-targets --locked -- -D warnings` : succès.
- `cargo test --workspace --locked` : suite complète réussie, y compris les tests
  de galerie, les captures déterministes tiny-skia et GPU et la comparaison des
  dix références approuvées.
- `sha256sum -c SHA256SUMS` depuis le dossier des références déplacé : dix succès.
- `git diff --check` : succès.

Aucune référence visuelle remplacée. Aucune recette manuelle du bureau Wayland
réalisée ; aucune configuration Hyprland ou préférence système modifiée.

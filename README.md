# Milotic Shell

Le workspace Cargo contient un seul crate, [milotic-shell](shell/README.md).
Il affiche le sélecteur d’espaces et le panneau Système sur Hyprland.
Les modules graphiques, les animations, la navigation et le pont AT-SPI
se trouvent dans [shell/src](shell/src/). Les jetons de marque restent dans
[tokens](tokens/) et le [prototype Ligne de nuit](docs/design/ligne-de-nuit/prototype-source.html)
définit le rendu et les mouvements.

## Développement

```sh
devenv shell -- cargo run --locked -- --help
devenv shell -- cargo fmt --all -- --check
devenv shell -- cargo clippy --workspace --all-targets -- -D warnings
devenv shell -- cargo test --workspace
```

Les tests d’interface s’exécutent hors écran dans [shell/tests](shell/tests/).
Le test `panel_visual` écrit ses captures 1920 × 1080 dans
`target/visual-candidates/`. Les commandes de lancement et la recette Wayland
figurent dans le [guide du shell](shell/README.md).

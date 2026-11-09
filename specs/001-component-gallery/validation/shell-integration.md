# Intégration Milotic dans le shell — 2026-11-09

Le package `milotic-shell` dépend directement de `milotic-iced` ; aucune
fonction de la galerie n’est utilisée pour composer ou piloter le shell.
Le lockfile ajoute uniquement le package local, sans nouvelle version externe.

## Test exécuté

`devenv shell -- cargo test -p milotic-shell --locked` : succès.

`milotic_controls_update_and_recompose_the_shell` vérifie :

- chargement des vrais tokens et des polices du devenv ;
- composition Button et Panel dans la vue consommatrice du shell ;
- émission d’un seul message par clic et activation clavier Entrée ;
- application des messages à l’état du shell ;
- présence/absence du contenu après reconstruction de chaque état.

Simulator utilise tiny-skia, un viewport logique 640 × 240 et un processus
sans DISPLAY, WAYLAND_DISPLAY ou DBUS_SESSION_BUS_ADDRESS. Aucun accès au
bureau, abonnement portail ou commande Hyprland n’est effectué par la composition.
Aucune capture ni référence visuelle n’est créée ou remplacée.

## Limites

Ce test valide l’intégration Rust/Iced et les interactions, pas la fidélité des
pixels, layer-shell, l’IPC Hyprland ou l’affichage sur une session Wayland réelle.
Le shell reste une bibliothèque de démonstration sans exécutable.
La suite complète existante n’a pas été réexécutée pour cet ajout isolé ; elle
avait été validée lors de la réorganisation. Les cibles du workspace sont
contrôlées par Clippy.

## Vérifications complémentaires exécutées

- `devenv shell -- cargo fmt --all -- --check` : succès.
- `devenv shell -- cargo clippy --workspace --all-targets --locked -- -D warnings` : succès.
- `git diff --check` : succès.

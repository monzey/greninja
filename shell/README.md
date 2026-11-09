# Shell Hyprland

Projet d’interface de bureau utilisant Milotic. Le package `milotic-shell`
contient une composition `ShellPreview` : un bouton Milotic ouvre et ferme un
panneau de réglages de démonstration. Aucun exécutable ni connexion Hyprland
n’est encore implémenté.

## Tester l’intégration

Depuis la racine du dépôt :

```sh
devenv shell -- cargo test -p milotic-shell --locked
```

Le test `tests/milotic_integration.rs` utilise `iced_test::Simulator`, les tokens
réels et les polices de devenv. Il fixe tiny-skia et un viewport logique 640 × 240,
simule le clic et Entrée, applique les messages à l’état du shell et vérifie
l’apparition/disparition du contenu après reconstruction de la vue.
Le processus est isolé de DISPLAY, WAYLAND_DISPLAY et du bus de session.
Aucune capture ni référence visuelle n’est produite ; ce test vérifie les
interactions et la composition, pas la fidélité des pixels.

Cela ne valide pas le protocole layer-shell, les commandes Hyprland, le portail
ni une surface de bureau réelle. Le mouvement reste réduit tant qu’aucune
préférence système n’est disponible.

## Frontières

Ce projet accueillera la composition des surfaces de bureau, leur état et leurs
interactions avec Hyprland et les services système. Les composants visuels
réutilisables restent dans `../milotic/`.

La dépendance doit aller du shell vers `milotic-iced`, jamais dans l’autre sens.
Le package est membre du workspace racine, avec le même lockfile
et le même environnement devenv. Aucun workspace imbriqué n’est nécessaire.

Une surface layer-shell Wayland et la communication avec Hyprland sont deux
responsabilités distinctes : l’affichage des panneaux appartient au backend de
fenêtres ; les espaces de travail et commandes appartiennent à l’intégration Hyprland.
Le choix du backend sera vérifié lors de l’implémentation de la première surface.

La réorganisation ne change aucune configuration du bureau et ne remplace pas le
shell actuellement utilisé. La première surface et son comportement restent à définir.

# Milotic et shell Hyprland

Ce dépôt regroupe deux projets dans un workspace Cargo et un environnement devenv communs :

- [`milotic/`](milotic/README.md) : design system, intégrations et galerie de composants.
- [`shell/`](shell/README.md) : interface de bureau pour Hyprland qui consommera Milotic.

La dépendance va du shell vers Milotic. Milotic ne dépend ni du shell ni de Hyprland.
La galerie appartient au design system : elle sert à développer et vérifier ses composants.
Les tokens (`tokens/`) et la direction artistique (`.agents/skills/brand-director/references/`)
restent les sources de Milotic à la racine pour préserver les outils de marque existants.
Les spécifications (`specs/`) et les outils de développement sont communs au dépôt.

Le shell fournit une composition de démonstration testable hors écran, sans exécutable :
`devenv shell -- cargo test -p milotic-shell --locked`.

## Galerie de composants

Application native Linux pour manipuler Button, Text Input, Switch, Slider et Panel,
comparer leurs candidats visuels et inspecter les tokens existants.

## Lancer

Nix et devenv doivent être disponibles, avec une session graphique Linux active.

```sh
devenv shell -- cargo run -p component-gallery --locked
```

Tab/Maj+Tab parcourent les contrôles. Entrée/Espace activent les boutons ; Espace bascule
le Switch ; les flèches et Début/Fin ajustent le Slider. La comparaison propose des
candidats de surface, contour, espacement et typographie indépendants pour chaque exemple.
La réinitialisation et le relancement ne modifient jamais les sources de marque.

Les lecteurs d'écran sont reportés pour cette première version. Les contrastes, le clavier,
le focus visible, l'échelle et la réduction du mouvement restent requis.

Si le portail du bureau n'expose pas `reduced-motion`, la préférence est affichée comme
inconnue et le mouvement reste réduit. Une commande permet de réessayer la lecture ;
elle ne contourne pas une préférence système.

## Vérifier

```sh
devenv shell -- cargo fmt --all -- --check
devenv shell -- cargo clippy --workspace --all-targets --locked -- -D warnings
devenv shell -- cargo test --workspace --locked
```

Les sources de marque vivent dans `tokens/brand.tokens.json` et la direction artistique
référencée par la [spécification](specs/001-component-gallery/spec.md). Les associations
expérimentales ne constituent pas des décisions artistiques adoptées.

Voir le [guide de recette](specs/001-component-gallery/quickstart.md) et les
[résultats réellement vérifiés](specs/001-component-gallery/validation/acceptance.md).

Les parcours et captures automatisés s’exécutent **hors écran**, sans contrôler le
bureau. Les PNG candidats et leur approbation sont décrits dans
[le workflow visuel](milotic/apps/component-gallery/tests/visual/README.md).
Les dix références approuvées sont comparées par `cargo test`. Une future mise à
jour des références exige une nouvelle approbation explicite.

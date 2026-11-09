# Milotic

Design system réutilisable, indépendant du shell Hyprland.

- `crates/milotic-iced/` : intégration Iced et composants.
- `apps/component-gallery/` : démonstration, essais et validation hors écran.
- [`../tokens/brand.tokens.json`](../tokens/brand.tokens.json) : source unique des tokens.

Les nouvelles intégrations appartiennent à ce projet. Les comportements de bureau,
les commandes Hyprland et les services système appartiennent à `../shell/`.
Le shell consomme les API publiques de Milotic sans copier ses composants.

Les commandes de développement s’exécutent depuis la racine du dépôt ; voir le
[README commun](../README.md).

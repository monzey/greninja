# Audit de faisabilité — 2026-11-06

## Résultat T002

Le Button compose du texte et Control. Control expose Id, bornes et Focusable aux opérations internes ; enabled et message gouvernent les événements. Aucun nom/rôle/état/action n’est transmis à un arbre accessible natif. Cargo.lock ne contient ni AccessKit ni AT-SPI ; les sources verrouillées de Widget et iced_winit ne proposent pas de pont accessible intégré. Le focus clavier interne ne constitue pas un arbre accessible.

La recherche locale a porté sur `Cargo.lock`, `crates/`, `apps/`, `iced_core-0.14.0/src/widget.rs` et `iced_winit-0.14.1/src/` (accesskit/accessib/at-spi/screen-reader : aucun résultat). La [documentation du trait Widget verrouillé](https://docs.rs/iced_core/0.14.0/iced_core/widget/trait.Widget.html) confirme l’interface ; le [ticket officiel #552](https://github.com/iced-rs/iced/issues/552) est ouvert au moment de la consultation.

## Adaptation implémentée et testée

Le pont propre à l’adaptation Linux collecte la sémantique via Operation::custom (API publique existante) et publie les états/actions avec [accesskit_unix::Adapter](https://docs.rs/accesskit_unix/0.24.1/accesskit_unix/struct.Adapter.html). Cette API reçoit les mises à jour d’arbre, le focus fenêtre et les requêtes d’action. Les callbacks sont inter-threads : une file vers le runtime est nécessaire. Sous Wayland, ne pas inventer de position écran absolue ; l’adaptateur documente cette limitation.

Le pont existe dans `milotic/crates/milotic-iced/src/accessibility.rs` et `milotic/apps/component-gallery/src/accessibility.rs`. La galerie native le raccorde dans update/subscription ; Gallery::default utilisé par les tests ordinaires ne démarre aucune connexion native.

## Contrôles exécutés

- Prototype de compilation temporaire : AccessKit 0.25.2 et accesskit_unix 0.24.1 compatibles avec la pile ; versions ensuite verrouillées dans Cargo.lock, sans mise à jour des versions existantes.
- Test bibliothèque : collecte du libellé et du disabled, deux requêtes natives produisent exactement deux messages, aucun doublon au redraw suivant et aucune activation désactivée.
- Test du modèle : rôle Button, nom, focus, disabled, actions disponibles et identités stables ; suppression puis réapparition invalide l’ancien NodeId.
- Test du transport : client D-Bus externe sur session isolée, nom « Confirmer », rôle AT-SPI Button, Enabled/Focused, requête Click reçue, mise à jour désactivée supprimant focus et activation.
- La configuration D-Bus du store Nix est explicite. Le lanceur AT-SPI et le registre sont lancés puis arrêtés dans le test. Le registre est attendu avant l’enregistrement AccessKit, sinon une course pouvait empêcher l’export.
- Isolation : session D-Bus neuve, runtime privé en 0700, GSettings en mémoire, bus système inaccessible, DISPLAY/WAYLAND_DISPLAY supprimés. Aucun réglage personnel modifié.

Commandes : `devenv shell -- cargo test --locked -p milotic-iced --lib accessibility` et `devenv shell -- cargo test --locked -p component-gallery --lib accessibility -- --nocapture`. Elles sont aussi couvertes par la suite complète workspace/all-targets.

## Limites conservées

Aucune annonce par Orca ou autre lecteur d’écran réel n’a été vérifiée. Le pont expose les boutons, pas l’intégralité des composants ou du contenu de la galerie ; ne pas déclarer la galerie entièrement accessible. L’intégration de chaque application consommatrice doit raccorder les opérations sémantiques à son adaptateur natif. Les identifiants de boutons doivent être uniques, comme pour le focus existant. L’absence de bus accessible rend ce transport indisponible sans retirer les interactions souris/clavier.

Les bornes sont corrigées du défilement et multipliées par l’échelle applicative/native. Sous Wayland, l’adaptateur ne fournit pas de position écran absolue inventée ; la validation réelle reste dans T032. Les preuves de schéma et de transport ne valent pas certification d’une compatibilité lecteur d’écran ou plateforme non testée.

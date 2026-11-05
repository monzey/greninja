# Research — Component Gallery Milotic

Vérification documentaire : 2026-11-04. Cette recherche remplace la conclusion bloquante antérieure selon le périmètre révisé et la constitution 2.0.0. Aucun prototype, build ni test graphique exécuté.

## R1 — Socle et version Iced

**Décision** : conserver Rust stable, Iced 0.14.0, workspace Cargo à deux membres, Nix/devenv. Activer les capacités advanced, Tokio, Wayland et rendu wgpu nécessaires, sans dépendance au compositeur. Pas de fork, AccessKit, Layer Shell ou générateur.

**Justification** : [manifeste officiel Iced 0.14.0](https://raw.githubusercontent.com/iced-rs/iced/0.14.0/Cargo.toml), version et capacités publiées ; MSRV Iced 1.88. Rust stable fourni par les entrées Nix verrouillées sera retenu à une version compatible avec l'ensemble des dépendances (au moins ce minimum), avec version exacte consignée lors du premier verrouillage/build. La compatibilité de la combinaison complète sera vérifiée par Cargo, pas supposée à partir du seul MSRV Iced.

**Alternatives** : développement Iced non publié ou fork (maintenance non nécessaire au périmètre révisé), autre framework (contrainte constitutionnelle conservée), crate par composant (fractionnement inutile).

## R2 — Clavier et focus

**Décision** : composer les widgets existants et compléter leurs capacités manquantes par des adaptateurs Widget locaux. Focus intégré aux opérations Iced, pas de registre concurrent remplaçant celui des champs. Réutiliser ces composants dans les commandes de la galerie.

**Justification** : le [trait Widget](https://raw.githubusercontent.com/iced-rs/iced/0.14.0/core/src/widget.rs) permet état, événements et opérations. Les [opérations Focusable](https://raw.githubusercontent.com/iced-rs/iced/0.14.0/core/src/widget/operation/focusable.rs) donnent la traversée et les limites des cibles. Les [tâches runtime](https://raw.githubusercontent.com/iced-rs/iced/0.14.0/runtime/src/widget/operation.rs) exposent les commandes de focus. Cela rend l'adaptation clavier réalisable sans changer de runtime ; cela ne constitue pas une preuve d'exécution.

Le [Text Input](https://raw.githubusercontent.com/iced-rs/iced/0.14.0/widget/src/text_input.rs) conserve son édition ; il enregistre aussi le focus sans gestionnaire on_input : filtrer l'enregistrement quand disabled. Les [opérations scrollable](https://raw.githubusercontent.com/iced-rs/iced/0.14.0/core/src/widget/operation/scrollable.rs) permettent de construire la remise en vue, qui n'est pas à supposer automatique. La traversée native peut laisser le focus vide à une extrémité ; pour le bouclage de fenêtre retenu, compléter uniquement cette extrémité par la première/dernière cible active.

**Alternatives** : style seul (ne crée pas le comportement clavier), raccourcis globaux activant les contrôles sans focus (conflits d'édition et contrat insuffisant), réécriture de l'éditeur de texte (risque et travail inutiles).

## R3 — Lecteurs d'écran reportés

**Décision** : ne pas intégrer AccessKit/AT-SPI dans cette version et ne pas en faire un contrôle d'acceptation. Documenter explicitement l'exclusion ; conserver le clavier complet et les obligations visuelles.

**Justification** : amendement explicite de la [constitution 2.0.0](../../.specify/memory/constitution.md) et [spécification révisée](spec.md). Le blocage antérieur portait aussi sur la sémantique native, désormais hors périmètre. Les [travaux d'accessibilité Iced](https://github.com/iced-rs/iced/issues/552) ne sont pas une dépendance nécessaire de cette galerie.

**Alternatives** : diminuer le clavier en même temps (interdit), annoncer une conformité intégrale (interdit), développer le pont de lecteur d'écran dans cette fonctionnalité (explicitement reporté).

## R4 — Tokens et unités

**Décision** : lecture embarquée des tokens existants avec serde/serde_json, résolution d'alias locaux incluant composites et héritage des types ; diagnostics pour chemin absent, cycle, type/unité incorrects. Racine de compatibilité rem de 16 unités logiques, puis application unique de l'échelle Iced/système ; c'est une convention technique, pas une nouvelle valeur de marque. Les états candidats réutilisent les chemins existants sans modifier les sources.

**Justification** : [contrat de tokens](../../.agents/skills/brand-director/references/token-contract.md), [direction artistique](../../.agents/skills/brand-director/references/art-direction.md) et [source JSON](../../tokens/brand.tokens.json). La conversion est explicite dans [l'adaptation](contracts/iced-adaptation.md). L'interprétation du pixel physique du filet devra être contrôlée aux deux échelles. La revue des associations encore ouvertes restera distincte de la validation technique.

**Alternatives** : valeurs recopiées dans un thème (deux sources), moteur DTCG général ou générateur (hors besoin), inventer des tokens de composant (décision artistique non autorisée).

## R5 — Courbes et interruption

**Décision** : petite interpolation locale des courbes cubiques des tokens avec résolution de x et évaluation de y ; progression sur horloge monotone, reprise depuis la valeur visible après interruption et demandes de redraw uniquement pendant les transitions.

**Justification** : [Animation Iced](https://raw.githubusercontent.com/iced-rs/iced/0.14.0/core/src/animation.rs) réexporte lilt Easing ; la prise en charge exacte de courbes arbitraires n'a pas pu être confirmée dans sa documentation versionnée. On ne la suppose donc pas. Le [Shell](https://raw.githubusercontent.com/iced-rs/iced/0.14.0/core/src/shell.rs) donne le contrôle des demandes de redraw. La solution locale évite une substitution approximative et couvre les deux courbes existantes sans dépendance d'animation supplémentaire.

**Alternatives** : courbe prédéfinie ressemblante (pas fidèle), timer permanent (contraire au repos), attente de fin d'animation avant action (contraire à la réactivité).

## R6 — Préférence système et indisponibilité

**Décision** : ashpd 0.13.13, interface Settings, lecture puis suivi de reduced-motion via Tokio. Unknown explicite si erreur ; réduction effective tant que préférence inconnue. La règle unique est : réduction effective si système Reduce OU système Unknown OU réduction locale activée. Le réglage local ne peut que renforcer une réduction système.

**Justification** : le [portail Settings](https://flatpak.github.io/xdg-desktop-portal/docs/doc-org.freedesktop.portal.Settings.html) définit clé et signal ; [ashpd versionné](https://docs.rs/ashpd/0.13.13/ashpd/desktop/settings/struct.Settings.html) les expose. Le backend effectif de gardevoir reste à tester, sans lire des options Hyprland comme substitut ni modifier Bonsly.

**Alternatives** : simple préférence locale (ne garantit pas la priorité système), déduire le réglage du compositeur (couplage exclu).

## R7 — Environnement, polices et preuves

**Décision** : devenv déclare Rust stable, bibliothèques Linux du rendu/fenêtrage et paquets Instrument Sans/IBM Plex ; les chemins des polices sont transmis par variables d'environnement. Cargo.lock et devenv.lock sont produits lors de l'implémentation. Aucun téléchargment applicatif au lancement. Utiliser GPU hôte disponible sans embarquer un pilote NVIDIA différent.

**Justification** : [Rust dans devenv](https://devenv.sh/languages/rust/) et [entrées verrouillées](https://devenv.sh/getting-started/). Nix et devenv sont présents dans cette session, rustc/cargo absents du PATH observé précédemment ; le shell projet n'existe pas encore. Les noms exacts des attributs de paquets seront évalués sur la révision Nix verrouillée avant build, et non déclarés appliqués ici.

**Alternatives** : installer globalement Rust/polices (modification système inutile), dépendre de polices déjà installées sans contrôle (rendu non reproductible).

## Conclusion

Les inconnues de conception sont résolues par les décisions ci-dessus. La faisabilité documentaire du périmètre révisé permet la phase 1 ; les risques restants sont des vérifications d'implémentation explicitement couvertes par le guide : focus/défilement, rendu GPU réel, disponibilité du portail, chargement des polices et revue artistique des candidats. Aucune conformité d'exécution n'est revendiquée.

## R8 — Tests hors écran (2026-11-05)

**Décision** : réutiliser `iced_test` 0.14.0 pour les interactions et captures,
avec E2E Emulator, moteur tiny-skia fixé, polices Nix et génération de candidats
séparée de la comparaison aux références explicitement approuvées. `png` 0.18.1,
déjà employé par iced_test, permet de conserver et comparer les captures à leur
échelle réelle ; Simulator::snapshot impose sinon un facteur 2.

**Sources vérifiées** : [API iced_test 0.14](https://docs.rs/iced_test/0.14.0/iced_test/),
[Emulator](https://docs.rs/iced_test/0.14.0/iced_test/emulator/struct.Emulator.html),
[source versionnée](https://github.com/iced-rs/iced/tree/0.14.0/test/src).
L’émulateur n’émet pas les événements vers listen_with et n’amorce pas le chargement
de fonts des settings : ces deux frontières sont adaptées dans le support de test,
avec les mêmes événements et données de police que le binaire.

**Alternatives écartées** : scripts de saisie sur le bureau personnel (perturbants et
fragiles), Playwright web (application native), adoption automatique d’images absentes
par Snapshot::matches_image (incompatible avec l’approbation explicite).

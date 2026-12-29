# Recherche — Première barre du shell

Date : 2026-11-09. Recherche documentaire et lecture du code local ; aucune surface affichée ni communication avec le bureau personnel.

## 1. Backend de surfaces

**Décision** : proposer `iced_layershell =0.19.1` sans mettre à jour Iced `=0.14.0`. Vérifier la compilation avant toute construction fonctionnelle.

**Justification** : les [dépendances publiées](https://docs.rs/crate/iced_layershell/0.19.1) ciblent la famille Iced 0.14. Les [réglages](https://docs.rs/iced_layershell/latest/src/iced_layershell/settings.rs.html) exposent taille, ancrage, couche, zone exclusive et mode clavier. Les [actions](https://docs.rs/iced_layershell/latest/iced_layershell/actions/enum.LayerShellCustomAction.html) permettent création/retrait de surfaces et modification de l’interactivité clavier. Fixer explicitement Top, ancrage haut/gauche/droite et zone exclusive positive égale à la hauteur logique ; ne pas reprendre les valeurs par défaut du backend.

**Alternatives** : fenêtre Iced ordinaire rejetée car elle ne satisfait pas la réservation de FR-002 ; backend Wayland maison rejeté tant que le backend publié convient ; migration/fork d’Iced non autorisés par ce choix.

**Limites vérifiées** : compatibilité de contraintes, pas compilation. La documentation réexportée de StartMode consultée ne prouve pas à elle seule tout le hotplug de la version choisie. Utiliser les sorties Wayland comme autorité de présence et réconcilier une surface par sortie ; confirmer API et retrait/recréation au premier jalon. Ne pas dépendre de Hyprland pour conserver les barres lors d’une panne IPC.

## 2. Hyprland

**Décision** : client Unix asynchrone minimal avec Tokio et serde_json déjà présents, sans processus hyprctl par événement ni crate de client supplémentaire.

**Justification** : l’[IPC officiel](https://wiki.hypr.land/ipc/) distingue commandes/requêtes et flux d’événements ; [hyprctl](https://wiki.hypr.land/configuring/core/advanced-configuration/using-hyprctl/) expose les instantanés JSON. Consommer les événements comme invalidations et recharger monitors/workspaces, plutôt que reconstituer toute la vérité à partir de noms délimités par des virgules. Abonnement avant snapshot, file d’invalidation puis nouvelle lecture si événements reçus pendant la lecture ; une seule synchronisation à la fois.

**Alternatives** : polling seul rejeté pour latence et charge ; grand client externe non nécessaire pour trois opérations. Contrat détaillé dans [hyprland-adapter.md](contracts/hyprland-adapter.md).

**Reprise** : connexion événementielle perdue ou requête en échec invalide les espaces ; nouvelle tentative chaque seconde au maximum, opérations bornées, pas de réutilisation d’anciennes réponses. Une vérification de santé espacée (2 s, aucune requête concurrente) détecte une connexion silencieusement bloquée. Les barres et l’heure restent indépendantes.

## 3. Accessibilité et clavier

**Décision** : réutiliser les opérations de `milotic-iced/src/accessibility.rs` et extraire le pont `component-gallery/src/accessibility.rs` dans un module Linux optionnel de Milotic. Conserver AccessKit `=0.25.2`, accesskit_unix `=0.24.1` et leurs tests. Ajouter états sélectionné/indisponible, horloge et statut, identités par surface et routage des actions.

**Justification** : Iced 0.14 ne constitue pas à lui seul une preuve d’accès lecteur d’écran ([issue officielle](https://github.com/iced-rs/iced/issues/552), [travail d’intégration](https://github.com/iced-rs/iced/pull/3111)). Le dépôt possède cependant déjà un pont AT-SPI pour les boutons ; ce code est la base concrète, pas une hypothétique fonctionnalité amont. L’[adaptateur Unix](https://docs.rs/accesskit_unix/latest/accesskit_unix/struct.Adapter.html) n’impose pas Winit. Une racine accessible distincte est gérée par surface, sans annoncer de coordonnées globales exactes sous Wayland.

**Clavier** : selon le [protocole officiel Layer Shell](https://github.com/swaywm/wlr-protocols/blob/master/unstable/wlr-layer-shell-unstable-v1.xml), OnDemand dépend de la politique du compositeur et ne garantit pas une entrée entièrement clavier. Démarrer en None ; une commande locale explicite `milotic-shell focus --output NOM` engage temporairement Exclusive sur cette seule surface. Tab/Maj+Tab, Entrée/Espace et Échap réutilisent les opérations Milotic. Échap, perte de focus ou retrait de sortie repassent en None. Une action d’assistance Focus passe par le même engagement natif. Aucun binding ni réglage Hyprland installé.

**Alternatives** : se contenter du focus interne Iced ou de OnDemand seul ne satisfait pas FR-008. Étendre le report de la galerie violerait FR-009 et la constitution. Changer de toolkit n’est pas retenu.

**Porte** : transport AT-SPI privé puis recette lecteur d’écran et restitution du focus réels obligatoires. Le pont existant ne prouve pas encore ces comportements multi-surfaces.

## 4. Heure et mouvement

**Décision** : `chrono =0.4.45`, fonctionnalité clock, pour calculer l’heure locale ; lecture au moins chaque seconde et au retour d’une suspension, publication seulement si HH:MM change. Source de temps remplacée par des valeurs fixes dans les tests.

**Justification** : [Local::now](https://docs.rs/chrono/latest/chrono/offset/struct.Local.html) fournit date, heure et décalage locaux ; SystemTime seul ne formate pas un fuseau local. Confirmer les changements de fuseau et de veille dans les tests d’adaptateur puis la recette. Aucun lancement périodique de commande date.

**Alternatives** : calcul UTC maison ou FFI libc non nécessaires. Pas de service de calendrier. Conserver le mouvement réduit pour cette version, sans ajouter un service portail uniquement pour activer des animations.

## 5. Composition et tokens

**Décision** : boutons Milotic existants dans une rangée défilante d’espaces à gauche, heure protégée à droite, surface compacte et aucun nouveau token. Voir les chemins précis et rôles dans [bar-ui.md](contracts/bar-ui.md).

**Justification** : la direction prescrit un chrome permanent dense et régulier, sans sacrifier la navigation ou l’accessibilité. La sélection est annoncée par texte en plus de son traitement visuel ; aucun état pressed n’est détourné pour représenter l’espace actif.

**Alternatives** : nouvelle bibliothèque de composants shell, palette ou ombre décorative rejetées. La validation artistique porte sur des candidats, pas sur ce choix documentaire seul.

## 6. Environnement et statut des vérifications

- Lecture effectuée des Cargo.toml, Cargo.lock, sources du shell, focus/sémantique Milotic, pont AccessKit de la galerie, constitution et sources visuelles.
- setup-plan exécuté : identifiant renvoyé `003-shell-bar` ; Git reste sur `master`.
- `devenv shell -- cargo metadata --locked --no-deps --format-version 1` échoue avant Cargo : écriture du runtime devenv sous `/run/user/1000` interdite.
- Nouvelle tentative avec XDG_RUNTIME_DIR isolé sous `/tmp` : échec d’écriture du verrou de fetch Nix sous `/home/monzey/.cache/nix/fetcher-locks`. Aucune dépendance résolue ou compilée par ces tentatives.
- Les métadonnées web et déclarations de dépendances ne prouvent ni MSRV effectif du graphe futur ni compatibilité compilée. Le premier jalon doit verrouiller et compiler le graphe depuis devenv.
- Aucun test logiciel, capture, recette Wayland, lecteur d’écran ou préférence système modifiée pendant ce plan.

Tous les choix de conception ont une décision documentée ; les inconnues d’exécution sont des portes de validation explicites, sans affirmation de résultat acquis.

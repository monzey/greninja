# Contrôles hors écran

## 2026-11-10 — premier incrément

- Tests CLI, horloge et surfaces écrits sur interfaces minimales : échecs fonctionnels observés avant implémentation (parse refusant Run, horloge inchangée, absence d’effets Create).
- Après implémentation, `devenv shell -- cargo test -p milotic-shell --locked` : PASS (CLI 3, horloge 1, cycle 1, intégration Milotic 1, candidat visuel 1).
- Test CLI supplémentaire `quit_roundtrip_closes_the_private_endpoint` : PASS, requête/réponse réelles sur socket privée et endpoint nettoyé, aucun bureau connecté.
- Candidats initiaux 640/1920, tiny-skia et Instrument Sans devenv, sous `target/visual-candidates/shell-bar/run-*/`. Heure figée à 12:59 ; vérification des contrastes texte/fond et texte discret/fond ≥4,5:1.
- Aide/version et absence d’affichage exécutées dans des sous-processus sans DISPLAY/WAYLAND_DISPLAY/XDG_RUNTIME_DIR/bus de session ; aucune connexion graphique.

Les tests de fuseau/veille injectent des dates avec offsets et sauts temporels ; ils ne prouvent pas encore une reprise native ou un changement de fuseau système. Le rendu 200 %, la navigation et les états dégradés complets appartiennent aux phases suivantes. Aucun candidat n’est une référence approuvée.

## Vérification finale — 2026-11-11

La suite workspace finale passe, dont 26 tests shell : accessibilité 1, interactions 3, visuel 1, CLI 5, horloge 1, focus 1, IPC 5, reprise IPC 4, intégration historique 1 et cycle des surfaces 4.
Les transports factices couvrent réponses fragmentées, EOF, reconnexion/générations, invalidation pendant lecture, panne silencieuse, réponses >1 MiB, lignes >64 KiB, débordement de file 256/257, refus et espaces nommés historiques/modernes. Les signaux SIGINT/SIGTERM visent des sous-processus de test isolés.

20 candidats finaux : `target/visual-candidates/shell-bar/run-32732/`, matrice 640/1920 × échelle 1/2 × normal/actif/focus/indisponible/débordement, heure 12:59, tiny-skia et polices devenv fixés. Les échelles sont rendues explicitement : Simulator.snapshot seul utilise une échelle fixe. Contrastes texte et texte discret ≥4,5:1, accent de focus ≥3:1 vérifiés par assertions. L’horloge opaque protège sa région du contenu défilant ; le focus révèle horizontalement le contrôle concerné. Mouvement réduit activé.
Revue représentative : normal 640/1, focus 640/2, débordement 640/1, indisponible 1920/1. Aucun chevauchement de l’horloge constaté. Aucun candidat approuvé par l’utilisateur, aucune référence galerie remplacée.

Ces résultats remplacent les limites des premiers incréments pour les scénarios automatisés uniquement ; la recette réelle reste absente.

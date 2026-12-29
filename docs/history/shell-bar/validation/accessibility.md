# Accessibilité

## 2026-11-10 — extraction et première extension

- Pont Linux extrait vers `milotic-iced`, feature optionnelle `linux-accessibility`, réutilisé par la galerie et le shell.
- Tests des opérations sémantiques existantes et transport AT-SPI isolé : PASS.
- Extension du test de transport : nom de racine « Barre Milotic — DP-1 » et horloge « 12:59 » exposée comme texte statique nommé : PASS après correction de la valeur AccessKit servant au nom AT-SPI.
- `devenv shell -- cargo test -p milotic-iced --features linux-accessibility accessibility::linux:: --locked` : 2 tests PASS, dont travailleur AT-SPI sur bus privé.

Aucun lecteur d’écran réel, focus Wayland ni cycle multi-surfaces natif vérifié. Les états actifs et les actions propres au shell restent à ajouter en US2 ; le retrait/recréation en US3.

## Vérification finale — 2026-11-11

Les extensions US2/US3 sont implémentées et leurs tests passent dans la suite workspace : noms complets distincts des libellés tronqués, état sélectionné confirmé, contrôles désactivés, racine par surface et retrait d’une racine sans retirer l’autre. Le transport AT-SPI sur bus privé vérifie noms, action Click, GrabFocus et routage vers la cible ; une cible désactivée refuse l’action. La navigation Tab/MajTab/Échap et les activations sont aussi couvertes hors écran.

Le test de transport partagé réside dans `milotic/crates/milotic-iced/src/accessibility/linux.rs` ; la galerie réexporte le pont. Aucun lecteur d’écran réel ni confirmation native Wayland validé : T030 et T039 restent ouvertes.

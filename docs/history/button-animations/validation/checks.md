# Contrôles — 2026-11-06

## Exécutés avec succès

- `devenv shell -- cargo fmt --all -- --check` : contrôle final de formatage.
- `cargo clippy --locked --workspace --all-targets -- -D warnings` dans devenv : succès.
- `cargo test --locked --workspace --all-targets` dans devenv : succès, y compris galerie, références approuvées, transport AT-SPI isolé, composants et six tests Aurora. Journal : `target/button-motion-verified.log`.
- Compléments après cette suite : tests des bornes dégénérées et du redimensionnement en cours d’effet, puis matrice de captures étendue. Journal : `target/button-motion-additional-checks.log` ; Clippy strict réexécuté avec succès.
- Matrice tiny-skia/wgpu avec métadonnées d’adaptateur et deux boutons : `target/button-motion-candidates-check.log`, puis vérification finale `target/button-motion-candidates-final.log` (activation du premier uniquement explicitement vérifiée dans la capture).
- Transport AT-SPI isolé : `target/button-accessibility-transport.log` ; mêmes vérifications incluses dans la suite complète.
- Versions existantes de Cargo.lock préservées : 26 paquets ajoutés pour le pont accessible, aucune ancienne paire nom/version supprimée.

## Corrections révélées par validation

Lignes entre bandes de lumière, masque supplémentaire à 200 %, contraste sur surface claire, cible de survol lors d’une réduction pendant sortie, héritage de focus/feedback lors d’un changement d’identité : corrigés et vérifiés. L’échec attendu de l’enveloppe et celui du remplacement d’identité ont été observés avant leur correction. Les tests d’intégration n’ont pas tous suivi un premier cycle rouge/vert avant l’adaptation.

Le premier test AT-SPI dépendait d’un chemin D-Bus système absent puis d’une activation de registre non disponible ; le test est désormais autonome et déclaré dans devenv. Ses préférences restent en mémoire et son runtime/bus sont isolés.

Un examen automatique d’autorisation a expiré avant une commande de vérification ; après séparation de l’édition locale et de la commande devenv, le nouvel essai a été autorisé et exécuté. Aucun contrôle ne reste bloqué pour cette raison.

## Non exécutés / non acquis

Approbation artistique des candidats, recette Wayland/portail réelle et annonces d’un lecteur d’écran réel. Aucun nouveau token ni référence visuelle approuvée créé. Les coches de tâches n’attestent que les contrôles effectivement exécutés.

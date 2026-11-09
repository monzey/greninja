# Milotic

## Périmètre

- Répondre en français et respecter les modifications existantes.
- Sources visuelles : `.agents/skills/brand-director/references/art-direction.md`,
  `token-contract.md` dans le même dossier et `tokens/brand.tokens.json`.
- Artefacts Spec Kit : `specs/001-component-gallery/`. Mettre à jour le plan,
  les tâches et les preuves quand la stratégie de validation change.

## Tests de l’interface

- Automatiser l’interface hors écran avec `iced_test`, sans fenêtre de bureau.
- Ne pas piloter le clavier, la souris, le focus ou les fenêtres du bureau personnel
  et ne pas modifier ses préférences système sans demande explicite de l’utilisateur.
- Tester les composants dans `milotic/crates/milotic-iced/tests/` et les parcours de galerie
  dans `milotic/apps/component-gallery/tests/`.
- Tester les compositions du shell dans `shell/tests/`, sans connexion au bureau.
- Conserver les références visuelles approuvées dans
  `milotic/apps/component-gallery/tests/visual/`. Un test ordinaire ne crée ni ne remplace
  une référence ; produire les captures candidates sous `target/` pour revue.
- Fixer le moteur de rendu, les polices, le viewport et l’échelle des tests visuels.
- Distinguer les résultats hors écran de la courte recette manuelle Linux/Wayland
  et portail. Ne cocher une tâche que pour les contrôles réellement exécutés.

## Vérification

Utiliser l’environnement `devenv shell` et les dépendances verrouillées. Exécuter
fmt, Clippy et les tests adaptés au changement. Ne pas présenter une capture
candidate comme une décision artistique approuvée.

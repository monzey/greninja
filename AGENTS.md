# Milotic

## Périmètre

- Répondre en français et respecter les modifications existantes.
- Sources visuelles : `.agents/skills/brand-director/references/art-direction.md`,
  `token-contract.md` dans le même dossier et `tokens/brand.tokens.json`.
- Le workspace contient uniquement `milotic-shell`. Les sources sont dans
  `shell/src/`. Le prototype de référence est
  `docs/design/ligne-de-nuit/prototype-source.html`.
- Mettre à jour la documentation du shell en même temps que son code.

## Tests de l’interface

- Automatiser l’interface hors écran avec `iced_test`, sans fenêtre de bureau.
- Ne pas piloter le clavier, la souris, le focus ou les fenêtres du bureau personnel
  et ne pas modifier ses préférences système sans demande explicite de l’utilisateur.
- Tester les compositions dans `shell/tests/`, sans connexion au bureau.
- Produire les captures candidates sous `target/visual-candidates/` pour revue.
- Fixer le moteur de rendu, les polices, le viewport et l’échelle des tests visuels.
- Distinguer les résultats hors écran de la courte recette manuelle Linux/Wayland
  et portail. Ne cocher une tâche que pour les contrôles réellement exécutés.

## Vérification

Utiliser l’environnement `devenv shell` et les dépendances verrouillées. Exécuter
fmt, Clippy et les tests adaptés au changement. Ne pas présenter une capture
candidate comme une décision artistique approuvée.

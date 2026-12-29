# Greninja

## Périmètre

- Répondre en français et respecter les modifications existantes.
- Sources visuelles : `.agents/skills/brand-director/references/art-direction.md`,
  `token-contract.md` dans le même dossier et `tokens/brand.tokens.json`.
- Dépendances autorisées : `tokens` → `graphics` → `ui` → `shell` ou
  `showcase` (flèche du fournisseur vers son consommateur). UI peut lire Tokens.
  Garder Tokens et Graphics compilables sans Iced ni wgpu. Garder les événements
  Hyprland, D-Bus et Wayland dans le Shell. Le prototype de référence est
  `docs/design/ligne-de-nuit/prototype-source.html`.
- Mettre à jour la documentation du shell en même temps que son code.

## Maquette → Design System → Showcase → Intégration → Vérification visuelle

1. **Maquette**. Partir du lot pertinent de `docs/design/`. Lire le handoff, le
   manifeste de mouvement s’il existe, le prototype source, les shaders et les
   images de référence. Consigner rôle, états, entrées, résultat, accessibilité et
   critères observables indépendamment du moteur. Résoudre les conflits dans la
   source concernée avec brand-director. Documenter les écarts et décisions en attente.
2. **Design System**. Rechercher une composition existante. Utiliser les rôles
   sémantiques des tokens, garder les alias et traiter les valeurs hors échelle
   dans la source de marque. Définir les poses et transitions pures dans Graphics
   ou UI avec temps injectable. Conserver les adaptations natives dans le Shell.
3. **Showcase**. Chaque token, primitive, icône, composant, matériau, shader et
   animation doit avoir une histoire navigable avant branchement métier. Mettre à
   jour le registre et les variantes dans `showcase/src/main.rs`, l’inspecteur, le
   rendu, les tests et l’inventaire du [catalogue](shell/README.md#catalogue-interactif).
   Couvrir repos, sélection, focus, survol, pression, désactivation, erreur, succès,
   interruption et mouvement réduit selon le contrat. Exposer les paramètres
   pertinents avec bornes, valeurs et réinitialisation locale.
   Partager déclencheurs, durées, courbes, délais, boucles et replis de production.
   Tester lecture, pause, reprise, rejeu, vitesse, boucle et recherche temporelle
   avec une horloge déterministe. Au repos, arrêter les demandes d’image.
4. **Intégration**. Brancher les messages métier dans `shell/src`. Séparer vues,
   transport et cycle de vie des surfaces. Vérifier les contrats historiques
   applicables dans [la synthèse](docs/history/README.md). Conserver noms, rôles,
   états et actions accessibles, focus visible, ordre clavier, contexte et valeurs
   lors des changements d’échelle. Une information essentielle exige un indice
   indépendant de la couleur et du mouvement. La réduction système est prioritaire.
5. **Vérification visuelle**. Relier chaque effet du handoff au symbole, déclencheur
   et test natifs. Comparer repos, transition et fin à temps fixe, avec mouvement
   réduit, aux maquettes du lot. Relever tout écart, contrôler le coût au repos,
   le contraste et le rendu à 100 % et 200 %. Faire revoir les captures séparément.
   Indiquer versions, environnement, états, limites et contrôles non exécutés.

## Composition

- Rassembler les constantes de shader dans `tokens/plate.wgsl` et les fonctions
  graphiques dans `graphics/src/wgsl`. Vérifier ensemble les identifiants de
  matériaux, les uniformes et les replis logiciels. Garder la création des
  pipelines, les caches et la demande de rafraîchissement dans les adaptateurs.
- Tester le workspace complet avec `--workspace --locked`. Pour le catalogue
  utiliser `cargo test -p greninja-showcase --locked` dans devenv.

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

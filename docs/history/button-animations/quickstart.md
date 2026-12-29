# Guide de validation — Button R2

Guide de reproduction de la validation R2. Les tests concernés sont adaptés à R2 ; la passe complète du workspace a réussi. Voir les résultats exacts dans `validation/r2/checks.md` ; apparence approuvée par l’utilisateur ; recette réelle ouverte. Voir [contrat](contracts/button-motion.md), [modèle](data-model.md) et [statut](validation/r2/README.md).

## Prérequis et commandes

Depuis la racine, utiliser devenv, Cargo.lock et Instrument Sans fourni par MILOTIC_SANS_DIR. Les tests iced_test restent hors écran. Conserver les workers isolés existants : aucun accès au bureau ni au bus personnel.

```sh
devenv shell -- cargo fmt --all -- --check
devenv shell -- cargo clippy --locked --workspace --all-targets -- -D warnings
devenv shell -- cargo test --locked -p milotic-iced
devenv shell -- cargo test --locked -p component-gallery --lib accessibility
devenv shell -- cargo test --locked -p component-gallery --test button_motion
devenv shell -- cargo test --locked -p component-gallery --test gallery_e2e
devenv shell -- cargo test --locked -p component-gallery --test gallery_visual
devenv shell -- cargo test --locked --workspace --all-targets
```

## Scénarios R2 attendus

1. Survoler trois positions, notamment entre les anciens huit échantillons sur un bouton large : foyer perceptible, local et mobile.
2. Activer en haut à gauche, au centre et en bas à droite ; isoler la contribution de diffusion et vérifier les origines. Presser, déplacer puis relâcher : origine au relâchement valide. Déplacer ensuite le pointeur : diffusion figée, survol mobile.
3. À trois instants du même effet, mesurer une étendue croissante avant extinction ; une simple variation globale d’intensité ne suffit pas. Clavier, action accessible et replay partent du centre ; replay sans message.
4. Dix activations à origines différentes, puis au même instant : dix actions, continuité du champ avant/après chaque interruption, mémoire bornée, extinction dans le dernier profil. Vérifier tous les profils de galerie.
5. Coins, clipping, défilement, resize, bouton étroit/large, deux instances et remplacement d’identité : confinement et indépendance. Vérifier le contraste au cumul maximal des contributions.
6. Réduction avant et pendant le mouvement : arrêt immédiat, action conservée et aucun rejeu. Après stabilisation, une seconde sans changement ni NextFrame d’animation. Conserver navigation, annulations et exposition accessible existantes.

## Captures et preuves

Les générateurs écrivent R2 dans `target/button-motion-r2-candidates/`, en conservant R1. Fixer viewport composant 640 × 360 logique, échelles 1/2, Instrument Sans, positions et temps. Conserver le comparateur galerie à 1000 × 900 physiques. Deux captures du même état doivent être identiques dans chaque moteur. Identifier tiny-skia ; pour wgpu demander réellement ce moteur et enregistrer adaptateur, format et dimensions, sans repli silencieux. L’absence d’adaptateur est un contrôle manquant.

Ne pas remplacer les références approuvées de `milotic/apps/component-gallery/tests/visual/` sans approbation explicite, ni affaiblir leur comparateur. Enregistrer les nouveaux résultats dans `validation/r2/`, y compris les échecs et contrôles manquants. Les anciennes preuves de transport accessible restent historiques ; exécuter sa régression sur le bus privé prévu par le test.

La recette native Linux/Wayland, portail et lecteur d’écran est une étape manuelle distincte. Ce guide ne l’exécute pas et n’autorise pas le pilotage automatique du bureau personnel. La revue des candidats R2 devra décider de l’apparence avant toute nouvelle référence approuvée.

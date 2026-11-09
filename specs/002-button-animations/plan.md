# Implementation Plan: Button — lumière et diffusion R2

**Branch**: `master` (branche Git réelle ; identifiant Spec Kit `002-button-animations`) | **Date**: 2026-11-06 | **Spec**: [spec.md](spec.md)

## Summary

Faire suivre le pointeur par un foyer lumineux local. À l’activation souris valide, diffuser la lumière depuis la position du relâchement, puis l’éteindre. Au clavier et via une action accessible sans coordonnées, partir du centre. Préserver la publication immédiate, les interruptions, les tokens et la réduction. Cette conception remplace le feedback centré R1 ; son apparence reste candidate.

## Technical Context

**Language/Version**: Rust stable dans devenv, édition 2024, minimum déclaré 1.88 ; enregistrer la version effectivement utilisée lors des vérifications.

**Primary Dependencies**: Iced 0.14.0, iced_core/renderer 0.14.0, iced_widget 0.14.2, iced_tiny_skia 0.14.1, iced_test 0.14.0. Conserver Cargo.lock et les features existantes. Aucune nouvelle dépendance pour R2. Le pont AccessKit/AT-SPI existant reste utilisé.

**Storage**: État éphémère privé du widget ; une seule photographie bornée du champ de diffusion précédent, jamais une liste d’activations.

**Testing**: iced_test hors écran, temps injecté, calculs privés et événements du vrai Button ; captures tiny-skia et wgpu identifiés séparément. fmt, Clippy et tests verrouillés dans devenv.

**Target Platform**: Linux/Wayland. Recette manuelle distincte ; aucun pilotage du bureau personnel.

**Project Type**: Bibliothèque de composants et galerie native.

**Performance Goals**: Action publiée pendant l’événement ; dix activations sans perte ; extinction au plus tard à la fin du profil depuis la dernière activation ; aucune demande autonome d’image au repos. Grille candidate limitée à 57 colonnes × 48 lignes, soit 2 736 valeurs et au plus 384 quads lumineux. Mesurer le coût avant de conclure à la fluidité.

**Constraints**: Signature publique inchangée ; bornes complètes du layout pour les origines ; viewport seulement pour le découpage ; arrondis, contraste et focus préservés ; réduction immédiate. Aucun shader ou mesh obligatoire.

**Scale/Scope**: Button uniquement, deux instances indépendantes, boutons larges/étroits et échelles 100/200 %. Pas de reprise du décor Aurora ni de modification des autres contrôles.

## Constitution Check

| Principe | Avant recherche | Après conception |
| --- | --- | --- |
| I. Autorité visuelle | Direction, contrat et tokens identifiés dans la spec | Conforme pour planifier : forme et progression restent candidates, revue artistique requise avant approbation. |
| II. Contrat portable | Comportement exprimé sans moteur | Contrat séparé de la grille et des primitives Iced. |
| III. Composition | Control et effets privés existants | Adaptation locale ; aucune infrastructure d’animation générale. |
| IV. Tokens | Réutiliser les rôles existants | Durée/courbe effectives de Design, couleurs et plafond de contraste existants ; aucun nouveau token implicite. |
| V. Validation et accès | Clavier, action accessible, réduction requis | Matrice R2 définie ; pont existant conservé ; résultats R1 historiques, régression R2 à réexécuter en T052 ; recette réelle distincte. |

Aucune violation ni clarification technique bloquante. Ces portes de conception passent ; les portes de livraison (tests R2, apparence et recette réelle) restent ouvertes. Sources normatives : `.agents/skills/brand-director/references/art-direction.md`, `token-contract.md` dans ce dossier, `tokens/brand.tokens.json` et `.specify/memory/constitution.md`.

## Project Structure

Documents actifs : [research.md](research.md), [data-model.md](data-model.md), [contrat](contracts/button-motion.md), [quickstart.md](quickstart.md), [statut R2](validation/r2/README.md). Ancienne conception : [archive R1](history/r1-design.md).

Sources à adapter : `milotic/crates/milotic-iced/src/components/button_effects.rs` et `components/mod.rs`. Vérifications : `milotic/crates/milotic-iced/tests/button_motion.rs`, tests privés des effets et `milotic/apps/component-gallery/tests/button_motion.rs`. Le pont dans les deux fichiers `src/accessibility.rs` est existant ; ne le modifier que si une régression démontrée le nécessite. Les références de `milotic/apps/component-gallery/tests/visual/` restent soumises à approbation explicite.

## Phase 0 — Recherche

Voir [research.md](research.md). Le feedback scalaire actuel ne peut pas porter une origine ni une progression spatiale. Les huit échantillons horizontaux actuels peuvent manquer un foyer sur un bouton large. Retenir un champ spatial borné, avec primitives communes tiny-skia/wgpu et raccord par photographie du champ courant.

## Phase 1 — Conception

### Activation et temps

Passer une origine normalisée explicite à l’activation privée. Le relâchement souris valide fournit sa position courante dans le layout complet, sans utiliser la dernière position de survol mémorisée. Clavier, action accessible et replay utilisent le centre. Ne pas déplacer la publication du message ni changer les règles d’annulation. Le replay ne publie aucune action.

Échantillonner le temps monotone une fois par mise à jour ; dessin et photographie consomment le même instant. Garder l’origine de diffusion figée après activation ; le survol continue indépendamment. Une origine normalisée suit un redimensionnement, sans dépendre du viewport.

### Champ et interruptions

Remplacer Pulse par une diffusion dont le rayon croît en distance locale jusqu’à couvrir le coin le plus éloigné, puis dont le gain s’éteint dans la durée effective du profil. Les proportions de croissance/extinction restent des choix artistiques candidats, à consigner dans les preuves.

Lors d’une interruption, échantillonner uniquement le champ de diffusion actuellement visible aux mêmes nœuds que le rendu. Remplacer l’ancienne photographie par ce champ. Raccorder continûment cette photographie à la nouvelle diffusion avec un poids allant de zéro à un ; au déclenchement, le champ reste identique et la nouvelle contribution commence à zéro. En fin de profil, photographie et nouvelle diffusion valent zéro. Une première activation sans photographie utilise directement la nouvelle diffusion. Aucun historique ni file d’effets.

Prévoir au plus 57 × 48 flottants persistants (10 944 octets de valeurs). Un tampon temporaire de même taille est acceptable pour remplacer la photographie sans altérer sa lecture. Rééchantillonner en coordonnées normalisées lors d’un redimensionnement. Le survol et l’état pressed ne font pas partie de la photographie. Leur somme avec la diffusion est bornée avant application du plafond de contraste existant.

### Rendu et profils

Conserver fond, lumière, contenu puis focus. Grille horizontale de 57 nœuds : 56 intervalles répartis en huit portions de sept intervalles, chacune avec au plus huit stops. Au plus 48 bandes verticales. Chaque portion découpe le même quad arrondi complet ; ne pas introduire de petits arrondis ou de coutures entre tuiles. Les subdivisions sont techniques et candidates, pas des tokens de marque. Vérifier leur qualité et leur coût avant intégration finale.

Réutiliser durée/courbe résolues par Design : défaut candidat `motion.duration.feedback` et `motion.easing.standard`. Les trois durées et deux courbes proposées par la galerie doivent rester effectives. Réduction, désactivation, changement d’identité ou de génération suppriment immédiatement la diffusion ; conserver les états statiques et ne pas rejouer le passé. Au repos, arrêter les demandes NextFrame.

### Intégration et validation

Remplacer le test R1 qui exige le même centre souris/clavier. Couvrir trois origines souris, le relâchement après déplacement, trois instants de propagation, le déplacement post-clic indépendant, le centre clavier/accessibilité/replay, dix interruptions à origines différentes et au même instant, la continuité du champ, le contraste cumulé et les limites de mémoire. Tester également bouton large entre les anciens huit échantillons, coins, viewport, resize, deux instances, réduction et une seconde au repos.

Isoler la diffusion du survol dans les comparaisons : une différence d’image globale ne prouve pas l’origine du feedback. Captures R2 dans `target/button-motion-r2-candidates/`, avec paramètres et adaptateur enregistrés de nouveau. Les preuves et captures R1 ne valident pas R2.

Le prochain `$speckit-tasks` doit conserver l’historique des tâches exécutées et ajouter le travail R2 ; les anciennes coches ne valent pas réussite des nouveaux critères. Réaligner les liens de suivi de la galerie 001 lorsque les tâches et preuves R2 seront produites. Aucune implémentation ni génération de tâches pendant cette phase.

## Complexity Tracking

Aucune dérogation. L’unique photographie bornée est nécessaire à la continuité quand l’origine change. Pas de nouveau framework, dépendance, connexion système ou boucle permanente par bouton.

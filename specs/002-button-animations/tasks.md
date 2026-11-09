# Tasks: Button — lumière et diffusion R2

**Input** : [spec.md](spec.md), [plan.md](plan.md), [research.md](research.md), [data-model.md](data-model.md), [contrat](contracts/button-motion.md), [quickstart.md](quickstart.md) et `.specify/memory/constitution.md`.

**Tests** : requis par les scénarios, critères mesurables et FR-011. Ajouter les vérifications avant les corrections et constater leur échec pertinent. Réutiliser les suites existantes, sans tests miroir inutiles.

**Historique** : la liste R1 est conservée intégralement dans [history/r1-tasks.md](history/r1-tasks.md), avec T001–T029 cochées et T030–T033 ouvertes. Ces coches ne valident pas R2. La liste active poursuit les identifiants à T034. Les obligations encore ouvertes T030/T031/T032/T033 sont respectivement reprises par T056/T057/T058/T059 ; elles ne sont pas déclarées réalisées. Ne pas exécuter les anciennes instructions de feedback centré ou approuver les candidats R1 refusés.

**Format** : chemins relatifs à la racine ; `[P]` signale des fichiers indépendants après satisfaction des prérequis. Cocher seulement après exécution réelle. Aucun pilotage du bureau personnel.

## Phase 1: Setup — préparer la révision

- [X] T034 Enregistrer l’état initial R2, les modifications à préserver, les versions effectivement disponibles dans devenv et les paramètres des workers dans `specs/002-button-animations/validation/r2/environment.md` ; conserver Cargo.lock et les références, ne pas ajouter de dépendance ni ouvrir de fenêtre.

## Phase 2: Foundational — contrat spatial commun

**But** : fournir aux histoires un calcul spatial borné et un temps commun. Dépend de T034.

- [X] T035 Définir dans `milotic/crates/milotic-iced/src/components/button_effects.rs` les types privés d’origine et de photographie, en respectant « Position normalisée finie dans [0,1]², calculée depuis le layout complet ; centre pour activation sans coordonnées. », « Au plus 57 × 48 intensités du champ de diffusion visible, dimensions d’échantillonnage et poids de raccord ; une seule photographie persistante. » et « aucun journal de clics » ; conserver la signature publique Button et les états existants.
- [X] T036 Adapter le calcul commun du champ et des portions de gradient dans `milotic/crates/milotic-iced/src/components/button_effects.rs` : 57 nœuds horizontaux, huit portions de sept intervalles, au plus 48 bandes et 384 quads lumineux ; chaque portion découpe le quad arrondi complet. Tester dimensions nulles/non finies sans dessin ni division invalide, coordonnées/couleurs bornées, absence de couture et limites de taille ; garder les mêmes nœuds pour photographie et dessin et le même temps échantillonné par mise à jour.

**Checkpoint** : primitives communes tiny-skia/wgpu finies et état borné, sans rendre les paramètres techniques normatifs pour la marque.

## Phase 3: User Story 1 — Confirmer chaque activation (P1)

**But** : diffusion depuis le relâchement souris, centre sans coordonnées, action immédiate et interruptions continues.

**Test indépendant** : trois clics en haut à gauche/centre/bas à droite, puis Entrée/Espace/action accessible ; vérifier origine, croissance à trois instants, extinction et compte exact des actions, en isolant la diffusion du survol.

- [X] T037 [P] [US1] Remplacer dans `milotic/crates/milotic-iced/tests/button_motion.rs` l’exigence R1 de centre identique souris/clavier par les trois origines R2 ; couvrir press-déplacement-release, déplacement/sortie post-clic sans déplacement de diffusion, centre Entrée/Espace/action accessible, dix actions immédiates par mode et zéro pour annulation/désactivation/répétition ; conserver signature et focus (FR-003/004/009/012, SC-001/002/008).
- [X] T038 [P] [US1] Ajouter les tests privés à temps contrôlé dans `milotic/crates/milotic-iced/src/components/button_effects.rs` : rayon/étendue croissants à trois instants, extinction, dix interruptions à origines différentes et au même instant ; comparer le champ avant/après au même temps/nœuds, borner la photographie à 2 736 valeurs persistantes et le tampon temporaire à la même taille, vérifier chaque profil et le dernier délai d’extinction (FR-005/013, SC-003/009). Mesurer l’étendue sur la contribution lumineuse par rapport au rendu sans effet : fixer et documenter un seuil identique aux trois instants, puis vérifier une surface éclairée strictement croissante pendant la propagation ; la seule croissance du rayon mathématique ne suffit pas.
- [X] T039 [US1] Remplacer Pulse dans `milotic/crates/milotic-iced/src/components/button_effects.rs` par « Origine figée, début monotone, durée/courbe effectives, rayon croissant en distance locale et gain d’extinction ; contribution nulle à la fin. » ; portée jusqu’au coin le plus éloigné, première contribution visible dès le premier instant avancé, sans simple pulsation d’intensité ; consigner les proportions candidates dans `specs/002-button-animations/validation/r2/design-decisions.md`.
- [X] T040 [US1] Implémenter dans `milotic/crates/milotic-iced/src/components/button_effects.rs` la photographie du seul champ de diffusion courant et son raccord continu vers la nouvelle diffusion ; « Le champ composé est identique avant/après interruption à temps et dimensions constants. » ; exclure survol/pressed de la photographie, remplacer sans liste ni file, rééchantillonner en coordonnées normalisées au resize et faire passer T038.
- [X] T041 [US1] Passer l’origine explicite aux quatre chemins d’activation de `milotic/crates/milotic-iced/src/components/mod.rs` : position courante du relâchement souris valide dans le layout complet, centre clavier/opération accessible/replay ; ne pas utiliser le pointeur mémorisé, déplacer la publication immédiate, changer les annulations ou publier une action de replay ; composer fond/lumière/contenu/focus et faire passer T037.
- [X] T042 [US1] Étendre `milotic/apps/component-gallery/tests/button_motion.rs` avec activations alternées, replay centré sans message, dix clics à positions différentes, deux instances, suppression, resize et viewport partiel ; vérifier origine relative inchangée, croissance puis extinction, confinement et absence d’état partagé (FR-010/011/013, SC-007/008/009).
- [X] T043 [US1] Exécuter les tests privés, composant et galerie US1 dans devenv ; enregistrer commandes, résultats et preuves isolant la diffusion dans `specs/002-button-animations/validation/r2/activation.md`, sans réutiliser les réussites R1 comme preuves R2.

**Checkpoint** : diffusion R2 testable isolément ; réduction US3 obligatoire avant livraison de ce MVP technique.

## Phase 4: User Story 3 — Utiliser le bouton sans mouvement (P1)

**But** : annuler immédiatement diffusion et photographie, conserver états/action/focus et arrêter les redraws.

**Test indépendant** : appliquer réduction avant et pendant diffusion/raccord, réautoriser puis attendre une seconde ; actions conservées, aucun rejeu et aucune demande autonome d’image au repos.

- [X] T044 [P] [US3] Étendre `milotic/crates/milotic-iced/tests/button_motion.rs` pour réduction en cours de raccord, application dès diff sans tick, désactivation, identité et génération ; vérifier suppression immédiate du champ/photographie, état statique, focus et absence de rejeu, trois durées/deux courbes et NextFrame→Wait puis une seconde au repos (FR-007/008/010, SC-004/005).
- [X] T045 [P] [US3] Actualiser les parcours injectés de préférences dans `milotic/apps/component-gallery/tests/button_motion.rs` avec diffusion R2 et interruptions ; couvrir Reduce/Unknown/NoPreference, priorité système sur autorisation locale, reset et replay, sans toucher aux préférences du bureau (FR-007/011, SC-005).
- [X] T046 [US3] Adapter `milotic/crates/milotic-iced/src/components/button_effects.rs` et `milotic/crates/milotic-iced/src/components/mod.rs` pour « annuler la diffusion et sa photographie immédiatement », stabiliser les états statiques et cesser les demandes d’image à fin/annulation/réduction ; conserver Design.reduced et les mécanismes portail/identité existants, faire passer T044/T045.
- [X] T047 [US3] Exécuter les contrôles US3 dans devenv et consigner la priorité effective, l’arrêt immédiat et les demandes d’image dans `specs/002-button-animations/validation/r2/reduced-motion.md` ; distinguer préférences injectées et portail réel.

## Phase 5: User Story 2 — Identifier la zone survolée (P2)

**But** : foyer perceptible suivant la souris, décroissance locale, transitions continues et état immobile stable.

**Test indépendant** : trois positions dont une entre les anciens huit échantillons sur bouton large, dix sorties/retours, puis une seconde immobile ; foyer localisable, layout/focus stables et absence de NextFrame après stabilisation.

- [X] T048 [P] [US2] Étendre `milotic/crates/milotic-iced/tests/button_motion.rs` avec trois foyers mesurables sur boutons large/étroit, décroissance à distance, dix inversions, focus/pression simultanés, réduction statique et une seconde immobile ; distinguer le champ de survol de la diffusion figée (FR-002/005/008/009, SC-003/004/009). Localiser le maximum de contribution lumineuse par rapport au rendu sans effet, avec une tolérance d’un pas de grille par axe autour du pointeur ; fixer et documenter le seuil de mesure, vérifier la décroissance à distance et ne pas accepter un champ uniforme comme foyer local.
- [X] T049 [P] [US2] Actualiser les scénarios de survol de `milotic/apps/component-gallery/tests/button_motion.rs` pour trois positions, coins, viewport/défilement, resize et échelles 1/2 ; vérifier que la lumière suit le pointeur sans déplacement du layout et sans déplacer la diffusion déclenchée (FR-002/009/011, SC-006/007/009).
- [X] T050 [US2] Ajuster le foyer et le raccord du survol dans `milotic/crates/milotic-iced/src/components/button_effects.rs` en réutilisant Transition, dernière position de sortie et Design résolu ; garder « indépendant de la diffusion », visibilité sur bouton large, décroissance locale, continuité aux inversions et confinement arrondi ; faire passer T048/T049, tracer réglages candidats dans `specs/002-button-animations/validation/r2/design-decisions.md` sans nouveau token implicite.
- [X] T051 [US2] Exécuter les contrôles US2 et documenter localisation des trois foyers, inversions et repos dans `specs/002-button-animations/validation/r2/hover.md` ; si le rendu manque le foyer, corriger la subdivision candidate avec mise à jour du plan avant validation finale.

## Phase 6: Polish & Cross-Cutting Concerns

- [X] T052 Vérifier le cumul survol/diffusion/pressed et le plafond d’opacité dans `milotic/crates/milotic-iced/src/components/button_effects.rs` ; conserver contraste texte/surface d’au moins 4,5:1 dans les compositions sRGB et linéaire, focus et contenu non masqués ; réexécuter les tests sémantiques accessibles de `milotic/crates/milotic-iced/tests/button_motion.rs` et le transport isolé de `milotic/apps/component-gallery/src/accessibility.rs`, consigner résultats/limites dans `specs/002-button-animations/validation/r2/accessibility.md` sans connexion au bus personnel.
- [X] T053 Adapter le générateur de `milotic/apps/component-gallery/tests/button_motion.rs` pour produire les candidats R2 dans `target/button-motion-r2-candidates/` sans écraser R1 : repos, trois survols, focus, pressed, trois origines et trois instants de propagation, fin, disabled, reduced, deux instances et boutons étroit/large ; fixer Instrument Sans, viewport 640 × 360 logique, échelles 1/2, temps et positions, tiny-skia puis wgpu réel sans repli silencieux ; comparer deux rendus identiques par état et enregistrer adaptateur/format/coût observé et maximum de primitives dans `specs/002-button-animations/validation/r2/rendering.md`. Documenter le seuil fixe de contribution lumineuse et les tolérances utilisés par les tests d’étendue et de localisation ; conserver le même seuil aux trois instants et mesurer séparément survol et diffusion par rapport au rendu sans effet. Ces mesures ne remplacent pas la revue artistique de perceptibilité.
- [X] T054 Exécuter `milotic/apps/component-gallery/tests/gallery_visual.rs` avec références et SHA256SUMS intacts, viewport existant 1000 × 900 physiques ; consigner divergences sans ignorer ni affaiblir le comparateur dans `specs/002-button-animations/validation/r2/rendering.md`, et actualiser le suivi dans `specs/001-component-gallery/plan.md`, `specs/001-component-gallery/tasks.md` et `specs/001-component-gallery/validation/button-animations.md`.
- [X] T055 Exécuter dans devenv fmt, Clippy et les commandes verrouillées de `specs/002-button-animations/quickstart.md`, incluant régressions des autres contrôles et Aurora ; enregistrer commandes exactes, versions, succès/échecs et contrôles manquants dans `specs/002-button-animations/validation/r2/checks.md` ; corriger puis rejouer les contrôles affectés, sans qualifier les anciens résultats de nouvelles réussites. Les échecs fonctionnels restent bloquants. Les seules divergences visuelles intentionnelles avec les références existantes peuvent rester ouvertes jusqu’à T056–T057, après documentation en T054 ; ne pas les masquer ni les qualifier de réussite. La clôture exige un comparateur réussi après traitement des références approuvées.
- [X] T056 Présenter les candidats concrets R2 et leurs résultats à la revue brand-director puis recueillir l’approbation artistique explicite ; résoudre foyer, portée, dégradé, extinction et profils de `specs/002-button-animations/spec.md` dans `specs/002-button-animations/validation/r2/design-decisions.md` ; les candidats R1 refusés ne sont pas recevables, toute correction impose de rejouer les contrôles affectés et tout rôle manquant doit être résolu avant approbation. Reprend l’obligation ouverte T030.
- [X] T057 Après T056 seulement, appliquer les éventuelles références explicitement approuvées dans `milotic/apps/component-gallery/tests/visual/` et `SHA256SUMS`, puis réexécuter `milotic/apps/component-gallery/tests/gallery_visual.rs` ; consigner résultat ou absence de remplacement nécessaire dans `specs/002-button-animations/validation/r2/rendering.md`. Un test ordinaire ne crée ni ne remplace les références. Reprend T031.
- [ ] T058 Documenter et recueillir la recette réellement effectuée Linux/Wayland/Hyprland, portail et lecteur d’écran dans `specs/002-button-animations/validation/r2/manual-wayland.md` : navigation, confort, priorité système, noms/rôles/états/actions et versions ; aucun pilotage ni changement des préférences du bureau sans demande explicite, laisser ouverte si non exécutée. Reprend T032.
- [ ] T059 Consolider la couverture FR-001–FR-013 et SC-001–SC-009 dans `specs/002-button-animations/validation/r2/README.md`, relier ce statut depuis `specs/002-button-animations/validation/README.md`, actualiser `specs/002-button-animations/quickstart.md` et le statut de `specs/002-button-animations/spec.md` ; préserver les archives et ne déclarer terminé qu’après résolution des échecs, accès et décisions artistiques. Reprend T033.

## Dependencies & Execution Order

```text
T034 → T035 → T036
  → US1 : (T037 || T038) → T039 → T040 → T041 → T042 → T043
  → US3 : (T044 || T045) → T046 → T047
  → US2 : (T048 || T049) → T050 → T051
  → T052 → T053 → T054 → T055 → T056 → T057 → T059
                                      └→ T058 ──────────┘
```

Chaque histoire a un critère isolé ; l’ordre d’intégration est séquentiel car les implémentations écrivent les mêmes fichiers. US3 valide la nouvelle diffusion US1 ; US2 vérifie aussi la réduction du foyer. T059 exige T057 et T058, ainsi que toutes les preuves précédentes. Les défauts fonctionnels doivent être résolus avant approbation ; une divergence visuelle attendue n’autorise pas à ignorer le comparateur. Si T056 demande une correction, reprendre les tâches et contrôles affectés avant T057. Une validation inaccessible reste ouverte avec sa raison exacte.

## Parallel Examples

Ces exemples n’autorisent ni ne demandent de lancer des agents.

- US1 après T036 : T037 (tests d’intégration composant) et T038 (tests privés dans le module d’effets), fichiers distincts. Attendre les deux avant T039.
- US3 après T043 : T044 (composant) et T045 (galerie). Attendre les deux avant T046.
- US2 après T047 : T048 (composant) et T049 (galerie). Attendre les deux avant T050.

Ne pas paralléliser deux modifications de `components/mod.rs`, `button_effects.rs` ou de la même suite. Les commandes de validation et mutations de références restent séquentielles.

## Implementation Strategy

1. Préparer le contexte et les fondations sans réinitialiser le projet.
2. Construire US1 puis appliquer la garde US3 pour le MVP technique : action immédiate, diffusion à la bonne origine et réduction. Valider indépendamment ; aucune livraison animée sans US3.
3. Renforcer US2 pour satisfaire la demande complète de lumière suivant la souris.
4. Exécuter validation croisée, produire des candidats reviewables, puis recueillir l’approbation artistique ; préserver l’historique et les références tant qu’aucune décision explicite ne les remplace.
5. Clôturer seulement avec preuves et recette requises. Ne pas confondre planification, implémentation, tests et approbation.

## Traçabilité et décompte

| Groupe | Tâches | Nombre | Couverture principale |
| --- | --- | --- | --- |
| Setup/fondations | T034–T036 | 3 | FR-001/006/009/010 |
| US1 (P1) | T037–T043 | 7 | FR-001/003/004/005/009/010/011/012/013 ; SC-001/002/003/007/008/009 |
| US3 (P1) | T044–T047 | 4 | FR-007/008/009/010/011/012 ; SC-004/005 |
| US2 (P2) | T048–T051 | 4 | FR-001/002/005/006/008/009/011 ; SC-003/004/006/007/009 |
| Transversal | T052–T059 | 8 | FR-006/009/011/012 ; SC-006 et consolidation de tous les critères |

Total actif : **26 tâches** (décompte initial : toutes ouvertes) ; **6 tâches [P] en trois paires**. Historique R1 séparé : 33 tâches dont 29 cochées et 4 ouvertes, leurs obligations restantes étant reprises explicitement ci-dessus. Aucune tâche R2 n’est accomplie par la génération de cette liste.

## État après implémentation R2 — 2026-11-06

T034–T055 réalisées : preuves dans `validation/r2/`, passe complète finale réussie. T056 reste ouverte pour approbation artistique des candidats concrets ; T057 attend cette décision, aucune référence remplacée. T058 non exécutée : aucun pilotage du bureau. T059 dispose d’une couverture provisoire mais attend ces portes pour clôture. Les archives et anciennes coches R1 restent intactes.

## Accord utilisateur avant commit — 2026-11-06

T056 réalisée : l’utilisateur approuve explicitement le rendu R2 présenté (« oui c’est tout bon »). Aucun remplacement de référence prévu ; T057 est vérifiée après cet accord. T058 et la clôture T059 restent ouvertes, la recette réelle n’ayant pas été exécutée.

T057 réalisée après accord : `devenv shell -- cargo test --locked -p component-gallery --test gallery_visual compare_approved_visual_references` réussit (code 0), références inchangées. 24 tâches réalisées ; seules T058 et T059 restent ouvertes.

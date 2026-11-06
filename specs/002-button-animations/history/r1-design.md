# Conception antérieure à R2 — archive

Textes conservés avant réalignement du plan. Ces documents et leurs résultats ne valident pas R2.

## plan.md

````markdown
# Implementation Plan: Animations du Button réutilisable

**Branch**: `master` (branche Git réelle ; identifiant logique Spec Kit : `002-button-animations`) | **Date**: 2026-11-06 | **Spec**: [spec.md](spec.md)

**Input**: `specs/002-button-animations/spec.md`

## Summary

Activer par défaut un éclairage local au pointeur et une confirmation d’activation centrée sur chaque Button compatible. Conserver la signature publique, les messages immédiats, le focus et les règles d’annulation. Étendre uniquement le chemin Button du contrôle existant avec un état local et une enveloppe interruptible ; réutiliser les transitions et tokens existants. Dessiner les effets avec les primitives natives communes aux deux moteurs, sans recopier la scène Aurora ni introduire de shader obligatoire.

## Technical Context

**Language/Version**: Rust stable fourni par devenv, édition 2024, minimum déclaré 1.88. La version réellement exécutée devra être enregistrée à l’implémentation.

**Primary Dependencies**: Iced 0.14.0 ; sources transitives verrouillées : iced_core/renderer 0.14.0, iced_widget 0.14.2, iced_tiny_skia 0.14.1. Conserver Cargo.lock et les features existantes advanced, wgpu, tiny-skia. Aucune nouvelle crate ni feature prévue pour les animations ; les besoins d’accessibilité seront déterminés par T002 avant l’implémentation et pourront nécessiter une mise à jour explicite du plan et des tâches.

**Storage**: État éphémère dans l’arbre du widget, jamais dans un stockage persistant. Tokens existants dans `tokens/brand.tokens.json`.

**Testing**: iced_test 0.14.0 hors écran, tests d’événements et opérations, tests de mouvement à temps injecté, rendu tiny-skia déterministe et vérification wgpu séparée. fmt, Clippy et tests Cargo verrouillés dans devenv.

**Target Platform**: Linux/Wayland ; recette Hyprland distincte des validations hors écran. Aucun pilotage du bureau personnel par les tests.

**Project Type**: Bibliothèque de composants et galerie native de démonstration.

**Performance Goals**: Publication dans le traitement de l’événement valide, dix interruptions sans action perdue, aucune demande autonome d’image au repos. Primitives bornées par une subdivision fixe, sans allocation croissant avec l’historique des activations. Mesurer le coût réel avant toute affirmation de fluidité.

**Constraints**: Réduction système prioritaire ; système inconnu conserve la politique existante de réduction prudente. Rendu sans coordonnées ou dimensions fixes d’Aurora ; coins, viewport, défilement et échelles respectés. Capture candidate distincte d’une référence approuvée.

**Scale/Scope**: Button existant et ses usages compatibles, deux instances indépendantes, échelles 100 % et 200 % déjà couvertes par la galerie. Pas d’aurore, de particules, d’animation de panneau, de nouveau framework ni de refonte des autres composants.

## Constitution Check

*Contrôle avant recherche et après conception ; aucun amendement ni dérogation introduit.*

| Principe | Avant recherche | Après conception |
| --- | --- | --- |
| I. Autorité visuelle | Sources identifiées dans la spec | Conforme au stade plan : les profils candidats sont tracés dans research.md ; intensité et forme restent à valider, sans approbation implicite. |
| II. Contrat portable | Comportement indépendant du framework | Contrat public séparé de l’état et du rendu Iced. Aucune technique GPU imposée au contrat. |
| III. Composition | Control et Transition existent | Capacité privée propre au Button ; pas de framework d’effets ni d’état de galerie dans l’API. |
| IV. Tokens | Réutilisation obligatoire | Profils et couleurs existants ; aucune valeur artistique nouvelle enregistrée. Tout rôle manquant doit passer par brand-director avant intégration finale. |
| V. Validation et accès | Clavier, réduction et revue requis | Matrice hors écran définie ; contrôle des sémantiques accessibles et limites explicites requis. Leur absence ne bénéficie pas du report de la première galerie. |

Les choix techniques des animations permettent de préparer les tâches. La faisabilité de l’exposition accessible reste à établir par T002 avant l’implémentation ; toute adaptation nécessaire doit être reflétée dans le plan et les tâches avant de poursuivre. Les portes de livraison restent à exécuter : résolution artistique, preuves fonctionnelles et visuelles, accessibilité du contrat réutilisable, recette réelle Linux/Wayland. Une limite d’accessibilité constatée interdit de déclarer FR-012 entièrement satisfait ; la documenter ne remplace pas sa correction.

## Project Structure

### Documentation (this feature)

```text
specs/002-button-animations/
├── spec.md
├── plan.md
├── research.md
├── data-model.md
├── quickstart.md
├── contracts/button-motion.md
├── checklists/requirements.md
└── validation/README.md
```

`tasks.md` sera produit par `$speckit-tasks`.

### Source Code (repository root)

```text
crates/milotic-iced/src/
├── components/button.rs
├── components/mod.rs
├── components/button_effects.rs       # capacité privée à créer
├── focus.rs
├── motion.rs
└── tokens.rs
crates/milotic-iced/tests/
├── components.rs
├── motion.rs
└── button_motion.rs                  # tests du vrai Button à créer
apps/component-gallery/src/
├── gallery.rs
├── session.rs
└── catalogue.rs
apps/component-gallery/tests/
├── button_motion.rs                  # parcours à créer
├── support/mod.rs
├── gallery_visual.rs
└── visual/                          # références approuvées à conserver
```

**Structure Decision**: Garder Control générique et ses règles de publication. Une configuration privée, activée uniquement par `button(...)`, ajoute les effets à son état et à son dessin. Les autres constructeurs conservent leur comportement. Ajouter à Interaction un état Button optionnel si nécessaire, sans remplacer son tag ni perdre le focus lors des reconstructions à identité stable ; un changement d’identifiant annule effets, armement, requêtes natives et ancien focus. Isoler calcul de lumière et enveloppe dans un module privé court ; aucune généralisation multi-composants.

## Phase 0 — Recherche

Résultats et alternatives : [research.md](research.md). Les sources verrouillées montrent que les gradients core sont linéaires et que tiny-skia ignore les meshes bas niveau. Le rendu retenu utilise des bandes de quads à gradients linéaires pour approximer un champ lumineux local, limité à l’intérieur du rectangle arrondi. Une fonction géométrique unique sert aux deux moteurs. Le découpage rectangulaire seul ne définit pas les coins : conserver la forme arrondie native du quad complet dans chaque bande, sans recalculer le rayon à partir du viewport. Chaque bande découpe le même quad arrondi complet : les bornes et le rayon restent ceux du bouton, et seuls les pixels de la bande sont composés. Ce choix évite les lignes dues à l’antialiasing de quads minces séparés. Fixer la subdivision comme paramètre technique, vérifier sa qualité et son coût ; ne pas présenter l’approximation comme une reproduction exacte du shader.

## Phase 1 — Conception

### État, activation et temps

Voir [data-model.md](data-model.md). Ajouter le feedback aux deux branches qui publient réellement l’action (relâchement souris valide et relâchement clavier valide). Le message part sans attendre le feedback. Temps monotone échantillonné une fois par mise à jour ; draw consomme cet échantillon, sans nouvel appel indépendant à elapsed. Extraire les calculs temporels en fonctions recevant explicitement le temps pour les tests ; aucune API d’horloge destinée aux applications. Tester directement l’enveloppe privée dans un bloc `#[cfg(test)]` de `components/button_effects.rs`. Les suites d’intégration dans `tests/` vérifient le comportement du vrai Button (événements, messages, rendu et demandes d’images) sans accéder aux fonctions privées.

Réutiliser Transition pour le survol. Le feedback est une enveloppe unique : depuis l’intensité actuellement visible vers son pic, puis extinction, dans la durée totale du profil. À chaque nouvelle activation, rééchantillonner la valeur, remplacer le trajet restant et ne jamais remettre brutalement l’intensité à zéro ou à un. Si déjà au pic, prolonger le pic jusqu’à la nouvelle phase d’extinction ; aucune action ni effet en file. Les proportions de phases sont des décisions de mouvement candidates à consigner avant approbation.

À diff, désactivation, changement de génération et réduction : supprimer immédiatement le feedback et stabiliser le survol selon l’état courant ; ne pas attendre un futur timer pour appliquer la réduction. Au retour du mouvement, ne pas rejouer des activations passées. Les opérations de focus conservent leur sens ; une perte de focus annule l’armement clavier, pas une action déjà publiée.

### Rendu et profils

Dessiner fond, lumière intérieure, contenu, puis contour de focus ; refactorer le fond opaque du contenu Button si nécessaire pour ne pas masquer l’effet. Aucun éclairage au-dessus du libellé. La capacité Button ne double pas le lavis générique de Control. Calculer la position normalisée du pointeur et le centre du feedback dans les bornes complètes du layout courant. Utiliser l’intersection avec le viewport uniquement pour déterminer la visibilité et découper le rendu, sans recalculer la forme arrondie à partir de cette intersection. Le centre de feedback vient du layout complet, jamais du point de clic.

Profils candidats : `motion.duration.feedback` et `motion.easing.standard` pour les deux effets courts ; les commandes de durée/courbe de galerie doivent continuer à produire un essai effectif et identifiable. Par défaut, Design conserve ces chemins ; les essais utilisent ses valeurs résolues. Tester tous les profils proposés par la galerie, pas uniquement le défaut. La réduction supprime le mouvement temporel mais conserve les états statiques de survol, pression et focus.

### Intégration et validation

Contrat : [contracts/button-motion.md](contracts/button-motion.md). Guide : [quickstart.md](quickstart.md). Réutiliser le suivi portail existant dans l’application ; le composant consomme `Design.reduced`, sans nouvelle connexion D-Bus ni subscription périodique par bouton. Traiter les reconstructions et le replay existant sans fausse émission d’action.

Les tests du vrai Button doivent compléter ceux de Control avec Space. Capturer mêmes instants, viewport, moteur, polices et échelle. Tester l’identité du feedback centré sur clics gauche/droite et clavier avec un même état de focus/survol, puis tester séparément les différences dues au halo du pointeur. Vérifier les bornes arrondies, deux boutons, redimensionnement, défilement, annulations et tous les états réduits.

Ne pas modifier les références ordinaires pour faire passer un test. Les différences intentionnelles de Button restent des différences attendues à examiner ; conserver le test de référence actif jusqu’à une décision explicite. Une implémentation dont le comparateur échoue n’est pas entièrement validée. L’évolution affecte aussi l’ancienne galerie : lors de l’implémentation, compléter ses plan/tâches/preuves si sa stratégie ou son statut de validation change, sans réécrire les travaux existants.

Audit accessibilité préalable (T002) : identifier le mécanisme disponible pour exposer noms, rôles, états et actions aux technologies d’assistance et établir sa faisabilité dans la pile actuelle. Si une adaptation ou dépendance manque, mettre à jour ce plan et décomposer T026 avant l’implémentation, sans réduire FR-012 ni la constitution. Inventorier noms, rôles, états et actions réellement exposés par Button ; préserver les mécanismes existants et corriger tout manque requis par FR-012, sans prétendre qu’une opération interne de focus équivaut à une exposition aux lecteurs d’écran. Consigner résultat et limites dans les preuves, avec la recette manuelle séparée.

## Complexity Tracking

Aucune violation constitutionnelle justifiée. Un module privé est motivé par le champ lumineux et l’enveloppe propres à Button ; pas de nouvelle dépendance pour les animations, de moteur shader ou de système d’animation global. Les éventuelles adaptations d’accessibilité sont à déterminer et justifier par T002 avant l’implémentation.

## Résultat de T002 — adaptation d’accessibilité

Audit : [accessibility.md](validation/accessibility.md). La pile verrouillée ne porte pas d’arbre accessible natif. La voie implémentée est une collecte sémantique par Operation::custom, suivie d’un adaptateur Linux AccessKit/AT-SPI et d’un routage des actions vers le runtime de l’application. La signature Button reste inchangée ; la connexion native appartient à l’adaptation applicative, pas à un timer par bouton. Dépendances compilées et verrouillées : accesskit 0.25.2, accesskit_unix 0.24.1 (Tokio), Tokio 1.54.1 et zbus 5.19.0 pour le test. La résolution ajoute 26 paquets sans supprimer de version précédemment verrouillée ; iced_test 0.14.0 est également déclaré en dev-dependency de la bibliothèque. Le transport isolé est vérifié, sans connexion de test au bus personnel. T026 détaille collecte, transport et tests ; sa réussite est une porte de livraison. Les preuves de compilation, schéma, opérations et transport sont dans validation/accessibility.md ; elles ne remplacent pas une recette avec lecteur d’écran réel.

## Ajustements vérifiés pendant l’implémentation

- Ajouter `crates/milotic-iced/src/accessibility.rs` et `apps/component-gallery/src/accessibility.rs` pour les opérations sémantiques et le pont Linux ; l’API Button reste inchangée.
- Déclarer dbus et at-spi2-core dans devenv, avec chemins de configuration fournis à un test sur bus isolé et GSettings en mémoire. Les tests ordinaires de galerie utilisent Gallery::default sans lancer le pont natif.
- Le plafond d’opacité vient de color.accent.quiet et est réduit si nécessaire pour conserver 4,5:1 entre texte et surface éclairée, en composition sRGB comme linéaire. Aucun nouveau token.
- Les captures utilisent au plus 48 bandes de quads arrondis complets ; les mêmes primitives sont rendues par tiny-skia et wgpu. L’écart toléré entre rendu complet et partiellement découpé est d’une unité RGBA8 pour l’arrondi tiny-skia ; deux captures au même état/viewport restent comparées exactement.
- La matrice ajoute deux instances et un bouton étroit ; un test vérifie un redimensionnement pendant le feedback. Un test de remplacement d’identité a révélé un héritage d’ancien focus/feedback : il a été corrigé dans diff.

````

## research.md

````markdown
# Recherche — Animations du Button

Date : 2026-11-06. Recherche sur le code du projet, sources Cargo verrouillées disponibles localement et documentation officielle. Aucune mesure de rendu ni exécution de tests nouvelle dans cette phase.

## 1. Réutiliser le contrat d’interaction

**Decision**: Garder `button(...)` et Control ; n’activer la capacité privée d’effets que depuis le constructeur Button, par défaut.
**Rationale**: `components/button.rs` compose un contenu et Control ; `components/mod.rs` publie déjà au relâchement valide et sert aussi au Switch, Slider et Text Input. Ces composants ne doivent pas recevoir l’effet par accident.
**Alternatives considered**: Copier les événements dans un nouveau widget (risque de divergence clavier) ; animer depuis la session de galerie (incompatible avec la réutilisation).

## 2. Rendu portable par primitives

**Decision**: Champ lumineux intérieur approximé par des bandes de quads et gradients linéaires, géométrie partagée entre tiny-skia et wgpu ; pas de WGSL nouveau ni de feature supplémentaire.
**Rationale**: Le trait core expose fill_quad et des couches découpées en rectangle. Le gradient natif ne propose que Linear. Les quads existent dans les deux moteurs. Dessiner un quad arrondi complet sous chaque découpage de bande conserve le masque arrondi natif. La première tentative avec des quads minces distincts produisait des lignes d’antialiasing ; cette forme a été corrigée et les candidats régénérés. L’échantillonnage est technique ; intensité, étendue et profil restent des décisions artistiques distinctes.
**Alternatives considered**: Shader Aurora (wgpu seulement, géométrie fixe et scène globale) ; mesh radial (trait présent mais `iced_tiny_skia` ignore draw_mesh) ; Canvas (feature et géométrie supplémentaires, pas de gradient radial natif). Si les candidats échouent en qualité/coût, rouvrir explicitement cette décision avant les tâches suivantes, sans fallback silencieux vers une apparence différente.

Sources vérifiées : Cargo.lock ; fichiers `iced_core-0.14.0/src/{renderer,gradient}.rs`, `iced_tiny_skia-0.14.1/src/lib.rs` (draw_mesh), `iced_renderer-0.14.0/src/fallback.rs` dans le registre Cargo local. Documentation primaire : [renderer avancé Iced 0.14](https://docs.rs/iced/0.14.0/iced/advanced/renderer/index.html), [gradient core 0.14](https://docs.rs/iced_core/0.14.0/iced_core/gradient/enum.Gradient.html). Les sources verrouillées priment sur une documentation « latest ».

## 3. Mouvement interruptible et temps déterministe

**Decision**: Réutiliser Transition pour le survol ; ajouter une enveloppe montée/extinction à durée totale bornée et valeur continue pour l’activation. Exposer le temps aux calculs internes, échantillonner une seule fois pour update/draw. Tester directement l’enveloppe privée dans le bloc `#[cfg(test)]` de `components/button_effects.rs`, puis vérifier le comportement public dans les suites d’intégration.
**Rationale**: `motion.rs::retarget` conserve la valeur visible ; un simple retarget(1) ne renouvelle pas un pulse déjà à 1. `focus.rs::Interaction` possède déjà epoch, génération et replay. Le draw actuel lit elapsed indépendamment, ce qui rend un instant visuel intermédiaire instable.
**Alternatives considered**: Repartir à zéro à chaque activation (saut) ; empiler les pulses (file et charge) ; abonnement permanent 60 Hz (viole repos).

## 4. Profils et validation artistique

**Decision**: Employer comme candidats les chemins feedback/standard déjà utilisés par Design et la révision Aurora. Conserver l’essai des profils de galerie ; aucun chiffre artistique du shader n’est promu en règle.
**Rationale**: Les sources `.agents/skills/brand-director/references/{art-direction,token-contract}.md` et `tokens/brand.tokens.json` imposent une réponse courte, continue et calme. Le survol suit le pointeur ; le feedback est centré dans les deux modes selon les clarifications.
**Alternatives considered**: Copier les constantes d’Aurora ; ajouter des tokens de composant sans rôle justifié ; considérer le test GPU comme approbation.

Décisions restant à résoudre en revue de candidats : intensité/étendue du halo, forme de la confirmation et proportions de l’enveloppe. Question, impact et sources sont dans spec.md. Le plan autorise leur comparaison, pas une déclaration de conformité artistique finale. Résoudre par brand-director avant intégration finale si un rôle manque.

## 5. Réduction, validation et accès

**Decision**: Consommer Design.reduced ; conserver la politique système Unknown → réduction de `apps/component-gallery/src/settings.rs`. Tester les préférences par injection sans toucher au portail personnel.
**Rationale**: Le portail de la galerie existe ; le Button ne doit ni le dupliquer ni retarder ses messages. Les tests existants de Control prouvent une partie des interactions, pas le vrai rendu Button. Aurora reste un prototype séparé.
**Alternatives considered**: Connexion D-Bus par widget ; recette de bureau automatisée ; remplacer automatiquement les références visuelles.

La faisabilité de l’exposition aux technologies d’assistance doit être établie par T002 avant l’implémentation. Toute adaptation ou dépendance nécessaire entraîne une mise à jour explicite du plan et la décomposition de T026. L’absence de nouvelle dépendance concerne les animations, sans préjuger des besoins d’accessibilité. L’accès aux technologies d’assistance reste une obligation FR-012 à auditer et satisfaire ; aucun report de la première galerie n’est étendu au composant. Le plan ne prétend pas avoir vérifié une intégration absente. Les preuves finales doivent distinguer tests hors écran, revue artistique, exposition accessible et recette Linux/Wayland.

## 6. Résultats de l’implémentation

**Decision**: Publier les sémantiques Button via `Operation::custom` et un pont Linux AccessKit à événements, construit uniquement par l’application native.
**Rationale**: Le prototype temporaire puis les tests du schéma, des opérations et du transport AT-SPI isolé ont réussi ; pas de fork Iced ni de timer par bouton. La signature Button ne change pas et les noms/rôles/états/actions sont réellement publiés.
**Alternatives considered**: Confondre Focusable avec un arbre accessible ; déclarer une conformité sans transport ; reporter silencieusement FR-012. Ces options sont rejetées.

Les tests lancent leur session D-Bus, le lanceur AT-SPI et le registre explicitement, avec répertoire runtime privé, bus système inaccessible et GSettings en mémoire. Les processus lancés par le test sont arrêtés. Le registre est attendu avant AccessKit pour éviter une course d’enregistrement. Le trait Widget Iced ne fournit pas directement ce pont ; les opérations publiques suffisent à le composer. Sources API et versions effectives : validation/accessibility.md.

**Decision**: Plafonner la lumière par le contraste effectif du texte, au plus à l’alpha du token quiet.
**Rationale**: Un test a détecté que l’opacité maximale non plafonnée pouvait passer sous 4,5:1 sur color.surface.raised en mélange linéaire. La correction préserve les deux surfaces dans les deux modes de composition et garde les valeurs artistiques existantes.
**Alternatives considered**: Accepter la perte de contraste ; ajouter arbitrairement un autre alpha de marque.

````

## data-model.md

````markdown
# Modèle d’état — Button animé

Aucune donnée persistante ni service externe. Une instance d’état appartient au nœud du Button dans l’arbre Iced, et survit aux reconstructions ordinaires de la vue tant que l’identifiant reste stable. Un changement d’identifiant détruit logiquement l’ancien état et son focus.

## ButtonEffects (privé)

- Position locale du pointeur : option de coordonnées normalisées, absente hors zone visible.
- Survol : cible active/inactive, Transition et dernière position valide pour la sortie progressive.
- Feedback : valeur de départ visible, instant de départ, durée, courbe et phase montée/extinction ; une seule enveloppe par instance.
- Temps échantillonné monotone : instant consommé par calcul et dessin de la même frame.
- Géométrie : bornes complètes et rayon issus du layout/Design, aucune dimension de la démo. Coordonnées normalisées et centre calculés dans ce layout complet ; intersection avec le viewport réservée à la visibilité et au découpage.

L’état de focus, pression, génération et replay reste gouverné par Interaction. La configuration privée détermine si Control porte les effets Button ; les autres contrôles n’en portent pas. Aucun champ public d’état applicatif supplémentaire n’est requis.

## Transitions

| Événement | Résultat visuel | Résultat fonctionnel |
| --- | --- | --- |
| Entrée/déplacement pointeur visible | Cible survol active ; position locale mise à jour | Aucune action |
| Sortie | Transition vers absence de halo, position de sortie conservée jusqu’à stabilisation | Règles de pression existantes |
| Pression valide | État pressed existant | Armement uniquement |
| Relâchement valide souris/Entrée/Espace | Renouveler l’enveloppe centrée depuis sa valeur courante | Publier exactement une action immédiatement |
| Activation pendant enveloppe | Remplacer le trajet restant, continuité de valeur, aucune file | Nouvelle action immédiate |
| Annulation / perte de focus | Retirer l’armement ; garder le feedback d’une action déjà effectuée jusqu’à sa fin normale | Aucune action nouvelle |
| Désactivation / reset de génération | Effets annulés, état statique cohérent | Aucune action différée |
| Réduction effective | Pas d’enveloppe ; survol et pression statiques immédiats | Actions inchangées |
| Réautorisation du mouvement | Aucun rejeu historique | Actions inchangées |
| Suppression | État détruit, aucune tâche autonome à nettoyer | Aucune action différée |

## Invariants et validation

Intensités et canaux couleur bornés ; valeurs et coordonnées finies. Si les dimensions sont nulles, aucun dessin ni division par zéro. Géométrie contenue dans les bornes arrondies et le viewport. Les deux modes d’activation emploient le même centre courant. Les effets ne changent pas le layout.

L’enveloppe atteint zéro à la fin de la durée du profil depuis la dernière activation. Au renouvellement, sa valeur au même instant reste identique ; ses phases futures sont remplacées. Un renouvellement exactement au pic conserve ce pic avant extinction. La subdivision de rendu est fixe et bornée, sans croissance liée aux actions passées.

Un redraw autonome n’est demandé que tant qu’une transition ou une phase de replay reste active. Les événements de saisie ou de déplacement peuvent provoquer une nouvelle image ; ils ne constituent pas une boucle au repos. Les instants exacts de début, renouvellement, fin et réduction sont injectables dans les tests internes. Les calculs de l’enveloppe privée sont testés dans un bloc `#[cfg(test)]` de `components/button_effects.rs` ; les tests d’intégration vérifient le comportement public du Button sans exposer ces calculs.

## Adaptation accessible

Interaction porte l’identifiant courant et le nombre de requêtes natives d’activation à consommer au prochain update. Ce compteur transporte les actions, jamais une file d’animations ; désactivation, reset ou remplacement d’identité l’annulent.

ButtonNode expose identifiant, libellé, bornes logiques corrigées du défilement, enabled/focused/pressed. Le pont Linux associe ces identifiants aux NodeId AccessKit, publie le rôle Button, convertit les bornes à l’échelle native/applicative et retire les identifiants supprimés. Une réapparition après suppression reçoit un nouveau NodeId, pour qu’une ancienne requête ne cible pas le remplacement.

Le pointeur actif est absent hors de la zone visible ; un échantillon de sa dernière position reste mémorisé uniquement pour l’extinction. En réduction, la cible de survol gouverne l’état statique, pas cet ancien échantillon.

````

## contracts/button-motion.md

````markdown
# Contrat public — Button animé

## Contrat indépendant de l’adaptation

Les effets sont actifs par défaut sur tous les boutons compatibles. Le halo de survol est local au pointeur ; la confirmation d’activation est centrée sur le bouton pour clic, Entrée et Espace. Ce retour est un accusé d’activation, jamais une promesse de réussite d’un traitement applicatif ultérieur.

L’action est immédiate et unique au relâchement valide. Répétition clavier, relâchement hors cible et armement annulé ne créent aucune action supplémentaire. Le focus reste visible et distinct. La réduction conserve des états statiques compréhensibles et supprime le retour temporel.

Interrompre un effet conserve sa valeur visible. Deux instances ne partagent ni coordonnées ni enveloppe. Les effets restent à l’intérieur de la forme courante et ne déplacent ni contenu ni cible.

## Adaptation Rust/Iced

La signature publique existante est conservée :

```rust
pub fn button<'a, M: Clone + 'a>(
    id: impl Into<String>,
    label: impl Into<String>,
    enabled: bool,
    message: M,
    d: &Design,
) -> Element<'a, M>
```

Aucun nouvel événement applicatif de tick, de pointeur ou de feedback n’est exigé. Le même `message` confirme l’activation ; les effets vivent dans l’arbre du widget. `Design.reduced` gouverne la réduction ; Design conserve les profils résolus et les marqueurs existants de replay/génération. Le composant ne lit pas directement le portail et ne lance aucun timer périodique indépendant.

Pas de nouveau paramètre public d’opt-in : l’activation par défaut est une décision explicite de la spécification. Une capacité interne configure uniquement Button dans Control. Les applications existantes recompilent sans changer leurs appels ; leur rendu peut intentionnellement évoluer.

## Accès et compatibilité

Préserver noms, rôles, états et actions exposés, navigation et focus. Vérifier l’exposition effective lors de l’implémentation ; une absence est un manque à résoudre, pas une conformité acquise. Documenter les plateformes et technologies d’assistance effectivement vérifiées.

Tiny-skia et wgpu doivent présenter les mêmes états et intentions ; l’identité binaire des pixels entre moteurs n’est pas exigée. Les tests visuels comparent chaque moteur à ses propres paramètres fixés. Aucune équivalence avec le shader complet Aurora n’est promise.

## Adaptateur accessible fourni

`milotic_iced::accessibility::buttons()` collecte les ButtonNode du vrai arbre ; `request(id, Action::Focus | Action::Activate)` demande une action sémantique sans simuler de clavier ou souris. Les bornes collectées sont logiques et corrigées du défilement. Une activation est consommée une seule fois par update ; désactivation, reset et remplacement invalident les requêtes en attente.

L’application Linux de la galerie raccorde ces opérations à AccessKit/AT-SPI, avec identités stables, publication des noms/rôles/états et synchronisation du focus fenêtre. Les consommateurs de la bibliothèque doivent raccorder les opérations à leur adaptateur applicatif : l’appel Button seul n’installe pas une connexion native globale. Aucun tick de pointeur ou de feedback n’est ajouté aux messages publics du composant.

Ce pont concerne les boutons et ne rend pas tous les autres composants de la galerie accessibles. Le transport est testé sur bus isolé ; les annonces d’un lecteur d’écran réel et les coordonnées absolues sous Wayland restent des limites explicitement documentées.

````

## quickstart.md

````markdown
# Guide de validation — Animations du Button

Ce guide décrit les contrôles à effectuer après implémentation. Aucun résultat nouveau n’est attesté par ce document. Contrat : [button-motion.md](contracts/button-motion.md) ; états : [data-model.md](data-model.md).

## Prérequis

Depuis la racine du dépôt, utiliser devenv et Cargo.lock ; les polices sont fournies par MILOTIC_SANS_DIR. Aucun écran ni portail n’est nécessaire aux tests hors écran. Les cibles `button_motion` existent ; dbus et at-spi2-core sont déclarés dans devenv pour le test de transport isolé.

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

Les nouveaux tests lancent leurs workers avec ICED_TEST_BACKEND=tiny-skia, sans DISPLAY, WAYLAND_DISPLAY ni DBUS_SESSION_BUS_ADDRESS, suivant `tests/support/mod.rs`. Une seconde passe wgpu hors écran doit explicitement demander le backend et vérifier l’adaptateur ; elle ne doit pas retomber silencieusement sur tiny-skia. Ne pas réutiliser tel quel le helper qui impose tiny-skia pour cette passe. L’absence d’adaptateur signifie contrôle non exécuté, pas réussite.

## Scénarios et résultats attendus

1. Sur le vrai Button, clic puis Entrée et Espace : dix activations de chaque mode donnent dix messages ; vérifier que message et démarrage du feedback ont lieu dans le traitement de l’activation, puis que le feedback est visible à la première image où le temps a progressé dans son enveloppe active ; désactivation, répétitions et annulations n’en ajoutent aucun.
2. Échantillonner début, milieu, renouvellement et fin des effets à temps contrôlé. Vérifier les calculs privés d’enveloppe via les tests unitaires internes à `components/button_effects.rs`, et les événements/messages/rendus via les tests d’intégration du vrai Button. Dix inversions et renouvellements conservent la valeur visible ; l’effet expire dans le profil courant depuis la dernière activation.
3. Déplacer le pointeur entre deux positions : le halo change localement. À état de survol égal, clic à gauche/droite et activation clavier donnent le même feedback centré.
4. Deux boutons, redimensionnement et défilement : pas d’état partagé ni de dessin hors forme/viewport. Vérifier qu’un masquage partiel par le viewport ne change ni le centre défini dans le layout complet ni les coordonnées locales du pointeur. Contrôler les coins arrondis sur fond contrasté.
5. Préférence Reduce puis Unknown et réduction locale, avant et pendant les effets : état statique immédiat, actions conservées, pas de rejeu quand le mouvement est réautorisé.
6. Après stabilisation, vérifier une seconde d’image inchangée et l’absence de demande NextFrame d’animation. Tester aussi les trois durées/deux courbes de la galerie, reset et replay.
7. Navigation Tab/Shift+Tab simulée, focus et libellé lisibles ; distinguer ce contrôle de l’exposition aux technologies d’assistance, à auditer séparément.

## Captures et références

Captures candidates uniquement dans `target/button-motion-candidates/`. Fixer tiny-skia, Instrument Sans de devenv, viewport logique 640 × 360 pour le composant, échelles 1 et 2, instants et positions explicites. Conserver le viewport 1000 × 900 physiques du comparateur de galerie. Pour wgpu, enregistrer moteur, adaptateur, format et dimensions équivalentes ; comparer dans le même moteur seulement.

Inclure repos, survol à deux positions, focus, pressed, activation au milieu et à la fin, disabled, reduced et deux instances. Conserver les références `apps/component-gallery/tests/visual/` et leur comparateur. Toute divergence attendue reste à revoir ; ne pas supprimer, ignorer ou affaiblir un test pour masquer la nouvelle apparence. Une référence ne peut être remplacée qu’après approbation explicite.

## Recette séparée et preuves

La recette Linux/Wayland réelle appartient à une étape manuelle : navigation, portail, lisibilité et confort en mouvement. Elle ne peut être déduite d’un test hors écran et ce guide n’autorise aucun pilotage automatique du bureau personnel. Enregistrer versions réellement utilisées et résultats dans `validation/`, y compris les contrôles manquants et les limites d’accessibilité. Voir [validation/README.md](validation/README.md).

## Artefacts maintenant générés

`cargo test --locked -p component-gallery --test button_motion` produit dans `target/button-motion-candidates/` les PNG des états, deux instances et un bouton étroit, ainsi qu’un APNG `activation-preview-200-wgpu.png` répétant l’effet pour la revue uniquement. Chaque image est rendue deux fois et comparée exactement à état constant. Les fichiers metadata/timing identifient l’adaptateur réel et le temps de la matrice complète, encodage compris ; ce ne sont pas des mesures de fluidité native.

Le test `accessibility::transport_tests::native_transport_exposes_a_button_on_an_isolated_atspi_bus` relance son worker via dbus-run-session avec configuration Nix explicite, runtime privé, GSettings en mémoire et sans accès au bus système/aux écrans. Il lance puis arrête son registre et son lanceur AT-SPI. Ne pas exécuter ce scénario sur le bus personnel.

````

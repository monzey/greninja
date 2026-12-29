# Modèle de données — Component Gallery

Modèle logique en mémoire, indépendant d'Iced. Références : [spécification](requirements.md), [contrat utilisateur](contracts/gallery.md).

## Catalogue et exemples

| Entité | Champs | Invariants |
| --- | --- | --- |
| ComponentDefinition | identifiant parmi Button, Text Input, Switch, Slider, Panel ; rôle ; variantes ; états applicables | Identifiant unique ; toute non-applicabilité expliquée. |
| Example | identifiant stable ; composant ; contenu ; candidat visuel ; activé ; valeur ; état d'interaction ; références de tokens | Les deux exemples comparés ont le même contenu initial ; leurs valeurs de manipulation restent indépendantes. |
| VariantCandidate | identifiant ; libellé ; associations propriété → chemin sémantique ; statut référence établie ou expérimental ; décision liée | Une association non établie est expérimentale ; aucun booléen de galerie ne l'approuve. |
| TokenReference | chemin ; type effectif ; valeur résolue ; chaîne d'alias | Chemin existant, alias sans cycle, type et unité pris en charge ; aucune valeur de marque dupliquée. |

Valeurs par composant : Button possède un compteur d'activations observables ; Text Input une chaîne Unicode et une erreur optionnelle ; Switch un booléen ; Slider minimum, maximum, pas et valeur ; Panel une composition de contenu et de contrôles enfants. Pour Slider : minimum < maximum, pas > 0, valeurs finies, valeur bornée et alignée sur le pas depuis le minimum ; les exemples initiaux utilisent des bornes alignées sur le pas.

## Session et expérimentation

- **GallerySession** : composant sélectionné, exemples par composant, comparaison active, préférences locales, décisions ouvertes consultables et diagnostics. Réinitialiser restaure les valeurs et associations initiales, sans modifier la préférence système. Relancer reconstruit la session ; aucun fichier d'essais persistant.
- **Comparison** : deux identifiants d'exemples d'un même composant, dimensions comparées et différences de références. Le contenu de référence est commun ; un réglage visuel ne modifie pas implicitement la valeur fonctionnelle de l'autre exemple.
- **OpenDecision** : identifiant, question, sources, options candidates, impact, statut ouvert ou décidé hors galerie et référence éventuelle à une décision explicitement adoptée. Les trois questions visuelles initiales sont celles de requirements.md ; aucune mutation vers « décidé » depuis l'application.
- **Diagnostic** : catégorie tokens, police, portail ou validation ; source ; message ; caractère bloquant pour une validation de référence. Une substitution ne devient jamais silencieusement conforme.

## Focus et interaction

État par contrôle : identifiant stable, enabled, hovered, focused, pressOrigin optionnelle (clavier ou pointeur), dragging si Slider. Ce sont des attributs combinables, pas une énumération exclusive : focus et hover peuvent coexister.

Transitions :

1. Tab/Maj+Tab sélectionne le prochain/précédent contrôle actif dans l'ordre du document et rend sa zone visible ; un contrôle désactivé n'est jamais une destination.
2. Un clic place le focus sur sa cible interactive. Entrée/Espace arment Button ; un relâchement valide émet une activation unique ; répétition automatique ignorée pour Button et Switch.
3. Perte de focus, perte de fenêtre, désactivation, annulation ou retrait de l'exemple annulent pression et glissement sans activation différée.
4. Si le contrôle focalisé disparaît ou devient désactivé, transférer au prochain contrôle actif, sinon au précédent ; s'il n'en existe aucun, supprimer le focus.
5. Une nouvelle page reconstruit l'ordre de ses exemples sans identifiant obsolète ; la sélection de navigation conserve le focus jusqu'à Tab.
6. Panel structurel n'a ni focus propre ni état pressed/disabled. Ses descendants restent dans le parcours.

## Mouvement

- **MotionPreferences** : préférence système `Unknown | NoPreference | Reduce` et réduction locale booléenne. Réduction effective = système Reduce OU système Unknown OU réduction locale. Unknown reste affiché comme inconnu ; tant que le système est inconnu, réduction active par prudence.
- **MotionProfile** : chemin de durée et chemin de courbe parmi les rôles existants ; aucun preset de valeurs concurrent.
- **Transition** : valeur visuelle de départ, cible, instant de départ, durée et courbe. L'état fonctionnel change immédiatement ; une inversion repart de la valeur visuelle courante. Fin, réduction effective ou réinitialisation arrête les demandes d'images. Une préférence système qui change s'applique aussi aux transitions en cours.

## Preuves de validation

Une **ValidationRecord** documentaire relie exigence, scénario, composant, candidat, état, entrée utilisée, environnement/version, échelle, observation, capture éventuelle, résultat `réussi | échoué | non exécuté` et limite. Le lecteur d'écran figure comme hors périmètre, jamais comme réussi. Ces preuves sont rédigées pendant la validation ; aucun stockage applicatif dédié nécessaire.

# Observations historiques

## Révision de validation — 2026-11-05

L’intégration de tests ne modifie ni les exigences produit ni la constitution.
`iced_test` et `png` sont uniquement des dépendances de développement verrouillées.
`Gallery` est partagée par le binaire et les tests, sans duplication de vue.
Les widgets adaptés exposent leur conteneur identifié et leur texte aux opérations
Iced pour permettre des sélecteurs fiables, tout en excluant le focus disabled.

Les E2E utilisent Emulator/Mode::Zen et exécutent les tâches de focus réelles.
Le support de test relaie les événements bruts comme listen_with : iced_test 0.14
ne les diffuse pas aux subscriptions d’événements. Les subscriptions système sont
absentes du programme de test. La saisie est rejouée caractère par caractère pour
reconstruire l’éditeur entre les messages ; l’émulateur 0.14 les batcherait sinon.

Les captures sont initialement des candidats, jamais des références approuvées par
le générateur. Le test de comparaison échoue sur toute référence manquante ou tout
écart. Les résultats hors écran restent distincts de la recette réelle et du report
des lecteurs d’écran. Les tentatives de matrice native interrompues ne sont pas des
preuves validées ; leurs fichiers sont écartés sous target/validation/rejected-native/.


## Essai isolé de shader interactif — 2026-11-05

L’exemple `aurora` ajoute un panneau animé et un bouton adapté Milotic,
sans modifier la galerie. Sa validation GPU est distincte des références
tiny-skia : Vulkan hors écran et Simulator iced_test/wgpu, polices devenv,
viewport et échelle fixes, captures candidates sous `target/aurora-candidates/`.
Les tests résident dans `milotic/apps/component-gallery/tests/support/aurora.rs`
et sont compilés par la cible exemple. Voir `validation/aurora.md`.

L’essai est étendu au focus du champ (feedback 120 ms) et à un panneau
dépliable (travel 240 ms), avec la Transition existante. La réduction du mouvement
est suivie par la subscription portail existante ; elle prime sur Reprendre.
Les tests injectent des préférences et des instants, sans appeler le portail.


## Validation complémentaire du Button — fonctionnalité 002

L’extension `docs/history/button-animations/` ajoute au Button réutilisable le halo local et un feedback centré par défaut, avec temps de test contrôlé, réduction et arrêt des demandes d’images. Les autres composants ne reçoivent pas ces effets. Les captures supplémentaires sont des candidats sous target/button-motion-candidates ; les références existantes et leur comparateur restent inchangés et passent.

La galerie native Linux raccorde les sémantiques Button à un pont AccessKit/AT-SPI. Les tests ordinaires ne démarrent pas ce pont ; un test dédié utilise un bus isolé, un runtime privé et des réglages en mémoire. Cette couverture partielle des boutons ne constitue pas une validation lecteur d’écran de toute la galerie. Les preuves 002 distinguent transport isolé, approbation artistique et recette Wayland/portail réelle toujours non exécutée. Voir validation/button-animations.md.

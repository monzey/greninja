# Quickstart et recette — Component Gallery

**État** : galerie acceptée par l’utilisateur le 2026-11-05 ; 28 tests passent, dont la comparaison des dix références approuvées. La recette native de l’agent est ciblée ; la validation manuelle finale est déclarée par l’utilisateur. Consulter validation/acceptance.md pour la portée des preuves. Références : [contrat utilisateur](contracts/gallery.md), [adaptation Iced](contracts/iced-adaptation.md), [modèle](data-model.md).

## Prérequis

- Linux avec session Wayland et pilote graphique fonctionnel ; recette de référence sous Hyprland, sans API du compositeur dans l'application.
- Nix et devenv disponibles ; accès initial aux sources/cache pour matérialiser l'environnement et les dépendances. Aucun changement global Bonsly requis par ce guide.
- Paquets de polices et bibliothèques natives déclarés dans devenv ; session D-Bus et portail Settings pour vérifier la préférence système. Leur absence doit produire un diagnostic, pas être dissimulée.

## Préparer, vérifier et lancer

Depuis la racine du dépôt, une fois les fichiers d'implémentation présents :

```sh
devenv shell
rustc --version
cargo --version
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
cargo run -p component-gallery --locked
```

Le premier verrouillage de Cargo.lock/devenv.lock fait partie de l'implémentation ; les commandes --locked servent ensuite à reproduire ce même jeu. Attendu : fenêtre ordinaire, cinq entrées de composants, polices explicites chargées, aucune écriture dans les tokens. Une erreur de dépendance, police ou rendu est un échec à résoudre, pas un résultat conforme.

## Tests E2E et visuels hors écran

```sh
devenv shell -- cargo test -p component-gallery --test gallery_e2e --locked
devenv shell -- cargo test -p component-gallery --test gallery_visual render_visual_candidates_deterministically --locked
```

Aucune fenêtre n’est ouverte ; le clavier, la souris, le focus et les préférences du
bureau restent intacts. Les processus de test retirent leurs accès d’affichage et de
bus, fixent le rendu logiciel et emploient un presse-papiers mémoire. Les quatre
parcours couvrent activation/comparaison/reset, Unicode/disabled, Tab et remise en
vue, puis Switch/Slider/Panel. Les tests de widgets complètent les autres touches,
annulations, courbes et préférences.

Les dix PNG candidats (cinq vues, focus du contrôle de démonstration, 100 %/200 %)
sont produits sous `target/visual-candidates/`. Le rendu est comparé deux fois pour
vérifier sa stabilité. Voir [le workflow d’approbation](../../milotic/apps/component-gallery/tests/visual/README.md).
Les références ne sont jamais créées par un test ordinaire. Les dix images ont été explicitement approuvées le 2026-11-05. Leur comparaison
est désormais incluse dans les tests ordinaires ; pour l’exécuter seule :

```sh
devenv shell -- cargo test -p component-gallery --test gallery_visual compare_approved_visual_references --locked
```

Toute référence absente ou différente est un échec, sans remplacement automatique.
Ce socle ne constitue pas encore la matrice complète de toutes les variantes/états.

## Recette manuelle Linux/Wayland

Réserver la manipulation réelle à une courte vérification humaine de la fenêtre,
des polices, du rendu GPU, du clavier et du portail. Ne pas automatiser le bureau
personnel sans demande explicite. Les scénarios détaillés ci-dessous indiquent les
comportements à couvrir avec les tests hors écran puis les points manuels utiles ;
ils n’autorisent pas un pilote de clavier/souris sur la session de travail.

## Parcours fonctionnel — SC-001 et SC-003

1. Sans souris, parcourir navigation, comparaison, reset et tous les réglages par Tab/Maj+Tab. Vérifier focus visible, ordre stable, défilement vers la cible et exclusion des contrôles disabled.
2. Button : cliquer, puis activer par Entrée/Espace ; une activation = un incrément. Maintenir la touche, perdre le focus ou désactiver pendant pressed : aucune activation différée ni double émission.
3. Text Input : saisir du texte accentué, sélectionner, remplacer, copier/coller, effacer et tester un texte long ; vérifier erreur textuelle et champ disabled hors Tab.
4. Switch : basculer souris puis Espace et lire la valeur ; disabled garde sa valeur.
5. Slider : glisser puis utiliser flèches, Début/Fin sans survol du pointeur ; contrôler pas et bornes. Désactiver pendant un glissement annule la manipulation.
6. Panel : inspecter contenu et enfants, sans arrêt de focus du conteneur ni faux état pressed/disabled.
7. Pour les contrôles actifs, atteindre hover, pressed et focus par entrées réelles ; combiner focus avec hover/pressed, quitter la fenêtre, reprendre : aucun état transitoire bloqué.

## Comparaison et essais — SC-002 et SC-005

Afficher deux exemples de chaque composant avec contenu initial équivalent. Comparer surfaces, contours, espaces et typographies ; vérifier chemins de tokens et marquage des candidats expérimentaux. Examiner leurs questions/sources/impacts. Pour chaque composant et sur chaque exemple, changer au clavier les candidats de surface, contour, espacement et typographie. Vérifier que le rendu et les références changent, que le statut « Expérimental » est visible et que l'autre exemple reste inchangé. Réinitialiser, fermer et relancer : retour aux exemples initiaux, aucune adoption permanente.

Avant/après les essais, comparer les empreintes des sources :

```sh
sha256sum tokens/brand.tokens.json .agents/skills/brand-director/references/art-direction.md
```

Attendu : mêmes empreintes. Ces contrôles de source ne remplacent pas la vérification visuelle des valeurs restaurées.

## Mouvement — SC-004

Essayer chaque rôle de durée et chaque courbe existante, vérifier leurs références et rejouer la transition. Effectuer dix inversions rapides : dernière valeur respectée, aucune commande bloquée. Au repos, vérifier avec instrumentation de test qu'aucune demande d'image ne vient du module de transition ; ne pas confondre clignotement natif du curseur de texte et animation décorative.

Activer la réduction locale puis vérifier la priorité d'une préférence système Reduce, y compris si elle change pendant une transition. La source système peut être inspectée en lecture seule :

```sh
busctl --user call org.freedesktop.portal.Desktop /org/freedesktop/portal/desktop org.freedesktop.portal.Settings Read ss org.freedesktop.appearance reduced-motion
```

Tester les six combinaisons des états NoPreference, Reduce et Unknown avec le réglage local activé/désactivé : la réduction est effective si le système est Reduce ou Unknown, ou si le réglage local est activé. Utiliser une source de préférences simulée dans les tests d'intégration, puis vérifier au moins une lecture/suivi réels du portail. Pour basculer le réglage réel, utiliser les paramètres disponibles du bureau ; ne pas inventer une commande d'écriture du portail, qui est en lecture seule. Si le backend ne l'expose pas, consigner Unknown et le contrôle système non exécuté ; ne pas le cocher réussi.

## Revue visuelle et lisibilité — SC-006

À 100 % puis 200 % d'échelle effective, redimensionner et parcourir au clavier. Vérifier lisibilité, libellés, valeurs, erreurs, absence de contenu essentiel inaccessible et remise en vue des cibles. Tester une fenêtre étroite et le défilement de comparaison.

Comparer chaque candidat aux sources de marque ; vérifier les contrastes texte/fond et indicateur/fond sur les combinaisons réellement employées, alpha composé inclus, selon les seuils de spec.md « Critères de contraste » : 4,5:1 pour le texte actif/information, 3:1 pour les indicateurs fonctionnels et le focus, sans arrondi permettant de franchir le seuil. Les contours décoratifs sont exclus ; les contenus désactivés restent identifiables sans seuil imposé. La convention technique rem et le filet physique doivent être vérifiés aux deux échelles. Toute valeur ou association manquante est explicitement expérimentale ; aucun écart aux exigences maintenues n'est accepté silencieusement. Revoir l'information essentielle sans couleur ni animation.

## Consigner les résultats

Créer un relevé de recette sous le dossier de cette fonctionnalité, lié aux exigences et scénarios. Pour chaque composant/candidat/état applicable : entrée, résultat attendu, observation réelle, capture, échelle, réussi/échoué/non exécuté et limites. Indiquer le moyen exact de changement d'échelle et les cas non applicables de Panel.

Joindre les versions réelles : rustc, Cargo, Iced et ashpd du lock, Nix, devenv, révisions de devenv.lock, compositeur, GPU/pilote et backend de rendu. Les informations de machine doivent refléter le système actif, pas seulement le contenu de Bonsly.

Lecteurs d'écran et exposition aux technologies d'assistance : **reportés hors périmètre**, jamais marqués comme vérifiés. La livraison ne revendique pas une accessibilité intégrale.

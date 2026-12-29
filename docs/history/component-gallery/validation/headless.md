# Validation hors écran — 2026-11-05

Les dix captures ont été approuvées explicitement par l’utilisateur le 2026-11-05
(« toutes les images sont bonnes »), puis enregistrées comme références. Cette
approbation des rendus ne transforme pas les candidats en règles de design system.

| Contrôle exécuté | Résultat |
| --- | --- |
| `cargo fmt --all` puis Clippy workspace/all-targets/locked avec `-D warnings` | réussi |
| `cargo test --workspace --locked` | 28 tests réussis, dont la comparaison des dix références approuvées |
| Quatre parcours `gallery_e2e` | réussis ; environ 0,16 s hors compilation sur cette machine |
| Activation, comparaison, indépendance des références et reset | résultat de l’interface et état final vérifiés |
| Éditeur natif Unicode puis clic/saisie sur champ disabled | texte conservé, édition refusée |
| Dix Tab en viewport 520×300 puis Entrée et clic sur la cible révélée | deux activations, cible initialement hors écran devenue cliquable |
| Switch, Slider et enfant de Panel | booléen vrai, valeur 95, compteur 1 |
| Rendu de cinq vues à 100 % et 200 % | dix PNG 1000×900 ; focus du contrôle et défilement remis en vue |
| Deux rendus indépendants par capture | octets RGBA identiques ; environ 9,4 s pour le lot hors compilation |
| Tentative de comparaison sans référence approuvée | échec attendu sur button-focus-100-tiny-skia.png ; aucun PNG créé sous tests/visual/ |

## Conditions et fichiers

- `iced_test` 0.14.0, tiny-skia 0.14.1, png 0.18.1, polices déclarées par Nix.
- Le support vérifie effectivement le nom `tiny-skia` du renderer hors écran.
- Chaque test UI est exécuté dans un processus enfant privé des variables DISPLAY,
  WAYLAND_DISPLAY et DBUS_SESSION_BUS_ADDRESS ; WGPU_BACKEND vide force le repli
  logiciel. Aucune fenêtre, saisie de bureau ou écriture de préférence système.
- La vue, les widgets et les tâches de `Gallery` sont les mêmes que dans le binaire.
  Le programme de test n’active aucune subscription système et emploie un
  presse-papiers mémoire. Le relais d’événements du support compense l’absence de
  broadcast vers listen_with dans iced_test 0.14.
- Le support charge les mêmes fichiers de polices et rejoue chaque caractère
  séparément afin de reconstruire le champ natif entre deux messages.
- Candidats : `target/visual-candidates/*-focus-*-tiny-skia.png` (ignorés par Git).
- Références approuvées : `milotic/apps/component-gallery/tests/visual/`, dix PNG approuvés et leurs empreintes SHA256SUMS.
- Journal local du dernier passage : `target/headless-tests.log`.
- Commandes et procédure d’approbation : `milotic/apps/component-gallery/tests/visual/README.md`.

## Limites maintenues

La comparaison des dix références approuvées passe et fait partie des tests ordinaires.
Le test ne les crée et ne les remplace jamais. Toute modification future des références
demande une nouvelle approbation explicite.
La couverture initiale comporte les vues focalisées ; ce n’est pas la matrice
cartésienne de tous les candidats/états. Les courbes, interruptions, annulations,
presse-papiers, autres touches et préférences disposent de tests ciblés existants.
Le rendu Vulkan/Wayland et le portail réel restent une courte recette manuelle.
T033 et T035 n’ont pas été clôturées par l’installation de cet outillage ; leur
clôture ultérieure repose sur l’acceptation globale déclarée par l’utilisateur
le 2026-11-05, consignée dans acceptance.md.
Les tentatives de collecte native interrompues/rejetées sont écartées sous target/,
et ne sont pas reprises comme résultats validés.

Lecteurs d’écran et exposition aux technologies d’assistance : reportés hors
périmètre de cette première version, jamais marqués « test réussi ».

# Références visuelles approuvées

Les dix images de ce dossier ont été **approuvées explicitement par l’utilisateur
le 2026-11-05** (« toutes les images sont bonnes »). Leurs empreintes sont dans
`SHA256SUMS`. Les associations artistiques restent expérimentales. Une référence protège le rendu d’une version ;
elle ne transforme pas un candidat en règle normative du design system.

## Produire les candidats

Depuis la racine du dépôt :

```sh
devenv shell -- cargo test -p component-gallery --test gallery_visual render_visual_candidates_deterministically --locked
```

Les dix PNG sont écrits sous `target/visual-candidates/` : cinq composants à 100 %
et 200 %, focus sur le contrôle de démonstration (sur l’enfant pour Panel).
Le défilement remet le contrôle en vue à 200 %. Le test compare deux rendus
indépendants octet par octet avant d’enregistrer chaque candidat.

Conditions fixes : tiny-skia 0.14.1, polices Instrument Sans/IBM Plex Mono du lock
Nix, viewport physique 1000×900, viewport logique divisé par l’échelle 1 ou 2,
préférence simulée Unknown donc réduction effective. L’émulateur emploie un
presse-papiers mémoire et ne lance aucune subscription vers le portail réel.
Le processus enfant retire DISPLAY, WAYLAND_DISPLAY et DBUS_SESSION_BUS_ADDRESS,
et fixe WGPU_BACKEND vide pour forcer le repli logiciel et ICED_TEST_BACKEND=tiny-skia.

## Approuver et comparer

1. Examiner les PNG candidats et leurs différences. Traiter tout défaut avant
   approbation ; ne pas copier automatiquement toutes les sorties.
2. Après approbation explicite, copier les PNG concernés ici avec les mêmes noms.
3. Exécuter la comparaison complète :

```sh
devenv shell -- cargo test -p component-gallery --test gallery_visual compare_approved_visual_references --locked
```

Le test fait désormais partie des tests ordinaires du workspace.
Une image absente ou différente fait échouer la comparaison. Le test ne crée
ni ne remplace les références ; il enregistre seulement le rendu actuel sous
`target/visual-candidates/`. Les dix références sont nécessaires au contrôle complet.
Ne jamais utiliser un échec de comparaison comme autorisation de mise à jour.

La validation hors écran ne prouve pas le rendu Vulkan, la session Wayland réelle
ni le suivi du portail système : ces points gardent une courte recette manuelle.

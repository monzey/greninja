# Greninja imbriqué

Depuis la racine du dépôt, dans un terminal sous Hyprland avec un pilote EGL/GLES disponible, lancer Foot, fourni par le shell de développement.

```sh
devenv shell -- cargo run --locked -p greninja-compositor -- -- foot
```

Sans les deux derniers arguments, Greninja ouvre une sortie vide. Le serveur affiche le nom du socket. Pour ajouter une deuxième fenêtre depuis un autre terminal, remplacer le nom ci-dessous par celui affiché.

```sh
env -u WAYLAND_SOCKET -u DISPLAY WAYLAND_DISPLAY=greninja-12345 devenv shell -- foot
```

Chaque commande cible un client Wayland natif. Lancer une instance dédiée si l’application réutilise un processus déjà ouvert. Le serveur hérite du socket hôte et transmet son propre socket au seul processus lancé après `--`. Fermer la fenêtre Greninja arrête le serveur. Le shell et le module Home Manager gardent leur point d’entrée habituel.

## Recette sous Hyprland

1. Vérifier l’apparition des deux fenêtres en cascade, leur fondu et leur agrandissement autour du centre. Cliquer sur la partie visible de chacune et saisir du texte pour vérifier le focus et l’empilement. Cliquer sur le fond pour retirer le focus.
2. Avec un client à décorations locales qui émet les requêtes XDG, tirer la barre de titre puis les quatre coins. Vérifier la stabilité du coin opposé, y compris si le client arrondit sa taille.
3. Redimensionner la fenêtre hôte. Fermer un client et vérifier que le fond réapparaît. Fermer Greninja et vérifier que le shell reste disponible.

## Choix techniques

Les gestionnaires de protocoles, le siège, la capture du pointeur et le placement dans `Space<Window>` dérivent de [Smallvil](https://github.com/Smithay/smithay/tree/a166cf4c94b5aedc332a65aa1dd753e8148829c3/smallvil), sous [licence MIT](LICENSE-Smithay). Les demandes de déplacement et de redimensionnement passent par la validation du numéro de série du clic et du client. L’origine du rendu tient compte du décalage entre géométrie XDG et surface, notamment pour les ombres.

Le [backend Winit d’Anvil](https://github.com/Smithay/smithay/blob/a166cf4c94b5aedc332a65aa1dd753e8148829c3/anvil/src/winit.rs) inspire la récupération de l’âge du tampon EGL et la soumission des rectangles de dommage. Calloop attend les événements Winit et Wayland sans échéance au repos. Les commits, destructions, déplacements, changements d’ordre et invalidations de la sortie déclenchent un calcul des dommages. La cadence est plafonnée à 60 Hz. Le serveur traite les callbacks de trame même quand le suivi des dommages évite une présentation. Un client animé peut donc entretenir le rendu.

Greninja soumet le fond à l’hôte, puis attend la durée du token `motion.duration.reveal` (280 ms) avant de lancer le client passé après `--`. Cette marge laisse à Hyprland le temps d’afficher la fenêtre hôte. Elle ne s’applique qu’au lancement automatique. Les clients connectés directement au socket démarrent immédiatement.

Au premier tampon visible de chaque fenêtre, `greninja_graphics::motion::Transition` pilote un fondu et un agrandissement centré de 82 à 100 % sur deux durées `motion.duration.travel` (480 ms au total). La courbe symétrique reprend l’abscisse du second point de contrôle de la courbe standard. À mi-parcours, GLES dessine la fenêtre à 91 % de sa taille avec 50 % d’opacité. Le fond utilise le token encre. Les régions interactives suivent la géométrie finale durant cette transition.

### Réutilisation de WGSL

Le [programme PLATE](../graphics/src/lib.rs) assemble des fragments WGSL, des uniformes et une texture de portraits. Le [rendu GLES de Smithay](https://docs.rs/smithay/0.7.1/smithay/backend/renderer/gles/struct.GlesRenderer.html) expose des programmes personnalisés en GLSL ES. Le POC conserve les textures et programmes GLES de Smithay et partage les paramètres d’animation côté Rust. Il n’effectue aucune traduction WGSL à l’exécution.

Pour expérimenter un effet de surface, isoler d’abord une fonction WGSL pure comme une distance signée. Tester une traduction hors ligne avec Naga vers GLSL ES, puis adapter les coordonnées, l’alpha prémultiplié, les uniformes et les variantes de textures du moteur. Comparer les résultats sur quelques images fixes et inclure toute la zone affectée dans les dommages pendant la transition. Un passage hors écran partagé avec un autre moteur nécessiterait de mesurer les copies et la synchronisation des tampons avant de choisir une API.

### Limites

Une sortie à échelle interne 1, clients SHM et décorations côté client. Les clients accélérés dépendent de leur capacité à utiliser SHM. Le prototype laisse de côté DMA-BUF, XWayland, les décorations serveur, les captures de menus complètes et les protocoles du shell. Le socket distinct isole le routage de l’affichage. Les clients lancés héritent des autres services de la session.

## Vérification hors écran

```sh
devenv shell -- cargo test --workspace --locked
devenv shell -- cargo build --locked -p greninja-compositor
nix shell nixpkgs#weston --command devenv shell -- bash compositor/tests/nested.sh
```

Les tests unitaires couvrent la transition, le délai de rendu et les coins de redimensionnement. Le script crée un répertoire privé, démarre Weston sans écran avec le rendu logiciel, lance Greninja puis `weston-flower`. Il contrôle les événements Wayland, les soumissions de tampons pendant l’entrée et leur arrêt au repos. Ce contrôle laisse la qualité visuelle, le pilote matériel et les gestes interactifs à la recette sous Hyprland.

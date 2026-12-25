# Shell Milotic pour Hyprland

Le package `milotic-shell` fournit, par écran, deux surfaces de bord Wayland
hors zone réservée : le haut ouvre le panneau système, la gauche le sélecteur
d’espaces. Le coin haut-gauche appartient au haut. Un survol de 120 ms ou un
clic ouvre ; sortir avant le délai annule. Les deux panneaux s’excluent.
Le clavier est pris à l’ouverture et rendu sur Échap, Retour ou activation
confirmée. L’horloge et la date sont locales. Les espaces viennent d’Hyprland ;
la sélection locale n’active rien tant que l’espace n’est pas confirmé.
Sans miniatures, chaque carte liste l’icône et les titres de fenêtres.
Les cinq portraits de `cast.png` sont découpés et mis en cache par le shell.
Les cartes d’Espaces entrent en 120 ms avec un décalage de 14 ms après 25 ms d’ouverture instantanée du fond. Survol et navigation clavier partagent la même
sélection. En mouvement réduit, elle apparaît immédiatement, sans reflet ni
éclair. Le défilement horizontal s’active uniquement si les cartes débordent.
Les métriques système (CPU et RAM via `sysinfo` avec historique court de 44
échantillons, GPU NVIDIA via `nvidia-smi` ou Intel/AMD via `/sys/class/drm`
avec repli `indisponible`, réseau Ethernet/Wi-Fi via `/sys/class/net` et
`nmcli`, volume et sourdine PipeWire via `wpctl`) ne sont collectées que
lorsque le panneau Système (`Edge::Top`) est ouvert, assurant zéro polling en
arrière-plan au repos. La barre basse expose les actions de session
**Verrouiller** (`hyprlock`, déclenchement direct), **Redémarrer**
(`systemctl reboot`) et **Éteindre** (`systemctl poweroff`), ces deux dernières
exigeant une confirmation inline annulable via Annuler ou Échap. L’exécuteur de
commandes système est isolé derrière le trait `SystemExecutor` pour qu’aucun
test ne puisse verrouiller, redémarrer, éteindre ou modifier le volume de
l’hôte. La barre et les panneaux sont testés hors écran. Les panneaux
superposent la ville, la pluie et les voiles translucides du prototype. Le fond
et le masque utilisent le même cadrage centré qui couvre tout l’écran. Les
bandes de bord sont transparentes et conservent une zone exclusive de zéro. Le
sélecteur redresse les coordonnées du pointeur selon l’inclinaison de −7° des
cartes. Un clic exige que la pression et le relâchement touchent la même carte.

Le panneau Système ouvre son fond instantanément (comme Espaces) tout en
conservant l’éclair de transition ; tout son contenu (en-tête, horloge, date et
les six blocs) entre ensuite depuis le haut après 25 ms en 120 ms avec un
décalage de 14 ms (mêmes timings qu’Espaces). À la fermeture, les deux panneaux
jouent un repli rapide de 120 ms jusqu’à transparence complète ; les surfaces
Wayland restent plein écran en couche Overlay et seule leur `wl_region`
d’entrée (`SetInputRegion`) bascule entre la bande de 4 px et tout l’écran,
évitant tout redimensionnement ou animation de couche Hyprland. En mouvement
réduit, la fermeture reste immédiate. En rendu GPU (`wgpu`), les parallélogrammes
à −7° et les traits obliques à 31° sont dessinés par un shader SDF analytique
(`plate_shader.rs`) pour un anticrénelage sous-pixel lisse sans escalier MSAA×4.
Dans Espaces, seule la carte reçoit le reflet diagonal et le trait lumineux
au changement de sélection. La pluie continue sans éclair. Le rail gère
seul le pointeur. Le contour anticrénelé passe de 2 à 4 pixels logiques
vers l’intérieur de la carte ciblée.

Les animations et la pluie sont actives par défaut. Le shell suit la clé
`reduced-motion` du portail `org.freedesktop.appearance`. Si le portail est
absent ou la préférence inconnue, le mouvement reste actif. L’option
`--reduced-motion` impose le rendu fixe pour toute la session. La ville reste
visible dans les deux modes.

## Lancer volontairement

Dans une session Linux/Wayland compatible, avec Nix et devenv :

```sh
devenv shell -- cargo run -p milotic-shell --locked -- --help
devenv shell -- cargo run -p milotic-shell --locked
devenv shell -- cargo run -p milotic-shell --locked -- --reduced-motion
```

Le shell nécessite wlr-layer-shell v3 et wl_output v4. Il n’installe ni service,
ni autostart, ni raccourci ; il ne ferme ni ne reconfigure un shell existant.
Utiliser une session dédiée pour sa première recette : le comportement réel
Wayland/Hyprland n’a pas encore été validé.

Depuis un autre terminal de la même session :

```sh
devenv shell -- cargo run -p milotic-shell --locked -- spaces
devenv shell -- cargo run -p milotic-shell --locked -- system
devenv shell -- cargo run -p milotic-shell --locked -- focus --output DP-1
devenv shell -- cargo run -p milotic-shell --locked -- quit
```

`spaces` et `system` basculent l’ouverture/fermeture du panneau correspondant
(avec `--output NOM` optionnel) et peuvent être reliés à un raccourci Hyprland.
Remplacer `DP-1` par le connecteur voulu. `focus` ouvre le sélecteur de cet
écran. Tab, Maj+Tab et les flèches changent la cible locale. Une touche égale
à l’identifiant ou au nom strict d’un espace le cible, sans préfixe. Entrée
ou le bouton Ouvrir demandent l’activation. Échap rend le clavier ; s’il
confirme l’arrêt, il annule seulement cette confirmation. Le démarrage et les
actualisations passives demandent le mode clavier None. SIGINT/SIGTERM
demandent également l’arrêt.
L’endpoint temporaire est `$XDG_RUNTIME_DIR/milotic-shell/control.sock` ; une seconde
instance est refusée. Aucune préférence persistante n’est écrite.

Les sorties sont observées sur la même connexion Wayland que les surfaces ; leur
cycle est indépendant de l’IPC Hyprland. Les commandes d’espace utilisent l’identité confirmée, numéro ou adresse nommée,
avec encodage Lua échappé pour le schéma récent ; le libellé affiché ne sert pas de code. La sélection affichée vient d’un
snapshot confirmé, jamais d’une activation optimiste. L’heure reste indépendante
de la connexion Hyprland. Les animations restent réduites dans cette version.

## Tester hors écran

```sh
devenv shell -- cargo test --workspace --locked
# Vérifications WGPU sur un adaptateur Vulkan hors écran
devenv shell -- cargo test --test panel_visual -- --ignored
```

Les compositions utilisent `iced_test`, tiny-skia, les polices devenv (Barlow
Condensed, Chakra Petch, IBM Plex Mono, Instrument Sans conservé) et une heure
fixée. Les transports utilisent uniquement des sockets factices, et AT-SPI un bus
privé. Aucune connexion au bureau personnel n’est nécessaire. Les captures candidates
sont produites sous `target/visual-candidates/shell-bar/` et
`target/visual-candidates/`, jamais comme références approuvées.
Le test `panel_visual` rend les cinq espaces et le système à 1920 × 1080,
échelle 1, dans `target/visual-candidates/ligne-{overview,system}-1920.png`.
Le badge Actif indique l’espace courant. Le contour cyan suit la sélection locale.
Le lot visuel est décrit dans
[le handoff Ligne de nuit](../docs/design/ligne-de-nuit/handoff.md).
Le lockfile retient winit-core/common 0.31.0-beta.2 : beta.4 ne compile
pas avec iced_exdevtools 0.19.1.

## État de validation

Les preuves et limites sont dans [la fonctionnalité 003](../specs/003-shell-bar/quickstart.md)
et [son dossier de validation](../specs/003-shell-bar/validation/checks.md).
Le transport AT-SPI privé vérifie des noms, rôles, états, actions et racines multiples.
Il ne prouve pas l’usage d’un lecteur d’écran réel, la restitution du focus natif,
la réservation d’espace ni le hotplug réel ; ces recettes restent à exécuter.
Le changement de fuseau et la veille ont été simulés, sans modifier les préférences
de l’hôte. Aucune déclaration d’accessibilité complète n’est faite.

Le crate unique `milotic-shell` contient les modules `tokens`, `motion`, `motif`,
`focus`, `system` et `accessibility`. Le pont Linux AT-SPI est intégré au shell.

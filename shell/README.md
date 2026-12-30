# Shell Greninja pour Hyprland

## Architecture et catalogue

Les panneaux appelaient directement les modes métier du shader. Le module de
tokens construisait les polices Iced et la préparation GPU interprétait les états
de chaque panneau. La migration a conservé les chemins publics du Shell par
réexport pour déplacer les consommateurs progressivement.

1. `greninja-tokens` résout les alias de `tokens/brand.tokens.json`, les couleurs
   sRGB, la typographie, les dimensions, les durées, les courbes et le CSS.
   Les dimensions et durées propres au chargement sont dans `tokens/src/lib.rs`.
   `tokens/plate.wgsl` porte les valeurs GPU (pentes, facteur artistique et
   couleurs du matériau). Les tests confrontent les pentes au rendu logiciel.
2. `greninja-graphics` calcule distances, transitions et paramètres des matériaux.
   Le type `Material` accepte par défaut des couleurs RGBA. Une surface produit
   six vecteurs de quatre flottants. Le code appelant fournit échelle et espace
   couleur. Le fichier `surfaces.wgsl` distribue les matériaux entre les fonctions de dessin. Les fragments WGSL (liaisons, géométrie, composition, découpes,
   plis et surfaces) sont assemblés à la compilation. Les sources de pluie et
   de distance signée sont aussi accessibles depuis cette bibliothèque.
3. `greninja-ui` convertit les couleurs et les polices, compose pastilles,
   motifs, icônes et indicateur de chargement. Les adaptateurs Iced gardent le
   pipeline partagé, les offsets dynamiques, les textures et les caches de
   glyphes. Le moteur de transitions reçoit le temps de son appelant.
   Le composant `SelectableCard` et le fond unifié `panel_backdrop` / `panel_veil`
   dans `ui/src/surfaces.rs` partagent la ville, la pluie optionnelle, le voile
   sombre et la trame halftone de pointillés entre tous les panneaux (Espaces,
   Système, Saisie, Lanceur, Picker et Verrouillage), en choisissant le rendu
   Canvas ou GPU. Le catalogue et le panneau superposent leur propre contenu.
4. `greninja` possède les données et les interactions du bureau. Par exemple,
   le panneau choisit une texture et un zoom pour chaque portrait. La sélection
   et les commandes restent dans le panneau.
5. `greninja-showcase` consomme UI directement. Lancer
   `devenv shell -- cargo run --locked -p greninja-showcase` dans une session
   graphique. Choisir une page, basculer son état ou déplacer le curseur pour
   examiner une phase. La lecture se termine à 100 % et la navigation la coupe.

Pour ajouter une composition, partir des propriétés de la vue et de ses états
observables dans le catalogue. Assembler les contrôles avec les tokens, relier
les messages dans le Shell et tester chaque état hors écran. Un consommateur
sans Iced peut utiliser les couleurs de Tokens, les distances et les transitions
de Graphics. Pour réutiliser le WGSL des surfaces, fournir une cible, les
uniformes, une texture de portraits et un échantillonneur conformes à
`graphics/src/wgsl/bindings.wgsl`. Les noms des sources graphiques sont
regroupés dans `graphics/src/lib.rs`.



Le package `greninja` fournit, par écran, des surfaces de bord Wayland
hors zone réservée (`exclusive_zone: 0`, bande transparente de 1 px physique par défaut) :
le haut ouvre le panneau système, la gauche le sélecteur d’espaces, le bas le
lanceur d’applications et d’espaces/fenêtres, et la droite le panneau générique
externe (configuré par `~/.config/greninja/panels.json` ou piloté via la
CLI `picker`). Le coin haut-gauche appartient au haut. Un survol de 280 ms ou un
clic ouvre ; sortir avant le délai annule. Tous les panneaux s’excluent mutuellement.
Le clavier est pris à l’ouverture et rendu sur Échap ou activation
confirmée. À l’ouverture d’un panneau (et dès qu’une touche est pressée), le
pointeur est masqué et les survols souris sont ignorés pour ne pas perturber la
navigation clavier ; un mouvement réel de la souris (≥ 6 px), un clic ou la
molette réactive immédiatement le pointeur. L’horloge et la date sont locales. Les espaces viennent d’Hyprland ;
la sélection locale n’active rien tant que l’espace n’est pas confirmé.
Sans miniatures, chaque carte liste l’icône et les titres de fenêtres.
Les cinq portraits de `cast.png` sont découpés et mis en cache par le shell.
Les cartes d’Espaces entrent en 120 ms avec un décalage de 14 ms après 25 ms d’ouverture instantanée du fond. Survol et navigation clavier partagent la même
sélection. En mouvement réduit, elle apparaît immédiatement, sans reflet ni
éclair. Le défilement horizontal s’active uniquement si les cartes débordent.
Les métriques système (CPU et RAM via `sysinfo` avec historique court de 44
échantillons, GPU NVIDIA via `nvidia-smi` mis en cache 3 s ou Intel/AMD via `/sys/class/drm`
avec détection unique de l’absence de `nvidia-smi` et repli `indisponible`, disques montés via `/proc/mounts` et `statvfs` (mis en cache 5 s, incluant `/run/media/`, plus points `x-systemd.automount` présents en carte « EN VEILLE » montables au clic sans réveiller ni bloquer l’interface), réseau Ethernet/Wi-Fi via `/sys/class/net` et
`nmcli` mis en cache 5 s, volume et sourdine PipeWire via `wpctl`) ne sont collectées que
lorsque le panneau Système (`Edge::Top`) est ouvert, assurant zéro polling en
arrière-plan au repos. La pochette garde son image droite à l’intérieur d’un cadre incliné à −7°
rendu en SDF analytique, et les jauges de stockage des disques utilisent un rail
incliné à −7° avec 22 segments obliques −16° en SDF analytique continu. Les trois boutons de session demandent deux activations du même bouton en moins de quatre secondes, y compris pour le verrouillage (`greninja lock`). Redémarrer appelle `systemctl reboot` et Éteindre appelle `systemctl poweroff`. Échap annule la confirmation avant de fermer le panneau. Le changement de bouton, la perte de focus et la fermeture annulent aussi la demande. L’exécuteur de
commandes système est isolé derrière le trait `SystemExecutor` pour qu’aucun
test ne puisse verrouiller, redémarrer, éteindre ou modifier le volume de
l’hôte. La barre et les panneaux sont testés hors écran. Les panneaux
superposent la ville, la pluie et les voiles translucides du prototype. Le fond
et le masque utilisent le même cadrage centré qui couvre tout l’écran. Les
bandes de bord sont transparentes et conservent une zone exclusive de zéro. Le
sélecteur redresse les coordonnées du pointeur selon l’inclinaison de −7° des
cartes. Un clic exige que la pression et le relâchement touchent la même carte.

Le lecteur interroge le bus de session MPRIS chaque seconde pendant l’affichage du panneau Système. Il privilégie un lecteur en cours de lecture et utilise les capacités publiées par le lecteur. Les pochettes PNG locales sont décodées hors du thread de rendu. Les autres formats et les URL distantes utilisent le visuel de secours. La recherche dans la piste dépend de la position, de la durée et de l’identifiant MPRIS. Le volume et la sourdine restent reliés à `wpctl`.

À l’ouverture du panneau Système, le fondu dure 245 ms. Les onze éléments glissent du coin supérieur droit en 280 ms chacun, avec un décalage de 36 ms entre eux. La dernière action se stabilise à 640 ms. En mouvement réduit, les éléments s’affichent
immédiatement. À la fermeture, les deux panneaux
jouent un repli rapide de 120 ms jusqu’à transparence complète ; les surfaces
Wayland restent plein écran en couche Overlay et seule leur `wl_region`
d’entrée (`SetInputRegion`) bascule entre la bande de 4 px et tout l’écran,
évitant tout redimensionnement ou animation de couche Hyprland. En mouvement
réduit, la fermeture reste immédiate. En rendu GPU (`wgpu`), toutes les surfaces et bordures inclinées à −7°, les
traits obliques à 31° (cartes d'Espaces avec portraits `cast.png` échantillonnés
directement sur GPU, blocs, barres de lecture, remplissages d'actions et
boutons de transport du panneau Système, cartes/tuiles/pastilles/filets et
état vide du Lanceur et du Picker) ainsi que les voiles de fond dégradés et leur
trame de points halftone sont dessinés par un shader SDF analytique
(`ui/src/plate_shader.rs` + `greninja_graphics::PLATE`, `fwidth` + `smoothstep`, 256 niveaux d'alpha)
avec `antialiasing: false` sur le renderer Iced (évitant les résolutions MSAA×4
plein écran entre shaders). Les icônes vectorielles (Espaces, Système, Lanceur,
Picker, OSD et Notifications) ainsi que les courbes CPU, RAM et GPU
sont rastérisés en cache à 2× via `tiny-skia` (`icon_raster.rs`, anticrénelage
256 niveaux, opacité appliquée au dessin). Le panneau Système utilise les mêmes
tracés d’icônes et de courbes avec WGPU et tiny-skia hors écran. Les courbes relient les 44 derniers relevés sur une échelle de 0 à 100 %,
placées au-dessus de la découpe All-Out Cutout. Un viseur diamanté à droite
indique le dernier relevé (rotation de +15° au focus, filet vertical d’ancrage)
et chaque nouvel échantillon anime fluidement le glissement de la courbe, le
pourcentage affiché et une onde diamantée en 280 ms (immédiat en mouvement
réduit). Le fond opaque des cartes Système et les décors
atténués derrière les chiffres renforcent le contraste sur les fonds clairs.
Les icônes Ethernet, Wi-Fi et volume apparaissent sans cadre. Le bouton de
sourdine conserve une zone interactive de 44 px à 1×.
Les fonds des boutons gardent leur repli `Canvas`. L'horloge d'animation d'ouverture se recale
à la réception de `window::Event::Opened` et l'écran focalisé est lu depuis le
snapshot IPC Hyprland (sans appel `hyprctl` synchrone). Définir `GRENINJA_PERF=1`
affiche sur `stderr` le temps d'ouverture des panneaux et les FPS/temps de frame.
Dans Espaces, seule la carte reçoit le reflet diagonal et le trait lumineux
au changement de sélection. La pluie continue sans éclair. Le rail gère
seul le pointeur. Le contour anticrénelé passe de 2 à 4 pixels logiques
vers l’intérieur de la carte ciblée.

Les animations et la pluie sont actives par défaut. Le shell suit la clé
`reduced-motion` du portail `org.freedesktop.appearance`. Si le portail est
absent ou la préférence inconnue, le mouvement reste actif. L’option
`--reduced-motion` impose le rendu fixe pour toute la session. La ville reste
visible dans les deux modes.

## Indicateur de chargement

### Depuis un script

```sh
greninja loading -- sleep 3
greninja loading --texte "Génération de la scène" -- curl -sf --max-time 90 "$url"
```

Le séparateur `--` est obligatoire. Le client lance directement le programme avec ses
arguments. Il conserve les trois flux standard et renvoie le code de sortie de l’enfant
(128 + numéro du signal en cas d’interruption, 127 si le programme est introuvable,
126 si son lancement échoue autrement). Il relaie INT, TERM, HUP et QUIT à l’enfant direct.
Le programme s’exécute aussi quand le shell est indisponible.

Après 200 ms d’attente, le cartouche apparaît sur l’écran actif. Le texte par défaut
est « Chargement ». Le libellé personnalisé accepte jusqu’à 512 octets UTF-8.
Chaque écran affiche la tâche la plus récente, puis reprend la précédente si elle
est encore active. L’OSD du volume ou de la luminosité est prioritaire.

Le client ouvre une connexion privée au socket de contrôle avec une ligne JSON
`{"version":1,"command":"loading","label":"Génération de la scène"}`.
Le serveur répond `{"ok":true}`. La fermeture du flux déclenche la sortie du
cartouche, même si le client est interrompu. Le serveur reçoit uniquement le libellé
et les champs de protocole. La durée du traitement peut dépasser le délai de transport.

### Depuis un composant Iced

Conserver un `greninja::loader::Loader::default()` dans l’état du composant appelant.
La vue remplit son parent et dessine le cartouche en bas au centre sur fond transparent.
Dans la vue Iced, la placer en dernier dans la pile pour laisser le contenu accessible.

```rust
iced::widget::stack![contenu, self.loader.view(&self.design)].into()
```

Dans la mise à jour, appeler `self.loader.show("", now)` au début de la tâche,
`self.loader.show("Synchronisation des paramètres", now)` pour changer le texte et
`self.loader.finish(now)` à la fin, y compris en cas d’erreur ou d’annulation.
Utiliser `std::time::Instant::now()` pour chaque événement. Le texte vide donne
« Chargement ». Conserver la vue dans la pile pendant la sortie. Le composant demande
ses propres images pendant l’animation. Il respecte `design.reduced`.

La marge basse par défaut est celle de l’OSD (44 px logiques).
`self.loader.overlay(&self.design, 64.0)` permet de la modifier.
[Maquette et animations](../docs/design/loader/handoff.md).

### Lissage du cartouche et du texte

Le loader utilise des champs de distance signée (SDF) sur les deux moteurs. Avec
WGPU, `graphics/src/wgsl/sdf.wgsl` évalue la distance aux contours des facettes,
du biseau, des trois obliques et des segments du reflet dans le repère du cartouche.
Le shader adapte la largeur du filtre au pixel physique avec `fwidth`. Le moteur
logiciel tiny-skia évalue les distances en Rust sur la même géométrie.

`ui/src/loader/label.rs` récupère les contours des glyphes après la mise en
page Iced et calcule un champ signé à trois échantillons par pixel logique et
par axe. Le défilement interpole ce champ à position fractionnaire. Le GPU garde
le champ en mémoire tant que le paragraphe reste identique.

```sh
devenv shell -- cargo test --locked --test loader
devenv shell -- cargo test --locked --test loader loader_sdf_wgpu -- --ignored
```

La deuxième commande utilise un adaptateur Vulkan hors écran. Les captures
`sdf-1.png`, `sdf-1.25.png`, `sdf-2.png` et `sdf-scroll.png` se trouvent dans
`target/visual-candidates/loader/`.

## Icônes partagées

Le catalogue `greninja::icons::Icon` regroupe les 15 pictogrammes du panneau
Système. Chaque surface peut afficher `Icon::Cpu.image(26.)` sur fond sombre
ou `Icon::Play.tinted(32., design.canvas)` sur un bouton cyan. Le widget Iced
accepte une opacité et une rotation. Le composant appelant choisit l’état, le
libellé accessible, la zone interactive et les animations.

Pour ajouter un dessin, déclarer sa variante dans `ui/src/icons.rs` et
compléter `Icon::draw` sur la grille de 32 × 32. Utiliser les traits ouverts
(`stroke`), contours fermés (`outline`), aplats (`fill`) et découpes (`cutout`).
Le cache partagé identifie le dessin par sa variante, sa taille en pixels et
sa teinte éventuelle. Vérifier le résultat à taille réelle avec
`devenv shell -- cargo test --locked --test panel_visual system_input_sheet`.

## Kit visuel

`greninja_tokens`, réexporté via `greninja::chrome`, tient la pente des cartes (`LEAN`, tan 7°), la pente des trois traits (`TAN_MARKS`) et la courbe `motion.easing.standard` (`STANDARD`). Le lanceur, l’OSD, les notifications, le verrou et les panneaux l’utilisent. `LEAN` n’est pas un token. `greninja_graphics::PLATE` répète `LEAN` et `TAN_MARKS`. Le test `shared_geometry_matches_the_tokens_and_the_shader` aligne l’angle 31° et `STANDARD` sur le JSON, et les deux pentes sur `tan` et sur les bits du shader.

`SkewPill` construit le programme GPU d’une pastille inclinée. Le lanceur, les notifications et le verrou s’en servent. Leur repli logiciel reste local.

`Tokens::css_custom_properties` traduit la palette, les familles, les deux courbes et les cinq durées vers [`docs/design/tokens.css`](../docs/design/tokens.css). Le lanceur, le verrou et l’OSD importent ce fichier. Les cutouts, le loader et Ligne de nuit gardent un `:root` local, parce que leurs noms (`--cyan`, ou `--ink` pour le canvas du loader) ne sont pas ceux des tokens. `--warn` et `--err` dans la feuille sont des alias de `--avertissement` et `--erreur`.

Les teintes hors rampe (facettes, série RAM, grain, écho) ne sont pas des tokens : la direction ne leur donne pas de rôle. Les durées déjà animées dans le shell ne sont pas recollées sur l’échelle. Les catalogues d’icônes ne sont pas fusionnés.

## Inventaire Système et saisie

| Zone | Fonctionnalités |
| --- | --- |
| Système | Bord haut ou `system`, fermeture par Échap, horloge, date et nom de la sortie. |
| Ressources | Historiques CPU, RAM et GPU, pourcentages et détails matériels. Les interfaces Ethernet et Wi-Fi ont chacune une carte avec leur état et le détail disponible. |
| Lecture | Pochette, titre, artiste, lecture et pause, piste précédente et suivante, position sur 40 segments, durée et déplacement dans la piste. Les boutons suivent les capacités du lecteur. |
| Audio | Volume, pourcentage, sourdine, rail vide et réactivation au niveau conservé par PipeWire. |
| Session | Verrouillage, redémarrage et extinction. Survol ou focus pour le libellé, puis confirmation dans le bouton pendant quatre secondes. |
| Saisie | Titre et indication facultatifs, champ natif, sélection, accents, validation et annulation. |
| Mouvement | Ouverture décalée, commandes au survol, changement de piste, confirmation et frappe. Le mouvement réduit conserve le délai de sécurité. |

### Déclencheurs de bord (`~/.config/greninja/config.json`)

Les zones de déclenchement à la souris sont configurables dans `~/.config/greninja/config.json` (tous les champs sont optionnels) :

```json
{
  "triggers": {
    "delay_ms": 280,
    "strip_px": 1,
    "system_edge": "top",
    "spaces_edge": "bottom"
  }
}
```

Valeurs acceptées pour `system_edge` et `spaces_edge` : `"top"`, `"bottom"`, `"left"`, `"right"`, `"none"` (désactive le déclencheur souris pour ce panneau).

Quand `system_edge` vaut `top`, la languette supérieure affiche l’heure locale (`HH:MM`) dans les 32 derniers pixels logiques avant le bord supérieur de chaque écran. Quand `spaces_edge` vaut `bottom` (valeur par défaut), la languette inférieure affiche le **nom du workspace actif** du moniteur survolé (`02 / GRENINJA`, `ESPACE / MILOTIC`, `ESPACE 03` ou repli `ESPACES`), avec une largeur adaptative bornée de `200` à `340 px` (troncature par ellipse au plafond). Chaque surface passive sans focus laisse passer les clics (`events_transparent: true`, `exclusive_zone: 0`). Tant que les panneaux sont fermés et Hyprland connecté, le shell lit `j/cursorpos` toutes les 80 ms et utilise la géométrie des écrans du dernier relevé `j/monitors`. Seule la bande Wayland déclenche l’ouverture, même si la lecture du pointeur échoue.

Dans le panneau Système, **FERMER** apparaît à 32 px du bas. Dans le sélecteur d’espaces (quand `spaces_edge` vaut `bottom`), **FERMER** apparaît symétriquement à 32 px du bord supérieur. Maintenir le pointeur au bord opposé ferme le panneau sur cet écran. La fermeture utilise les mêmes `strip_px` et `delay_ms` que l’ouverture. Quitter la bande interrompt la jauge et annule le délai. La saisie, la recherche active d’espaces et la confirmation de session suspendent le geste. Le mouvement réduit garde le délai et affiche le signal de contact fixe. [Maquette de référence](../docs/design/workspace-edge-hint/handoff.md).

### Saisie

`greninja input [--title TITRE] [--placeholder EXEMPLE] [--output NOM]` ouvre un champ centré sur une surface plein écran. Le champ reçoit le focus dès l’ouverture. Tu peux saisir du texte sans cliquer, puis valider avec Entrée. Le titre et le texte indicatif sont facultatifs. Les réglages du lanceur sont indépendants. Sur le socket, la commande `input` accepte les champs `title`, `placeholder` et éventuellement `output`.

Entrée restitue sur la sortie standard une ligne JSON comme `{"value":"Été à Montréal"}`, en conservant la casse, les accents et les espaces. Échap, la fermeture du panneau et le remplacement de la demande renvoient `{"cancelled":true}`. La fenêtre libère le clavier à la fermeture. Le champ conserve la sélection et la navigation au clavier sans afficher le curseur clignotant. La touche I sert à naviguer dans la maquette HTML. Dans le shell, la commande ouvre directement le champ de saisie.

- **Surfaces overlays à la demande & frames filtrées** : seules les bandes de bord restent créées par écran ; les surfaces d’indice de bord (`greninja-edge-hint*`), d’OSD/chargement (`greninja-osd`) et de notifications (`greninja-notifications`) ne sont créées qu’à la demande sur l’écran cible (l’écran focalisé d’Hyprland par défaut, sauf `--output` explicite pour l’OSD) et détruites une fois masquées. Pendant les animations, les requêtes de frame (`RedrawRequested`) sont filtrées sur l’unique fenêtre pilote afin d’éviter l’amplification multi-écrans. Au repos, l’horloge ne réveille pas la boucle (échantillonnage à l’ouverture puis à la bascule de minute tant qu’un panneau ou l’indice supérieur est affiché), la synchronisation d’accessibilité est limitée aux panneaux `Edge::Top`/`Edge::Left`, et les événements Hyprland `activewindow`/`windowtitle` sont différés tant qu’aucun panneau listant les fenêtres n’est ouvert.

### Écran de verrouillage (`greninja lock`)

`greninja lock [--reduced-motion]` lance un processus autonome d'écran de verrouillage conforme à `docs/design/lock-screen/handoff.md` :

- **Ancrage central fixe & rendu SDF** : la dalle de saisie reste fixe au centre vertical sur les 6 états (`idle`, `typing`, `caps-lock`, `error`, `verifying`, `unlocked`), sans saut de mise en page. En rendu GPU (`wgpu`), les glyphes masqués `-7°` (`Pips`), le filet inférieur `3 px` + traits `31°` (`SweepRule`), les pastilles/boutons `-7°` (`SkewPill`), les bandeaux `-7°` (`SolidBanner`) et le voile/halftone unifié (`Veil` via `surfaces::panel_backdrop`) sont rendus par le shader SDF analytique `greninja_graphics::PLATE` (`fwidth` + `smoothstep`, zéro crénelage) et les icônes Lucide sont rastérisées en cache 2× via `tiny-skia`.
- **Animations du prototype et cycle ouverture/sortie** : entrée échelonnée au verrouillage (320 ms : fondu du fond, glissement sec de l'horloge, de la dalle et du pied de page, puis 0 % CPU/GPU au repos), frappe (`pipSlashIn` / `charSlashIn`, `searchTypeGlint`, `iconTick`, `caretBlink`), erreur et succès (`lockShake`, `fieldSlash`, `bannerIn`, transitions de teinte 180 ms et survols 120 ms), vérification PAM (`verifySweep`, `dotPulse`) et repli fluide au déverrouillage (340 ms), toutes désactivées en mouvement réduit.
- **Authentification PAM asynchrone** : exécutée dans un worker bloquant dédié via `libpam.so.0` (service configurable par `GRENINJA_PAM_SERVICE`, sinon détection automatique dans `/etc/pam.d/` entre `greninja-lock`, `hyprlock` et `login`) et isolée derrière le trait `Authenticator` pour les tests hors écran. Après 3 échecs consécutifs, la saisie passe en verrouillage temporaire de 30 secondes.
- **Protocole Wayland `ext-session-lock-v1` & multi-écrans** : basé sur `iced_sessionlock` (`ext-session-lock-v1`), il verrouille toutes les sorties Wayland côté compositeur (remplaçant `hyprlock`) ; le moniteur focalisé affiche la saisie et les autres écrans la vue verrouillée secondaire. `Entrée` soumet, `Échap` efface sans déverrouiller, le bouton œil bascule l'affichage en clair et le presse-papiers est désactivé pendant le verrouillage.

## Lancer volontairement

Dans une session Linux/Wayland compatible, avec Nix et devenv :

```sh
devenv shell -- cargo run -p greninja --locked -- --help
devenv shell -- cargo run -p greninja --locked
devenv shell -- cargo run -p greninja --locked -- --reduced-motion
devenv shell -- cargo run -p greninja --locked -- --no-notifications-dbus
```

Le shell nécessite wlr-layer-shell v3 et wl_output v4. Il n’installe ni service,
ni autostart, ni raccourci ; il ne ferme ni ne reconfigure un shell existant.
Utiliser une session dédiée pour sa première recette : le comportement réel
Wayland/Hyprland n’a pas encore été validé.

Depuis un autre terminal de la même session :

```sh
devenv shell -- cargo run -p greninja --locked -- spaces
devenv shell -- cargo run -p greninja --locked -- system
devenv shell -- cargo run -p greninja --locked -- input --title "Nom du projet" --placeholder "Mon projet"
devenv shell -- cargo run -p greninja --locked -- launcher
devenv shell -- cargo run -p greninja --locked -- panel [ID]
devenv shell -- cargo run -p greninja --locked -- picker < spec.json
devenv shell -- cargo run -p greninja --locked -- osd --kind volume --value 64 [--muted]
devenv shell -- cargo run -p greninja --locked -- notify --title "Titre" --body "Corps" [--urgency low|normal|critical]
devenv shell -- cargo run -p greninja --locked -- dnd [on|off|toggle]
devenv shell -- cargo run -p greninja --locked -- focus --output DP-1
devenv shell -- cargo run -p greninja --locked -- quit
```

`osd` affiche l'indicateur bas-centre (`Layer::Overlay`, `events_transparent: true`,
`keyboard_interactivity: None`, timer réinitialisable de 1,5 s puis repli à 0 % CPU/GPU)
pour le volume (avec sourdine `#FF887F` et niveau fantôme) ou la luminosité.
`notify` et `dnd` pilotent la pile de notifications haut-droite (`Layer::Overlay`,
`exclusive_zone: 0`, sans focus clavier), également exposée via le service D-Bus
`org.freedesktop.Notifications` (`zbus`) : si un autre démon (ex. Caelestia) possède
déjà le nom sur la session, le shell bascule proprement en mode passif sans planter
tout en conservant la CLI `greninja notify`. Les notifications `critical`
utilisent l'accent `#FF887F`, le motif 3 traits `31°` et n'expirent jamais
automatiquement. La pile défile sur la hauteur disponible de l’écran.
La molette fait défiler le texte ouvert puis la pile quand le texte atteint sa limite.
Le défilement sans barre reprend la transition de 200 ms du sélecteur d’espaces
et devient immédiat en mode mouvement réduit. Les cartes
affichent deux lignes de titre et trois lignes de corps en aperçu. « + Voir plus »
ouvre le texte défilant et suspend le délai d’expiration jusqu’à la réduction.
Les autres notifications affichent une barre de délai mise en pause au survol
et des boutons d'action inline émettant `ActionInvoked` / `NotificationClosed`.

`spaces`, `system` et `launcher` basculent l’ouverture/fermeture du panneau correspondant
(avec `--output NOM` optionnel) et peuvent être reliés à un raccourci Hyprland.
`launcher` indexe les fichiers `.desktop` (`$XDG_DATA_HOME/applications` ou
`~/.local/share/applications` puis `XDG_DATA_DIRS`) et les combine aux espaces et
fenêtres réels d’Hyprland : `Entrée` sur un espace/fenêtre l’active via Hyprland,
`Entrée` sur une application la lance en détaché (`setsid`).
`picker` lit une spécification JSON sur `stdin` (ou `--spec JSON`), ouvre le
panneau générique vertical incliné à −7° (`card_panel`) et renvoie
`{"selected":"<id>"}` ou `{"cancelled":true}` sur `stdout`.
`panel [ID]` (ou le bord droit) charge `~/.config/greninja/panels.json`
(`[{ "id", "label", "icon", "command" }]`) sans aucun outil externe codé en dur,
avec état vide explicite si le fichier est absent.
Remplacer `DP-1` par le connecteur voulu. `focus` ouvre le sélecteur de cet
écran. Tab, Maj+Tab et les flèches changent la cible locale. Une touche égale
à l’identifiant ou au nom strict d’un espace le cible, sans préfixe. Entrée
ou le bouton Ouvrir demandent l’activation. Échap rend le clavier. Si une confirmation de session est en cours,
le premier appui l’annule. Le démarrage et les
actualisations passives demandent le mode clavier None. SIGINT/SIGTERM
demandent également l’arrêt.
L’endpoint temporaire est `$XDG_RUNTIME_DIR/greninja/control.sock` ; une seconde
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
Le test `system_input_sheet` produit huit captures à 1920 × 1080, échelle 1, avec les polices locales et tiny-skia dans `target/visual-candidates/system-input-*.png`. Les données de lecture et le matériel sont simulés. Pour la recette Wayland, vérifier séparément le retour du focus, la composition du clavier, le lecteur MPRIS et le volume sur une session dédiée.

Le test `panel_visual` rend les cinq espaces et le système à 1920 × 1080,
échelle 1, dans `target/visual-candidates/ligne-{overview,system}-1920.png`.
Le test `launcher_visual` rend le lanceur initial, le scroll vertical anticipé,
la recherche active, l’état vide et un exemple de panneau générique à 1920 × 1080
dans `target/visual-candidates/launcher-*-1920.png`.
Le test `osd_notifications_visual` (`-- --include-ignored`) rend les captures
`wgpu` de l’OSD (volume, sourdine, luminosité) et de la pile de notifications
(3 niveaux + DND) dans `target/visual-candidates/lot4-*-1920.png`.
Les lots visuels sont décrits dans
[le handoff Ligne de nuit](../docs/design/ligne-de-nuit/handoff.md),
[le handoff Lot 3 Lanceur & Panel générique](../docs/design/launcher/handoff.md),
[le handoff Lot 4 OSD & Notifications](../docs/design/osd-notifications/handoff.md),
[la maquette Système et saisie](../docs/design/system-input/handoff.md) et
[la maquette cible Panneau Système All-Out Cutout](../docs/design/system-cutout/handoff.md).
Le lockfile retient winit-core/common 0.31.0-beta.2 : beta.4 ne compile
pas avec iced_exdevtools 0.19.1.

## État de validation

Les preuves et limites sont dans [la recette historique de la barre](../docs/history/shell-bar/quickstart.md)
et [son dossier de validation](../docs/history/shell-bar/validation/checks.md).
Le transport AT-SPI privé vérifie des noms, rôles, états, actions et racines multiples.
Il ne prouve pas l’usage d’un lecteur d’écran réel, la restitution du focus natif,
la réservation d’espace ni le hotplug réel ; ces recettes restent à exécuter.
Le changement de fuseau et la veille ont été simulés, sans modifier les préférences
de l’hôte. Aucune déclaration d’accessibilité complète n’est faite.

Le crate `greninja` réexporte `chrome`, `edge_hint`, `icon_raster`, `icons`,
`ligne`, `motif`, `motion`, `osd`, `plate_shader` et `tokens` depuis
`greninja_ui`, et contient les modules `accessibility`, `bar`, `card_panel`,
`clock`, `control`, `focus`, `hyprland`, `launcher`, `loader`, `lock`, `media`,
`notifications`, `panel`, `system` et `wayland`. Le pont Linux AT-SPI et le
démon D-Bus `org.freedesktop.Notifications` sont intégrés au shell.

## Catalogue interactif

Lancer `devenv shell -- cargo run --locked -p greninja-showcase`. Choisir une
catégorie, une histoire puis un état. Lecture reprend à la position courante,
Rejouer revient au déclencheur. Le curseur suspend la lecture. La vitesse agit
sur le temps écoulé et la boucle conserve le reste du dernier intervalle. Les
réglages et les échantillons sont locaux à la fenêtre. Réinitialiser restaure le
préréglage. Les paramètres du shader exposent sa pose et ses valeurs effectives.

| Domaine | Points d’entrée et couverture |
| --- | --- |
| Fondations | `Tokens::entries` parcourt toutes les feuilles, y compris les alias. Résolution, contraste, dimensions, familles, typographie et inspection des durées avec les deux courbes de marque. |
| Dessin | `geometry::{segment_squared,distance}`, `chrome`, `surfaces` (`SelectableCard`, `SkewBox`, `panel_backdrop`, `panel_veil`), `halftone`, `icons`, `motif`, `icon_raster`. Palette, teinte, graphe, boîte, fond unifié, carte au repos, sélection et activation. |
| Matériaux | Une entrée par variante de `graphics::Material` (incluant `Disk` et `DiskBar`) dans `showcase/src/materials.rs`. `PlateProgram` et `SkewPill::program` utilisent le pipeline, les uniformes et les textures de production. |
| Sources | `graphics::PLATE` assemble les bindings, les tokens et les modules WGSL. `graphics::RAIN` et `ligne::Rain` animent la ville et son masque. Le temps de pluie est continu, la fenêtre de lecture limite seulement la durée observée. `graphics::SDF` et `loader::view_at` couvrent les couches, glyphes, défilement, changement de texte et sortie. |
| Bord et OSD | `edge_hint::Hint` contrôle la glissade (zone d’approche `32 px`) et le délai de contact (`280 ms` par défaut) pour le panneau Système (bord haut avec heure locale / fermeture bas) et le sélecteur d’espaces (bord bas avec nom du workspace actif, largeur adaptative `200–340 px` et troncature / fermeture bord haut), rendu via le shader SDF analytique `Material::EdgeHint` (`PlateProgram`) en GPU et `Canvas` en repli logiciel. `OsdState` gère les changements de volume, de luminosité et de mode muet, la barre, la tranche, le reflet, l’expiration et le retrait. |
| Notifications | `NotificationStore` et `stack_view` appliquent entrée, tranche, survol, déplacement de pile, confirmation, balayage et retour, fermeture, échéance, urgence et silence. Le Shell conserve le service et les signaux D-Bus. |
| Lanceur | `card_panel::view` et `CardMotion` couvrent montée, filtrage décalé, sélection, lueur, tranche, bord, texte, tuile, CTA, saisie, icône, compteur, frappe, surlignage, confirmation, barre oblique et défilement. Les applications et les résultats du picker restent dans le Shell. |
| Panneaux | `panel_motion` fournit cascade unifiée (`TILE_ENTER` / `TILE_DELAY`), fermeture, surélévation, bordure, zoom, filtre, tranche, éclat, tracé synchronisé et mises à jour animées des courbes (`Courbes`, `Mise à jour`), jauges et défilement anticipé partagé `look_ahead_scroll` pour les disques (`Disques`). Les pistes de contrôle, lecture multimédia, saisie et filtrage sont inspectées sur des éléments isolés. Le Shell choisit les sorties, actions, métriques/disques et espaces. |
| Verrou | `lock_motion::LockMotion` et `lock_screen::view` couvrent entrée, sortie, saisie claire et masquée, curseur, survol, erreurs, secousse, barre oblique, vérification, pulsation, bandeau, teinte et écran secondaire. Le Shell conserve la session, les horloges, la disposition et PAM. |

La chronologie est locale à chaque événement. Les plans de lecture reconstruisent
les états à partir d’un instant fixe, y compris lors d’un retour arrière. Les
matériaux bruts permettent d’inspecter les entrées du shader. Pour observer leur
déclenchement en situation, sélectionner la composition correspondante.
Le sélecteur logiciel agit sur les composants qui consultent le drapeau
d’anticrénelage. La validation du moteur effectif passe par les tests natifs
Tiny Skia et les tests Vulkan dédiés.

Pour revoir la couverture, exécuter `devenv shell -- cargo test --locked -p greninja-showcase`,
puis les tests du workspace. Pour toute évolution visuelle, associer la maquette
de référence dans `docs/design/`, le symbole partagé, les états, l’événement et
les captures horodatées.
Les [contrats historiques](../docs/history/README.md) décrivent également les
contraintes de clavier, d’accessibilité et de surfaces.

### Index de couverture UI

`card_motion`, `card_panel`, `chrome`, `edge_hint`, `halftone`, `icon_raster`, `icons`, `ligne`, `loader`, `lock_motion`, `lock_screen`, `motif`, `notifications`, `osd`, `panel_motion`, `panel_widgets`, `plate_shader`, `surfaces`, `tokens`.

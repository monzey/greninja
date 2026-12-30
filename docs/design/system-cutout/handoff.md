# Handoff — Redesign du Panneau Système Greninja · Motion Switcher Exact × Rail Disques

Maquette interactive finalisée (`iter-11`, `0` erreur dans `lint.json`, reprise intégrale de la finition visuelle `iter-10` notée **10/10** avec restauration du défilement anticipé exact `SpacesTrack` / `ensure_spaces_look_ahead` sur `SCROLL = 200 ms CURVE`). Les avertissements `out-of-bounds` correspondent uniquement aux cartes du rail horizontal plein bord `100vw` qui sortent volontairement de l'écran.

## 1. Références visuelles

- **Rendu principal (`1920 × 1080`, repos · rail disques plein bord)** : `final.png`
- **Planche contact (6 états, `1920 × 1080`)** : `sheet.png`
  1. `default` — Repos : 3 cartes stats `CPU`, `RAM`, `GPU` (données réelles `system.rs` uniquement, icônes natives Greninja sans conteneurs, sans chiffres `01–03`), pas de bouton `Échap Retour ×`, marques obliques `31°` masquées au repos, rail disques plein bord `100vw` sans titre ni fondu (`/` `68 %` = 15/22 segments cyan uniformes, `/home` `78 %`, `/mnt/games` `92 %`, `/mnt/archive` qui sort du bord droit).
  2. `enter-mid` — Entrée exacte du switcher (`t = 95 ms`) : translation depuis `(-4vw, +1vh)` sur `120 ms` (`TILE_ENTER`) avec stagger `14 ms` (`TILE_DELAY`) après `25 ms` (`BACKDROP_LEAD`) + trace blanche/cyan sur la déchirure zigzag (`t_in`) + snap du losange (`+26° → 0°`) + tracé d'entrée des courbes.
  3. `hover-cpu` — Survol carte `CPU` : **courbe nette sans glow flou**, **carte mate sans reflet diagonal**, lift franc `-14 px` (`-1.3vh`) sans décalage des voisins, cadre cyan `4 px` (`inset 2 px`) + écho cyan/encre + apparition des `3` traits `31°` + losange `+15° / 1.123×`.
  4. `hover-disk-games` — Survol souris sur `/mnt/games` : focus unique corail `92 %` (lift `-12 px`, marques `31°` sans rognage) + **défilement anticipé exact `SpacesTrack`** (`SCROLL = 200 ms CURVE`) qui révèle `/mnt/archive`.
  5. `hover-disk-archive` — Survol souris sur `/mnt/archive` : focus unique menthe `34 %` + suite immédiate du défilement anticipé (`200 ms CURVE`, sans verrou temporel bloquant) qui révèle intégralement `/mnt/backup` (`51 %`).
  6. `controls-active` — Sourdine (`MUET` corail `#FF887F`), lecteur média en pause (rail acier `#7192AB` + temps écoulé aligné `#A5BFD4`), confirmation inline 2 clics sur `ÉTEINDRE` avec barre de compte à rebours `6 px`.
- **Prototype interactif autonome** : `prototype.html` (source lisible complète : `prototype-source.html`)
- **Manifeste de mouvement** : `motion-manifest.json`

## 2. Tokens, icônes natives, typographie & géométrie

Strictement alignés sur `tokens/brand.tokens.json` (DA **Milotic** / palette **Ondée**, zéro couleur hors-token), sur `ui/src/panel_motion.rs`, sur `graphics/src/wgsl/panels.wgsl` et sur `ui/src/icons.rs` :

- **Couleurs (strictement `tokens/brand.tokens.json` + shader `panels.wgsl`)** :
  - Canvas `--n1` `#07121F`, Surface `--n2` `#081623`, Surface élevée `--n3` `#0C1C2C`, Encre `--ink` `#030B17`, Ombre `--shade` `rgba(3, 11, 23, 0.55)`
  - Filet repos / acier `--n4` `#7192AB`, Texte discret `--n5` `#A5BFD4`, Texte principal `--n6` `#EEFAFF`
  - Accent `--accent` `#45FAFF`, soft `--accent-soft` `rgba(69, 250, 255, 0.16)`
  - Succès `--succes` `#73F9BC`, Avertissement `--avertissement` `#FFBF65`, Erreur `--erreur` `#FF887F`
  - Facettes structurelles All-Out Cutout (`panels.wgsl`) : `#0E2338`, `#163652`, `#030B17`.
  - RAM en `--n6` (`#EEFAFF`), aucun lilas hors contrat.
  - **Zéro glow / blur** sur les courbes de stats ; **zéro reflet diagonal** sur les faces des cartes.
- **Icônes natives (`ui/src/icons.rs`, grille 32×32)** :
  - **Sans conteneur ni cadre** partout (`CPU`, `RAM`, `GPU`, disques, `Ethernet`, `Wi-Fi`, `Volume`) **SAUF** les 3 boutons de transport du lecteur média (`Previous`, `Play`/`Pause`, `Next`).
  - Réutilisation directe des 15 glyphes polychromes existants + ajout de `Icon::Disk` (32×32).
- **Typographie** (polices locales `docs/design/ligne-de-nuit/fonts/`) :
  - `Barlow Condensed` 900 italic : titre `PANNEAU SYSTÈME` (`76 px`), horloge `08:38` (`76 px`), noms stats (`42 px`), `%` stats (`66 px`) et disques (`38 px`), titres contrôles (`28 px`).
  - `Chakra Petch` 700 : date (`18 px`), libellés disques/contrôles (`11–14 px`), badges (`SYSTÈME`, `SAIN`, `ATTENTION`, `CRITIQUE`), pied de page (`14 px`).
  - `IBM Plex Mono` 500 : hôte/uptime, sous-titres réels `system.rs` (`4,2 GHz / 54 °C`, `13,4 Go / 32 Go`, `VRAM 6,1 / 12 Go · 58 °C`), points de montage, systèmes de fichiers/partitions, graduations `25/50/75`, touches `<kbd>`.
- **Géométrie & protections (`1920 × 1080`, `s = min(w/1920, h/1080)`)** :
  - Coins droits (`0 px`), inclinaison `-7°` (`LEAN = 0.12278456`), signature `3 traits à 31°` affichée uniquement au focus (`border > 0.01`).
  - **Zéro reflow des voisins au hover** : `border-width` constant `2 px` (focus `4 px` en `inset`), `minmax(0, 1fr)`, `translate` séparé de `transform`.
  - **Rail disques plein bord (`100vw`, sans fondu, sans titre)** : `overflow: clip`, cartes `518 × 134 px` (pas `538 px`), marge interne haute `30 px` pour accueillir le lift `-12 px` + les `3` traits `31°` sans rognage. Jauges `22` segments obliques remplies exactement à `round(percent / 100 * 22)`.
- **Convention SDF (`Iced/wgpu`, MSAA `1x` désactivé)** :
  - Antialiasing analytique systématique (`let aa = max(fwidth(d), 1.0 / min(res.x, res.y)); let alpha = 1.0 - smoothstep(-aa, aa, d);`) sans `step()` binaire.

## 3. Contrat d'animations — Calqué sur `ui/src/panel_motion.rs`, `shell/src/panel.rs` & `shell/src/lib.rs` (cf. `motion-manifest.json`)

Courbes exactes de `ui/src/panel_motion.rs` :
- `CURVE` (`chrome::STANDARD`) : `cubic-bezier(0.15, 0.82, 0.22, 1)`
- `EASE` (`panel_motion::EASE`) : `cubic-bezier(0.25, 0.1, 0.25, 1)`

| Élément / Zone | Constante native (`panel_motion.rs` / `panels.wgsl` / `lib.rs`) | Déclencheur | Propriétés / Uniforms | Durée & Courbe | Repos → Actif | Reduced-motion |
| --- | --- | --- | --- | --- | --- | --- |
| `scrim-system` | `PANEL_FADE` | Ouverture | `opacity: 0 → 1` | `245 ms`, `CURVE` | Transparent → Voile | Immédiat |
| Cartes stats (0..2) & cartes disques (3..7) | `BACKDROP_LEAD`, `TILE_ENTER`, `TILE_DELAY`, `shell/src/panel.rs:971` | Ouverture | `translate(-4vw, +1vh) → (0, 0)`, `opacity: 0 → 1`, trace lame zigzag (`t_in`), losange `+26° → 0°` | `120 ms`, stagger `14 ms` dès `25 ms`, `CURVE` | Hors cadre gauche-bas → posé | Immédiat |
| Piste `lift` (stats / disques / média) | `LIFT`, `panel.rs:974` | Hover / Focus | `translateY(-14px)` (`-1.3vh`) sur stats, `-12px` sur disques, `-6px` sur média | `190 ms`, `CURVE` | `0` → Soulevé | Sans translation |
| Piste `border` (cadre, écho, marques `31°`, ink, losange) | `BORDER`, `panels.wgsl:103,140,219` | Hover / Focus | Bordure `2px → 4px` (`inset`), écho `-6px` + encre `-9px`, `3` traits `31°` (`opacity 0→1`), `cut-ink (-6, -5px)`, `diamond (+15°, 1.123×)` | `180 ms`, `EASE` | Calme acier → Accent vif | Instantané |
| Piste `zoom` & `filter` | `ZOOM`, `FILTER` | Hover / Focus | `scale(1 → 1.028)` sur zone courbe (`1.055` pochette média), `brightness(0.95→1.04) saturate(0.95→1.06)` | `320 ms CURVE` / `240 ms EASE` | Retenu → Pleine clarté | Instantané |
| Glint net bord haut + Éclair zigzag + Wedge pulse (`edge`) | `EDGE`, `panels.wgsl:124,171-179,208-217` | Entrée focus/hover | Trait blanc net `38 %` bord haut (sans flou), éclair double couche sur zigzag, coin bas-droite `-7 px` (aucun reflet diagonal de face) | `340 ms`, `CURVE` | Balayage éclair unique | Désactivé |
| Courbes stats (tracé d'entrée + live, **sans glow**) | Extension `system.rs` | Ouverture / Survol / Tick `1,25 s` | `clip-path: inset(-12px 100% -12px -12px) → none`, trait net `2.6 → 3.2 px` (zéro flou/glow), point terminal `1.42×`, interpolation 44 pts (`240 ms`) | `380 ms CURVE` / `240 ms` | Tracé net → Live | Mise à jour directe sans tracé |
| **Défilement anticipé rail disques** | `SCROLL`, `ensure_spaces_look_ahead`, `Rail::update(CursorMoved)` | Déplacement réel souris sur une carte / `←` `→` / Molette | `translate3d(-scroll_x, 0, 0)`, `bufferRight = 0.78×step`, `bufferLeft = 0.65×step`, déclenché uniquement sur déplacement curseur réel (`Δ > 1.5 px`) pour zéro emballement et zéro latence de verrou | `200 ms`, `CURVE` | Glissement anticipé identique au switcher d'espaces | Saut direct |
| Lecteur média, Volume & Actions session | `TICK`, `HIGHLIGHT`, `LOCK_ICON`, `POWER_ICON`, `pulse_scale` | Clic / Mute (`M`) / 2 clics session | `trackSwap` (`240 ms`), `iconPop` (`0.65→1.14→1`), pause média alignée `#A5BFD4`, remplissage directionnel (`180 ms`), `lock` (`280 ms`), `reboot/poweroff` (`340 ms`), timer `4000 ms linear` | `120–340 ms`, `CURVE` | Calme → Actif → Validé | Conserve le délai `4000 ms` sans translation |

## 4. Frontière prototype / prod & points d'ancrage

- `ui/src/icons.rs` : ajouter `Icon::Disk` (grille 32×32) + exposer dans `ALL` et Showcase.
- `shell/src/system.rs` : ajouter `DiskSnapshot` via `sysinfo::Disks` (filtrer les pseudo-FS, distinguer `/` comme `SYSTÈME`) et mettre à jour `SystemMetrics::realistic_fixture()`.
- `ui/src/panel_motion.rs` : réutiliser directement `BACKDROP_LEAD`, `TILE_ENTER`, `TILE_DELAY`, `LIFT`, `BORDER`, `ZOOM`, `FILTER`, `EDGE`, `SCROLL`, `Pose`, `retarget`, `pose` pour les cartes stats et les cartes disques.
- `graphics/src/wgsl/panels.wgsl` & `shell/src/plate.wgsl` : réutiliser la peinture `All-Out Cutout` **sans reflet diagonal** (`slice = 0`) sur les cartes stats et les cartes disques, courbes nettes sans glow.
- `shell/src/lib.rs` & `shell/src/panel.rs` : refondre `system_view` (3 cartes stats sans chiffres ni sous-titres fictifs, icônes nues hors lecteur média, rail disques plein bord `100vw` sans titre avec `ensure_disks_look_ahead` calqué sur `ensure_spaces_look_ahead` et hit-test `CursorMoved` identique à `Rail`, suppression du bouton fermer haut droite).
- `showcase/src/main.rs` & `shell/README.md` : histoire navigable du panneau Système (repos, entrée `-4vw/+1vh`, survol CPU, survol disques avec look-ahead, contrôles actifs, mouvement réduit).
- **Frontière** : remplacer `SERIES`, `LIVE_NEXT`, `ALL_DISKS`, `TRACKS` par les vraies sources (`SystemMetrics`, `Clock`, `Player`, `SystemExecutor`).

## 5. Protocole de vérification post-implémentation

1. Dans `devenv shell` : `cargo fmt --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo test --workspace --locked`, `cargo test -p greninja-showcase --locked`.
2. Captures hors écran `iced_test` / Vulkan `wgpu` (`1920 × 1080`, 100 % et 200 %, polices locales) sous `target/visual-candidates/` pour `default`, `enter-mid`, `hover-cpu`, `hover-disk-games`, `hover-disk-archive`, `controls-active` et `reduced-motion`.
3. Revue comparative isolée (`smeargle-verify`, subagent frais) contre `sheet.png` / `final.png` et ce `handoff.md` jusqu'à `0 blocker` et `0 major`.
4. Recette manuelle courte Linux/Wayland (`greninja system`, vrais disques montés, look-ahead au survol souris/clavier, courbes live nettes sans glow, PipeWire, MPRIS, mouvement réduit, coût CPU/GPU nul au repos).

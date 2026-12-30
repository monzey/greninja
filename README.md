<p align="center">
  <img src="https://raw.githubusercontent.com/PokeAPI/sprites/master/sprites/pokemon/other/official-artwork/658.png" width="96" alt="Greninja" />
</p>

<h1 align="center">Greninja</h1>

<p align="center">
  Shell <strong>Wayland / Hyprland</strong> natif en <strong>Rust</strong> (<strong>Iced 0.14</strong> + <strong>wgpu</strong> + shaders <strong>WGSL</strong>), packaging <strong>Nix</strong> et direction artistique <em>Ligne de nuit</em>.
</p>

---

## En bref

Greninja remplace les composants d'un shell de bureau Hyprland par un binaire natif unique, pilotable au clavier, aux bords d'écran (`wlr-layer-shell`) et par CLI/socket :

- **Sélecteur d'espaces de travail** — Bord gauche ou `greninja spaces` : cartes inclinées `-7°` rendues par shader WGSL SDF analytique, portraits, fenêtres Hyprland confirmées par IPC et navigation clavier (`Tab`, flèches, `1–5`, `Entrée`, `Échap`).
- **Panneau Système** — Bord haut ou `greninja system` : horloge/date, métriques temps réel CPU/RAM (`sysinfo`), GPU (NVIDIA et Intel/AMD DRM), réseau, contrôle volume PipeWire (`wpctl`) et actions session (`greninja lock`, redémarrage, extinction avec confirmation intégrée pour les trois actions).
- **Lanceur & Picker générique** — Bord bas / `greninja launcher` pour rechercher applications `.desktop` et fenêtres Hyprland ; bord droit / `greninja picker` pour ouvrir une palette générique alimentée en JSON par n'importe quel outil externe (ex. Openvide) ou `~/.config/greninja/panels.json`.
- **OSD & Notifications natives** — `greninja osd` (volume/luminosité, transparent aux événements) et démon DBus `org.freedesktop.Notifications` (`zbus`) avec urgence, actions inline et mode Ne pas déranger (`greninja dnd`).
- **Écran de verrouillage natif** — `greninja lock [--reduced-motion]` (`ext-session-lock-v1` via `iced_sessionlock`) : remplace `hyprlock`, horloge et identité de session centrées, dalle de saisie fixe sans saut vertical, glyphes masqués `-7°`, bandeaux d'état (`Vérification PAM`, `Mot de passe incorrect` avec verrouillage temporaire `3 / 3`, `Session déverrouillée`) et authentification PAM asynchrone (`libpam.so.0`).
- **Rendu GPU sobre au repos** — Shaders WGSL (`Ligne.wgsl` + `greninja_graphics::PLATE`), 0 % CPU/GPU lorsque les panneaux sont fermés, respect de la préférence système `reduced-motion`.

### Navigation rapide

[Installation Nix / Home Manager](#installation-déclarative-nix--home-manager) · [Utilisation CLI](#utilisation) · [Développement & Vérification](#développement--vérification)

---

## Installation déclarative (Nix / Home Manager)

Le flake expose `packages.x86_64-linux.default` (binaire `greninja` wrappé avec ses polices `Barlow Condensed`, `Chakra Petch`, `IBM Plex Mono` et les bibliothèques Wayland/Vulkan) et `homeModules.default` :

```nix
# flake.nix
inputs.greninja.url = "github:monzey/greninja";

# Dans un module Home Manager
imports = [ inputs.greninja.homeModules.default ];
```

---

## Utilisation

Greninja est conçu pour être lancé par ta session Hyprland ; les raccourcis globaux restent configurés dans Hyprland (`hyprland.lua`) :

```sh
# Lancer le shell
greninja

# Ouvrir les panneaux depuis un raccourci Hyprland ou un terminal
greninja spaces
greninja system
greninja input --title "Nom du projet" --placeholder "Mon projet"
greninja launcher
greninja panel [ID]
greninja picker < spec.json

# OSD & Notifications
greninja osd --kind volume --value 64
greninja osd --kind volume --value 0 --muted
greninja notify --title "Build" --body "Terminé" --urgency normal
greninja dnd toggle

# Contrôle
greninja lock
greninja focus --output DP-1
greninja quit
```

Voir [`shell/README.md`](shell/README.md) pour le détail des options CLI, du socket `$XDG_RUNTIME_DIR/greninja/control.sock` et de `~/.config/greninja/panels.json`.

---

## Compositeur Wayland expérimental

Le [POC Smithay](compositor/README.md) se lance dans une fenêtre Wayland avec son propre socket. Son binaire est indépendant du shell installé par Home Manager.

## Développement & Vérification

Dans l'environnement `devenv shell` (ou `nix develop`) :

```sh
devenv shell -- cargo fmt --all -- --check
devenv shell -- cargo clippy --workspace --all-targets -- -D warnings
devenv shell -- cargo test --workspace
devenv shell -- cargo run --release -p greninja
```

Les sources visuelles et maquettes de référence vivent dans `tokens/brand.tokens.json`, `.agents/skills/brand-director/references/` et `docs/design/`. Les maquettes du lanceur, du verrou et de l’OSD importent `docs/design/tokens.css`, traduit depuis les tokens. Le test `tokens_css_matches_the_checked_in_file` refuse un fichier désynchronisé.

La [maquette Système et saisie](docs/design/system-input/handoff.md) sert de référence pour le lecteur MPRIS, les cartes réseau et audio, les confirmations et la commande `input`. [Inventaire des fonctions et contrat de saisie](shell/README.md#inventaire-système-et-saisie).
La [maquette Écran de verrouillage](docs/design/lock-screen/handoff.md) sert de référence pour `greninja lock` (6 états, ancrage central fixe, glyphes `-7°` et authentification PAM).
La [maquette Espaces All-Out Cutout](docs/design/workspaces-cutout/handoff.md) sert de référence pour `greninja spaces` (cartes `310 × 624 px`, cadrage portrait isotrope `1:1`, découpe zigzag double-encrée, facettes/losange et éclair au focus). Le clavier et la molette utilisent les dimensions des cartes affichées pour conserver une marge de 5 % en bout de liste.
La [maquette Panneau Système All-Out Cutout](docs/design/system-cutout/handoff.md) prépare la refonte cible du panneau Système (3 cartes stats `CPU` / `RAM` / `GPU` sans glow ni reflet diagonal, rail horizontal plein bord des disques montés avec défilement anticipé identique au sélecteur d’espaces, icônes natives sans conteneur hors boutons transport).

## Design system

Le [guide du Shell](shell/README.md#architecture-et-catalogue) décrit les bibliothèques et le catalogue interactif. Lancer le catalogue seul avec `devenv shell -- cargo run --locked -p greninja-showcase`.

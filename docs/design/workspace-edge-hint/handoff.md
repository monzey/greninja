# Handoff — Indicateur de bord Switcher de Workspace (Greninja · Milotic)

Maquette interactive validée par critique visuelle isolée (`iter-03` : score **9/10**, `0` blocker, `0` major ; `iter-04` : 2 micro-polissages mineurs appliqués — centrage vertical `+1.5 px` sous les 3 traits `31°` et cohérence terminal Kitty — `0` erreur / `0` avertissement `lint.json`).

## 1. Références visuelles

- **Rendu principal en contexte (`1920 × 1080`)** : `final.png` (`iter-04/states/desktop-contact.png` — bureau + approche bord bas + maintien contact `55 %` sur `02 / GRENINJA`)
- **Planche 1:1 complète (`1440 × 640`)** : `closeup-matrix.png` (`iter-04/states/closeup-matrix.png`)
- **Planche contact 5 états** : `sheet.png`
  1. `desktop-approach` (`1920 × 1080`) — Approche `≤ 64 px` du bord bas (`02 / GRENINJA`, jauge `0 %`)
  2. `desktop-contact` (`1920 × 1080`) — Maintien au bord bas `154 ms / 280 ms` (`02 / GRENINJA`, jauge cyan `55 %`)
  3. `desktop-long-name` (`1920 × 1080`) — Workspace au nom long (`05 / INFRASTRUCTURE-PROD`, `282 px`, jauge `100 %`)
  4. `switcher-close` (`1920 × 1080`) — Switcher ouvert (`workspaces-cutout`) + approche bord haut (`FERMER`, `200 px`, jauge `60 %`)
  5. `closeup-matrix` (`1440 × 640`) — Atelier 1:1 : cycle d'ouverture, 4 longueurs de noms, espace nommé, repli déconnecté, symétrie `FERMER` / `SYSTÈME`, contraste sur vrai fond clair, mouvement réduit et workspace purement numérique (`ESPACE 03`)
- **Prototype interactif autonome** : `prototype.html` (approche souris réelle à `64 px` du bord bas / bord haut, maintien `280 ms` ou clic direct, touches `1`–`6`, `M` planche 1:1, `R` mouvement réduit, `Échap` fermeture)
- **Rapport de run** : `report.html`
- **Manifeste de mouvement** : `motion-manifest.json`

## 2. Tokens, géométrie, typographie & motion

Strictement alignés sur `tokens/brand.tokens.json` (palette **Ondée** / DA **Milotic**), `docs/design/tokens.css` et `ui/src/edge_hint.rs` :

- **Couleurs** :
  - Encre halo extérieur : `#030B17` (`color.frame.ink` / `--ink`) — `2 px` autour du cadre acier (détachement garanti y compris sur fenêtre blanche / fond clair)
  - Filet repos : `#7192AB` (`color.frame.idle` / `--n4`) — `2 px` physiques
  - Surface intérieure : `#081623` (`color.surface.default` / `--n2`)
  - Préfixe discret (`01`, `02`, `ESPACE`) : `#A5BFD4` (`color.text.muted` / `--n5`)
  - Séparateur oblique : `#7192AB` (`--n4`), opacité `0.85`, largeur `1.5 px`, hauteur `11 px`, inclinaison `-31°` (`/`)
  - Libellé principal, 3 traits `31°` et jauge de contact : `#45FAFF` (`color.accent.default` / `--accent`)
- **Typographie** (polices locales `docs/design/ligne-de-nuit/fonts/`) :
  - Nom du workspace / `FERMER` / `SYSTÈME` / `ESPACES` / `ESPACE 03` : `Barlow Condensed` 900 italic, `20 px`, majuscules, `line-height: 1`
  - Préfixe numérique (`01`, `02`, …) ou `ESPACE` : `IBM Plex Mono` 500, `12 px`, `tabular-nums`, centré optiquement sur l'axe médian des capitales de `Barlow Condensed`
- **Géométrie (100 % portable `iced::widget::canvas` / SDF analytique sans MSAA)** :
  - Hauteur : **`30 px`** cadre acier (`32 px` halo encre extérieur, `28 px` surface intérieure), coins droits `0 px`
  - Largeur adaptative bornée : **`MIN_WIDTH = 200 px`**, **`MAX_WIDTH = 340 px`**
    - Formule : `W = clamp(ceil(largeur_contenu + 72), 200, 340)` (marges horizontales `30 px` nets par côté dans le cadre `W`, surface Wayland de `348 × 32 px`)
    - Exemples vérifiés : `01 / WEB` → `200 px`, `02 / GRENINJA` → `200 px`, `ESPACE / MILOTIC` → `200 px`, `ESPACES` / `FERMER` / `SYSTÈME` / `ESPACE 03` → `200 px`, `05 / INFRASTRUCTURE-PROD` → `282 px`, `06 / ARCHITECTURE-DISTRIBUÉE-PRODUCTION` → `340 px` avec troncature ellipse `…` uniquement sur le nom (`06 / ARCHITECTURE-DISTRIBUÉE-P…`)
  - Inclinaison constante : **`-7°`** (`dx/dy = -0.123`, pente `/`, haut décalé vers la droite) sur **les deux bords** (haut et bas), identique à `SYSTÈME` / `FERMER` (`ui/src/edge_hint.rs`)
  - Trois traits obliques `motif::BANDS` (`7–11%`, `15–23%`, `27–100%` sur `44 × 5 px`) : placés côté **intérieur droit** (`y = 25..30` depuis le bord écran, soit haut-droit pour le bord bas et bas-droit pour le bord haut), à `~10 px` du bord droit, avec pente écran constante **`-31°`** (`dx/dy = -0.60`, `/`) sur haut ET bas
    - **Note de correction pour `ui/src/edge_hint.rs`** : remplacer la pente `0.6 - direction * 0.123` par `direction * (0.6 - 0.123)` (avec décalage `mark_start = half - 54. - if direction < 0. { 3. } else { 0. }`) afin que les 3 traits conservent la même orientation `-31°` (`/`) sur le bord bas comme sur le bord haut
  - Jauge de contact : barre cyan `#45FAFF` de **`3 px`** de haut, plaquée contre le bord d'écran (`y = 0..3`), progressant symétriquement depuis le centre sur toute la largeur intérieure `W - 4 px`
  - Centrage vertical du texte : centré dans la bande utile `[3 px .. 25 px]` (`~3 px` d'encre sombre au-dessus de la jauge `3 px` et `~3 px` sous les 3 traits `5 px`)

## 3. Contrat d'animations & shaders

Référence complémentaire : `motion-manifest.json`. Aucun shader WGSL spécifique requis (géométrie 2D vectorielle / `Canvas` ou SDF `plate.wgsl` sans MSAA).

| Élément / Zone | Type | Déclencheur | Propriétés | Durée & Courbe | Repos → Actif | Reduced-motion |
| --- | --- | --- | --- | --- | --- | --- |
| Languette bord bas (ouverture Workspace) | État / Transition | Pointeur `≤ 64 px` du bord bas (`spaces_edge: bottom`) | `visibility` (`0 → 1`), translation verticale `32 px → 0 px`, opacité `0 → 1` | `120 ms`, `cubic-bezier(0.15, 0.82, 0.22, 1)` | Masquée (0 % CPU/GPU) → visible | Apparition instantanée (`0 ms`), sans glissade |
| Jauge de contact cyan `3 px` (bord bas ou haut) | État / Temps linéaire | Pointeur sur la bande `strip_px` (bord d'écran) | `progress` (`0 → 1`), largeur centrée `0 → (W - 4) px` | `delay_ms` (`280 ms` défaut), linéaire | `0 px` → pleine largeur intérieure | Jauge pleine fixe `100 %` dès contact ; délai `280 ms` conservé |
| Retrait languette | État / Transition | Sortie de la zone `64 px` ou ouverture/fermeture | `visibility` (`1 → 0`), `progress → 0` immédiat | `120 ms`, `cubic-bezier(0.15, 0.82, 0.22, 1)` | Visible → masquée (arrêt des frames) | Disparition instantanée |
| Languette bord haut (`FERMER`) | État / Transition | Switcher ouvert + pointeur `≤ 64 px` du bord haut | `visibility` (`0 → 1`), translation `-32 px → 0 px`, opacité `0 → 1` | `120 ms`, `cubic-bezier(0.15, 0.82, 0.22, 1)` | Masquée → visible (`200 × 30 px`) | Apparition instantanée |

## 4. Comportements & états validés

1. **Formatage du libellé selon les données Hyprland (`Snapshot.active` + `Snapshot.workspaces`)** :
   - Workspace numéroté avec nom distinct (`id: Number(n)`, `clean_name != n.to_string()`) : préfixe `format!("{n:02}")` + séparateur `/` + `clean_name.to_uppercase()` (ex. `02 / GRENINJA`).
   - Workspace purement numérique (`id: Number(n)`, `clean_name == n.to_string()`) : sans préfixe ni slash → `format!("ESPACE {n:02}")` (ex. `ESPACE 03`).
   - Workspace nommé sans entier (`id: Named(_)`) : préfixe `ESPACE` + séparateur `/` + `clean_name.to_uppercase()` (ex. `ESPACE / MILOTIC`).
   - Repli (Hyprland indisponible ou moniteur sans workspace résolu) : sans préfixe → `ESPACES` (`200 × 30 px`, symétrique exact de `SYSTÈME`).
2. **Ouverture au bord bas (`spaces_edge == bottom`, défaut)** : approche `≤ 64 px` → glissade en `120 ms` ; maintien sur `strip_px` → jauge `3 px` sur `280 ms` → ouverture du switcher ; sortie avant expiration annule et remet `progress = 0` ; clic sur la bande ouvre immédiatement.
3. **Fermeture au bord haut (switcher ouvert)** : approche `≤ 64 px` du bord supérieur → languette miroir `FERMER` (`200 × 30 px`) ; maintien `280 ms` sur la bande haute ferme le switcher (suspendu si la recherche ou une interaction modale bloque le geste).
4. **Exclusion mutuelle & multi-écrans** : un seul indicateur actif à la fois par moniteur survolé ; le nom affiché est toujours celui du workspace actif **du moniteur sous le pointeur** ; surface `Layer::Overlay`, `events_transparent: true`, `exclusive_zone: 0`, `keyboard_interactivity: None`.
5. **Troncature & débordement** : largeur bornée `[200, 340] px` ; seul le nom du workspace est tronqué avec `…`, le préfixe (`06`) reste toujours intégralement lisible.
6. **Mouvement réduit** : respect prioritaire de `org.freedesktop.appearance / reduced-motion` et `--reduced-motion` ; pas d'animation de glissade, signal fixe `100 %` au contact, délai `280 ms` préservé.

## 5. Frontière prototype / prod & points d'ancrage

- **`ui/src/edge_hint.rs`** :
  - Étendre `Action` / `Signal` pour supporter le bord (`EdgeSide::Top | EdgeSide::Bottom`), un contenu structuré (`prefix: Option<String>`, `label: String`), la largeur adaptative `[200, 340]` avec troncature ellipse du nom seul, le halo encre `#030B17`, et la pente unifiée `-31°` (`/`) des 3 traits `motif::BANDS`.
- **`shell/src/wayland.rs`** :
  - Ajouter `hint_surface_for(output, side)` (ancrage `Anchor::Top` ou `Anchor::Bottom`, `size: Some((348, 32))`, `events_transparent: true`, `exclusive_zone: Some(0)`).
- **`shell/src/hyprland.rs`** :
  - Étendre la détection d'approche `j/cursorpos` à la bande basse de `64 px` de chaque moniteur (en plus de la bande haute) afin d'alimenter `spaces_edge: bottom` sans polling quand un panneau est ouvert.
- **`shell/src/main.rs`** :
  - Étendre `sync_hint` : au repos, gérer `system_edge == Top` (`SYSTÈME`) ET `spaces_edge == Bottom` (nom du workspace actif résolu sur `state.snapshot` pour le moniteur courant) ; lorsque `state.panel == Some((key, Edge::Left))` (switcher ouvert), suivre la distance au bord haut et afficher `FERMER` + `CloseDue`.
- **`showcase/src/main.rs` & `showcase/src/preview.rs`** :
  - Ajouter les variantes Workspace (nom court, standard, long, tronqué, espace nommé, numérique pur, repli, fermeture bord haut) dans l'histoire `edge_hint` avant branchement métier, et mettre à jour l'inventaire dans `shell/README.md`.
- **Frontière** : ignorer les données mockées `WORKSPACES` et le fond `workspaces-panel.png` du prototype ; lire uniquement `state.snapshot.active` et `state.snapshot.workspaces`.

## 6. Protocole de vérification post-implémentation

1. **Tests automatisés hors écran (dans `devenv shell`)** :
   - `cargo fmt --check`
   - `cargo clippy --workspace --all-targets --locked -- -D warnings`
   - `cargo test -p greninja-showcase --locked`
   - `cargo test --workspace --locked` (étendre `shell/tests/edge_hint.rs` pour générer les captures `target/visual-candidates/edge-hint/` couvrant ouverture workspace `0 / 140 / 279 ms`, nom court/long/tronqué, espace nommé, numérique pur, repli, fermeture bord haut et mouvement réduit à `1×` et `2×`).
2. **Critique visuelle comparative isolée (`smeargle-verify`)** :
   - Lancer un subagent critique frais comparant `closeup-matrix.png` + `final.png` + `handoff.md` aux captures natives produites sous `target/visual-candidates/edge-hint/`.
   - Corriger tout écart `blocker` ou `major` jusqu'à `0 blocker` et `0 major` (max 3 tours).
3. **Recette manuelle Wayland/Hyprland (séparée)** :
   - Vérifier sur session Wayland réelle que la surface `greninja-edge-hint` bas laisse passer les clics (`events_transparent: true`), n'ajoute aucune zone exclusive, suit le changement de workspace actif par moniteur, et respecte le délai `280 ms` à l'ouverture (bord bas) et à la fermeture (bord haut).

# Handoff — Switcher d'espaces Greninja · All-Out Cutout × Portraits isotropes

Maquette interactive validée par critique visuelle isolée (`iter-02` : score **9/10**, `0` blocker, `0` major ; `iter-03` : 3 micro-polissages appliqués, `0` erreur / `0` avertissement `lint.json`).

## 1. Références visuelles

- **Rendu principal (`1920 × 1080`)** : `final.png`
- **Planche contact (4 états, `1920 × 1080`)** : `sheet.png`
  - `default` — 5 espaces (`01 WEB`, `02 GRENINJA [ACTIF]`, `03 TEST`, `04 CONF [FOCUS]`, `05 AGENT`)
  - `focus-active` — Focus cyan combiné au badge `ACTIF` sur `02 GRENINJA`
  - `filtered` — Recherche active (`« kit »`, `2 espaces`, bouton effacer `×`, pied de page `Effacer · Fermer`)
  - `empty` — État vide recherche (`« zzzz »`, panneau `00 // AUCUNE CORRESPONDANCE` habillé All-Out Cutout)
- **Référence avant** : `before/render.png` (`target/visual-candidates/wgpu-spaces-1920.png`)
- **Prototype interactif autonome** : `prototype.html` (survol, clic focus / 2e clic slash, `Ctrl+J`/`Ctrl+K`/flèches, recherche temps réel, `Échap`)
- **Rapport de run** : `report.html`

## 2. Tokens, géométrie, typographie & motion

Strictement alignés sur `tokens/brand.tokens.json` (palette **Ondée** / DA **Milotic**) et `docs/design/all-out-cutout/` :

- **Couleurs** :
  - Canvas `#07121F`, Surface `#081623`, Surface élevée `#0C1C2C`, Encre `#030B17`
  - Filet repos `#7192AB`, Texte `#EEFAFF`, Texte discret `#A5BFD4`
  - Accent focus & badge `ACTIF` `#45FAFF`, Validation All-Out Slash `#73F9BC`
  - Facettes All-Out Cutout : `#0E2338` (secondaire), `#163652` (facette droite), encre `#030B17`
- **Typographie** (polices locales `docs/design/ligne-de-nuit/fonts/`) :
  - `Barlow Condensed` 900 italic : titre `ESPACES DE TRAVAIL` (`80 px`), numéros (`62 px`, contour `#07121F`), noms d'espaces (`44 px`, contour `#030B17`).
  - `Chakra Petch` 700 : liste de fenêtres (`16 px`), badge `ACTIF` (`14 px`, uppercase), contrôles et pied de page (`16 px`).
  - `IBM Plex Mono` 500 : compteur (`13 px`), touches `<kbd>` (`14 px`), code état vide (`13 px`).
- **Dimensions des cartes (référence `1920 × 1080`, facteur d'échelle `s = min(w/1920, h/1080)`)** :
  - Carte : **`310 × 624 px`** (`h = (size.height * 0.578).min(size.width * 0.325)`, `card_w_inner = 310 * s`, `gap = 22 * s`, `step = 332 * s`), coins droits `0 px`, inclinaison `-7°` (`LEAN = 0.12278456`).
  - Zone portrait : top `~74–78 %` de la carte (`492 * s` derrière la couture zigzag), avec **échantillonnage strictement isotrope `1:1`** :
    - `cast.png` (`1774 × 887`, 5 tranches de `354.8 × 887`).
    - En WGSL (`shell/src/plate.wgsl`, `kind == 0`) : remplacer `let slice_h = slice_w * 1.30;` par un ratio calculé dynamiquement depuis les dimensions réelles rendues (`let tex_per_px = slice_w / visible_w; let slice_h = art_h * tex_per_px;` avec `y_off = (dims.y - slice_h) * 0.13`), ce qui supprime définitivement l'écrasement vertical (~23 %) observé auparavant.
  - Motifs **All-Out Cutout** sur la zone basse (`y ∈ [432, 624]` en repère redressé `402 × 624`, 100 % portables en SDF analytique dans `plate.wgsl`) :
    - Couture diagonale en zigzag (pente montante gauche `y ≈ 472` → droite `y ≈ 432`, variation déterministe par `card_seed`) avec ombre double-encrée `#030B17` décalée `(-4, -12)` au repos et soulevée `(-11, -17)` au focus.
    - Facettes anguleuses `#0E2338` et `#163652` ancrées dans la moitié droite visible (zone gauche calme pour les titres de fenêtres).
    - Coin bas-droit biseauté `#030B17`, éclat accent (`14 %` repos → `30 %` focus) et **losange évidé** (`#030B17` + contour accent `2.2 px`, rotation `+15°` et échelle `1.12` au focus), positionné à l'intérieur du bord droit incliné (`x ≈ 274..304`, `y ≈ 554..592`).
    - Trait zigzag accent (`2.2 px` `#7192AB` repos → `3.2 px` `#45FAFF` focus + glint blanc `280 ms`).
- **Motion** :
  - Courbe unique `cubic-bezier(0.15, 0.82, 0.22, 1)`.
  - Focus : soulèvement carte `-14 px` (`190 ms`), zoom portrait `1.055×` (`280 ms`), soulèvement de l'ombre d'encre de la découpe + rotation du losange + glint zigzag.
  - Validation : flash All-Out Slash `#73F9BC` sur la bordure, la couture et un fin ruban diagonal (jamais de voile opaque sur le portrait).
  - `@media (prefers-reduced-motion: reduce)` / `d.reduced` : désactive les déplacements et glints, conserve la géométrie et le focus cyan.

## 3. Comportements & états validés

1. **Repos (`default`)** : 5 cartes alignées entre les marges `96 px` gauche/droite (axe bouton `Retour ×`), portraits désaturés (`0.58`) / assombris (`0.76`), filet `2 px` `#7192AB`.
2. **Focus (`04 CONF` / `02 GRENINJA`)** : filet `4 px` `#45FAFF` + écho bas-gauche + 3 traits `31°`, portrait plein contraste, badge `ACTIF` conservant une marge d'encre nette (`+4..6 px`) sous la bordure cyan.
3. **Recherche temps réel (`filtered`)** : filtre sur nom d'espace, numéro ou titre de fenêtre ; compteur `N espaces` / `N espace`, bouton `×` visible, pied de page `Échap Effacer · Fermer`.
4. **État vide (`empty`)** : panneau `00 // AUCUNE CORRESPONDANCE` habillé All-Out Cutout (3 traits `31°`, facettes droites + losange, bouton `Effacer le filtre`).
5. **Défilement > 5 espaces** : largeur fixe de carte conservée (zéro écrasement), indicateur discret `+N` à droite.

## 4. Frontière prototype / prod & points d'ancrage

- **Fichiers cibles** :
  - `shell/src/panel.rs` (`animated_spaces`) : ajuster `h`, `step`, `card_w`, marges titre/info (`ws-name` nettement au-dessus de la couture zigzag, marge badge `ACTIF`, padding liste de fenêtres).
  - `shell/src/plate.wgsl` (`kind == 0`) : échantillonnage isotrope de `cast_tex` + ajout des SDF analytiques All-Out Cutout (déchirure zigzag double-encrée, facettes `#0E2338`/`#163652`, coin bas-droit + losange évidé).
  - `shell/src/plate_shader.rs` : passer la graine `card_seed` et les états `lit` / `slice_t` si nécessaires au shader `kind == 0`.
  - `shell/src/card_panel.rs` (`open_empty_state`) : habillage All-Out Cutout cohérent si l'état vide partage le même helper.
- **Frontière** : ignorer les tableaux fictifs `BASE_WORKSPACES` / `EXTRA_WORKSPACES` du prototype ; conserver strictement les données réelles de `ShellState` (`state.snapshot.workspaces`, `state.snapshot.windows`, `state.snapshot.active`, `state.spaces_query`).

## 5. Protocole de vérification post-implémentation

1. Dans `devenv shell` : exécuter `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, et les tests hors écran `iced_test` + captures Vulkan/wgpu produisant `target/visual-candidates/wgpu-spaces-1920.png`.
2. Lancer un **subagent critique visuel isolé** (sans historique d'édition du code) comparant `final.png` / `sheet.png` (maquette) à `target/visual-candidates/wgpu-spaces-1920.png` (rendu réel) selon `handoff.md`.
3. Corriger tout écart `blocker` ou `major` puis re-capturer jusqu'à `0 blocker` et `0 major` (max 3 tours).
4. Joindre les captures avant/maquette/implémentation et le verdict critique final au compte rendu.

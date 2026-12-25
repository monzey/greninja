# Handoff — Lot 3 `milotic-shell` : Bureau, Lanceur d'apps & Panel générique (« Ligne de nuit »)

## 1. Références visuelles

- **Planche contact (6 états, 1920 × 1080, WebGPU)** : `sheet.png` (`bureau`, `lanceur-apps`, `scroll-anticipe`, `recherche-active`, `panel-generique-openvide`, `aucun-resultat`)
- **Rendu de référence (Lanceur d'apps)** : `final.png`
- **Prototype interactif autonome** : `prototype.html` (source lisible sans base64 : `prototype-source.html`) — à ouvrir dans Chromium avec WebGPU ; sans WebGPU, le bureau, les bords d'accès, le scroll anticipé et toutes les animations CSS restent 100 % fonctionnels
- **Shader GPU & assets partagés (DA « Ligne de nuit »)** :
  - `../ligne-de-nuit/Ligne.wgsl`
  - `../ligne-de-nuit/assets/city.png` et `../ligne-de-nuit/mask.png`
  - Polices embarquées localement : `../ligne-de-nuit/fonts/barlowcondensed.ttf`, `../ligne-de-nuit/fonts/chakrapetch.ttf`, `../ligne-de-nuit/fonts/ibmplexmono.ttf`

---

## 2. Architecture : un panel dédié par usage + moteur générique de liste verticale

En continuité directe du bureau existant (`docs/design/ligne-de-nuit/`) :
- **Accès par les bords** (zone `4 px`, survol `120 ms` ou clic immédiat, exclusif entre panels) :
  - **Bord bas (`#edgeBottom`, ou touche `L`)** → ouvre le **Lanceur d'applications** (`Applications & Lanceur`).
  - **Bouton `OPENVIDE O` sur le bureau** (ou **bord droit `#edgeRight`**, ou touche `O`) → ouvre le **Panel générique de cartes** (illustré ici avec **Openvide Sets** : sets, dépôts et worktrees).
  - Les bords haut (`Système`) et gauche (`Espaces de travail`) restent dédiés aux Lots 1–2 existants.
- **Contrat générique réutilisable (`CardPanel`)** : un seul composant de liste verticale inclinée à `-7°` alimente indifféremment le Lanceur d'apps, un futur panel Openvide ou tout autre sélecteur (`id`, `title`, `desc`, `cmd`, `tag`, `isActif?`, `live?`, `icon`, `ctaLabel`, `ctaBusy`).

---

## 3. Tokens, typographie, forme & motion

Strictement alignés sur `tokens/brand.tokens.json` et `.agents/skills/brand-director/references/art-direction.md` :

### Palette Ondée
- **Canvas** : `#07121F`, **Surface** : `#081623`, **Surface élevée** : `#0C1C2C`, **Encre** : `#030B17`
- **Filet au repos** : `#7192AB` (`2 px`), **Texte principal** : `#EEFAFF`, **Texte discret** : `#A5BFD4`, **Texte sur accent** : `#07121F`
- **Accent unique** : `#45FAFF` (`3 px` au focus + écho cyan décalé), **Accent doux** : `rgba(69, 250, 255, 0.16)`
- **États** : Succès `#73F9BC` (validation/activation), Avertissement `#FFBF65`, Erreur `#FF887F`

### Géométrie, diagonale `-7°`, liste ouverte & aide sans conteneur
- **Coins** : strictement droits (`0 px` partout). Zéro halo néon.
- **Zéro bloc englobant & zéro scrollbar** : aucun conteneur autour de la liste ; les cartes verticales inclinées à `-7°` (contenu textuel redressé à `+7°`) flottent directement sur le voile sombre + grain halftone exact du switcher de workspaces (`radial-gradient(#7acee82b 1px, transparent 1px) 0 0 / 6px 6px`, `mask-image: linear-gradient(25deg, black, transparent 55%, black)`) + `city.png` + `Ligne.wgsl`, et sortent librement par le bord bas de l'écran (`scrollbar-width: none`).
- **Boutons alignés sur la diagonale `-7°`** : tous les boutons, tuiles icônes et pastilles (`#leave`, `#clear-btn`, `.count-pill`, `.card-tile`, `.card-tag`, `.card-cta`, `.empty-reset`) suivent strictement l'inclinaison `-7°` de leur conteneur.
- **Scroll vertical anticipé (offset 2–3 items)** : `ensureLookAheadScroll()` déclenche le défilement fluide dès que la sélection approche à `2,65` hauteurs d'item du bord bas (ou `2,1` du bord haut), gardant 2 à 3 items visibles devant la sélection avant qu'elle n'approche du bord d'écran.
- **Aide clavier sans conteneur** : les indices (`↑` `↓` `Naviguer`, `Échap` `Effacer · Fermer`, `Entrée` `Lancer / Ouvrir`), le résumé de sélection et le toast flottent librement en bas à droite sans aucune boîte ni bordure.
- **Motif signature** : 3 traits obliques à `31°` sur le bord supérieur droit du champ de recherche et de la carte sélectionnée.

### Mouvement & Shader GPU (`cubic-bezier(.15, .82, .22, 1)`)
- **Champ de recherche sans conteneur en `Barlow Condensed 900 italic`** : même police display que les titres des cartes (`34 px`, majuscules), posé sur un simple filet inférieur `3 px` cyan (avec les 3 traits à `31°` à droite), sans boîte englobante.
- **Animations à chaque lettre tapée dans la recherche** :
  - Chaque nouvelle lettre entrée s'anime individuellement (`charSlashIn`, `180 ms`, glissement diagonal + flash blanc → cyan → texte).
  - Reflet rapide sur le filet inférieur (`searchTypeGlint`, `220 ms`), pulsation de l'icône loupe (`160 ms`) et snap cyan du compteur (`180 ms`).
  - Entrée en cascade nerveuse des cartes filtrées (`cardFilterIn`, `180 ms`, `translateX(-14px → 0)`, décalage `22 ms` plafonné aux 6 premières cartes).
  - Apparition animée du surlignage continu (`hlPop`, `160 ms`, `padding: 0`) + micro-impulsion shader `Ligne.wgsl` (`pulse = 0.18`).
- **Animations au changement de sélection (clavier `↑`/`↓` ou survol, tout item)** :
  - Accroche horizontale (`cardSnap`, `190 ms`, `translateX(12px)`), balayage diagonal cyan/blanc (`cardSlice`, `280 ms`), reflet du bord supérieur (`drawEdge`, `340 ms`), glissement du texte (`180 ms`), impulsion de la tuile et entrée du CTA (`190 ms`), micro-impulsion `Ligne.wgsl` (`pulse = 0.32`).
- **Animations à la validation / activation (`Entrée` ou clic, tout item)** :
  - Impact horizontal sec (`cardConfirm`, `240 ms`, sans rebond), lame diagonale succès `#73F9BC` (`activateSlash`, `260 ms`), bascule temporaire (`460 ms`) de la bordure, tuile et pastille (`Lancement… ↵` / `Ouverture… ↵`) en `#73F9BC`, éclair plein `Ligne.wgsl` (`pulse = 1.0`) et toast discret.
- **`prefers-reduced-motion: reduce`** : coupe toutes les transitions/animations CSS et la pluie/éclair du shader tout en gardant le focus cyan et les badges `ACTIF` visibles.
- **Shader `Ligne.wgsl`** : groupe 0 binding 0 `struct Uniforms { size: vec2f, time: f32, pulse: f32, base: vec4f, hot: vec4f, cool: vec4f }` (64 octets), binding 1 `strokes: texture_2d<f32>` (`mask.png`, `rgba8unorm`), binding 2 `linearClamp: sampler`.

---

## 4. Frontière prototype / prod & points d'ancrage (`milotic-shell`)

Ignorer les listes mockées `PANELS.apps` / `PANELS.openvide` et le toast simulé ; reprendre l'ouverture par le bord bas, le moteur générique de liste verticale, le scroll anticipé et les animations.

Points d'ancrage dans le dépôt :
- `shell/src/tokens.rs`, `shell/src/motif.rs`, `shell/src/ligne.rs` : tokens Ondée, motif 3 traits à `31°`, shader `Ligne.wgsl`.
- `shell/src/panel.rs` & `shell/src/main.rs` : ajouter une surface de bord bas par sortie Wayland (délai `120 ms` / clic, exclusion avec Espaces et Système, prise/restitution clavier).
- Nouveaux modules `shell/src/card_panel.rs` (panel générique vertical réutilisable pour Openvide) et `shell/src/launcher.rs` (source `.desktop` `XDG_DATA_DIRS` + lancement détaché).

---

## 5. Protocole de vérification post-implémentation

1. **Tests automatisés hors écran (`iced_test`)** dans `shell/tests/` (sans fenêtre de bureau, sans toucher au clavier/focus/préférences du poste) :
   - Ouverture par bord bas, filtrage temps réel, calcul de scroll anticipé (offset 2–3 items), navigation `↑`/`↓`/`Entrée`/`Échap`, état vide, et instanciation du panel générique.
   - Captures candidates sous `target/visual-candidates/` pour les états clés (`bureau`, `lanceur-apps`, `scroll-anticipe`, `recherche-active`, `panel-generique-openvide`, `aucun-resultat`) à `1920×1080`.
2. **Qualité Rust** : `cargo fmt --check`, `cargo clippy`, `cargo test` dans `devenv shell`.
3. **Critique visuelle comparative isolée** : subagent critique frais comparant `docs/design/launcher/sheet.png` + `handoff.md` aux captures `target/visual-candidates/` (JSON strict, correction de tout `blocker`/`major`, max 3 tours).
4. **Recette manuelle séparée** : distinguer le vérifié hors écran de la recette Linux/Wayland/Hyprland (bord bas réel, prise/restitution clavier, lancement `.desktop`).

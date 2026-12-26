# Handoff — Greninja : Fonds de cartes Persona 5 × Milotic

Maquette multi-panels validée par critique visuelle isolée (`iter-03`, score **9/10**, `0` défaut).

## 1. Références visuelles

- **Planche contact (6 écrans, 1920 × 1080)** : `sheet.png`
  - `system-calling` — Panneau Système · **A — Calling Card** (bandes biseautées, chevrons, halftone manga)
  - `system-starburst` — Panneau Système · **B — Phantom Starburst** (rayons anguleux + étoiles 5 branches isotropes)
  - `system-cutout` — Panneau Système · **C — All-Out Cutout** (éclats déchirés en zigzag double-encrés sans halftone)
  - `launcher-starburst` — Lanceur d'applications · **B — Phantom Starburst**
  - `openvide-cutout` — Openvide Sets · **C — All-Out Cutout**
  - `osd-notifs-calling` — OSD & Notifications · **A — Calling Card**
- **Rendu principal** : `final.png`
- **Prototype interactif autonome** : `prototype.html` (`1`–`4` pour changer de panel, `0` / `A` / `B` / `C` pour comparer Avant et les 3 pistes Persona 5 en direct)

## 2. Tokens, forme & portage GPU (`shell/src/plate.wgsl`)

Toutes les pistes respectent strictement la palette Ondée (`#07121F`, `#081623`, `#030B17`, `#7192AB`, `#45FAFF`, `#CDABFF`, `#73F9BC`, `#FF887F`), les coins droits `0 px`, l'inclinaison `-7°` et les 3 traits `31°`.

**Avantage clé pour `plate.wgsl`** : les 3 pistes sont **100 % procédurales en SDF analytique WGSL** (aucune texture bitmap nécessaire, résolution infinie, zéro scintillement grâce à une graine `card_seed` indépendante de `u.bounds.xy`) :
- **Isotropie garantie** : toutes les étoiles (`B`), chevrons (`A`) et éclats en zigzag (`C`) sont évalués en coordonnées physiques isotropes ancrées au bord droit (`p_iso = (p - anchor) / s`), jamais étirées sur les cartes larges/plates.
- **Micro-cartes carrées** (Verrouiller, Redémarrer, Éteindre) : traitement dédié simplifié (biseau diagonal en coin bas-droit + hachures `31°` sur Éteindre, sans étoile complète).
- **Lisibilité protégée** : zone gauche calme, atténuation derrière les pourcentages (`26 %`, `42 %`, `67 %`, `64 %`) et les horodatages de notifications.

## 3. Points d'ancrage prod & vérification post-implémentation

- Fichiers cibles : `shell/src/plate.wgsl` et `shell/src/plate_shader.rs` (uniquement les fonds de cartes, aucun changement de layout).
- Vérification : `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, tests hors écran `iced_test` + Vulkan/wgpu (`system_gpu_smoke`, `wgpu_sdf_candidates_1920`, `wgpu_lot4_osd_notifications_candidates_1920`) et critique visuelle comparative isolée (`smeargle-verify`).

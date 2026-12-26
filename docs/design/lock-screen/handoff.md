# Handoff — Lock Screen `greninja` (« Milotic / Ligne de nuit »)

## 1. Références visuelles

- **Planche contact (6 états, 1920 × 1080)** : `sheet.png` (`idle`, `typing`, `caps-lock`, `error`, `verifying`, `unlocked`)
- **Rendu verrouillé au repos** : `final.png`
- **Rendu mot de passe incorrect** : `error.png`
- **Prototype interactif autonome** : `prototype.html` (source lisible sans base64 : `prototype-source.html`, icônes Lucide inlinées ; taper `greninja` ou `milotic` + `Entrée` pour simuler le déverrouillage, tout autre mot de passe pour tester les erreurs `1/3` → `3/3`, `Échap` pour effacer, `F5`–`F9` pour basculer directement entre les états, `?live=1` pour l'horloge en temps réel)
- **Assets partagés (DA « Ligne de nuit »)** :
  - `../ligne-de-nuit/assets/city.png`
  - Polices locales : `../ligne-de-nuit/fonts/barlowcondensed.ttf`, `../ligne-de-nuit/fonts/chakrapetch.ttf`, `../ligne-de-nuit/fonts/ibmplexmono.ttf`

---

## 2. Tokens, typographie, forme & motion

Strictement alignés sur `tokens/brand.tokens.json`, `.agents/skills/brand-director/references/art-direction.md` et `docs/design/system-input/handoff.md` :

### Palette Ondée
- **Canvas** : `#07121F`, **Surface** : `#081623` (`rgba(8, 22, 35, 0.96)` sur le fond illustré), **Surface élevée** : `#0C1C2C`, **Encre** : `#030B17`
- **Filet au repos** : `#7192AB`, **Texte principal** : `#EEFAFF`, **Texte discret** : `#A5BFD4`, **Texte sur accent** : `#07121F`
- **Accent unique** : `#45FAFF` (filet inférieur `3 px`, signature `31°`, deux-points de l'horloge, curseur, bandeau `Vérification PAM`)
- **Avertissement** : `#FFBF65` (badge `VERR. MAJ`, fond `rgba(255, 191, 101, 0.14)`)
- **Erreur** : `#FF887F` (filet + signature, glyphes, bandeau `MOT DE PASSE INCORRECT`, surface sombre teintée `rgba(34, 17, 25, 0.96)`)
- **Succès** : `#73F9BC` (bascule finale `SESSION DÉVERROUILLÉE`, surface sombre teintée `rgba(10, 30, 31, 0.96)`)

### Typographie
- **Horloge (`#clock`)** : `Barlow Condensed` 900 italic, `clamp(120px, 10.6vw, 176px)`, interligne `0.88`, `tabular-nums`, ombre portée `6px 6px 0 #030B17`, deux-points `:` dans la teinte d'état courante (`--tone`).
- **Date (`#date`)** : `Chakra Petch` 700, `20px`, `#E3F6FF`.
- **Identité session (`MONZEY // GARDEVOIR`)** : `Chakra Petch` 700, `14px`, tracking `0.16em`, majuscules, ombre encre renforcée.
- **Champ mot de passe / placeholder** : `Barlow Condensed` 900 italic, `32px`, interligne `1.1`, même langage que `../system-input/input.png` et `../launcher/final.png`.
- **Bandeaux d'état** : titre en `Barlow Condensed` 900 italic `22px` majuscules, détail technique et compteur de tentatives en `IBM Plex Mono` 500 `13px` / `12px` (`tabular-nums`).
- **Pied de page** : `IBM Plex Mono` 500 `13px` / `12px`, sans conteneur global.

### Géométrie & stabilité de mise en page
- **Coins** : strictement droits (`0 px`), zéro halo néon, aucun `backdrop-filter` complexe (portage direct vers Iced/wgpu).
- **Ancrage central absolu** : la dalle `#field` (`width: min(46vw, 720px)`, `background: rgba(8, 22, 35, 0.96)`, padding `18px 28px 20px`, ombre décalée `-5px 5px 0 #030B17`) reste **fixe en plein milieu** sur tous les états.
  - L'horloge + date sont positionnées au-dessus (`bottom: calc(100% + 44px)`).
  - Les bandeaux d'état (`error`, `verifying`, `unlocked`) sont positionnés dessous (`top: calc(100% + 18px)`) : **zéro saut vertical** à l'apparition d'une erreur.
- **Filet inférieur & signature** : `border-bottom: 3px solid var(--tone)` + motif 3 traits obliques à `31°` (`7–11%`, `15–23%`, `27–100%`) posé à droite du filet.
- **Glyphes masqués** : parallélogrammes `11 × 18 px` inclinés à `-7°` (`skewX(-7deg)`), ombre encre `2px 2px 0 #030B17`, remplaçant les puces rondes classiques.
- **Bandeaux d'état** : cartes inclinées à `-7°` (contenu redressé `+7°`), bordure `2 px` + bordure gauche `5 px` + motif 3 traits `31°` en haut à droite + tuile icône `38 × 38 px`.

### Mouvement (`cubic-bezier(.15, .82, .22, 1)`)
- **Frappe** : entrée individuelle de chaque glyphe (`pipSlashIn` / `charSlashIn`, `180 ms`, flash blanc → cyan → clair), reflet rapide sur le filet inférieur (`searchTypeGlint`, `220 ms`), impulsion de l'icône verrou (`160 ms`).
- **Erreur** : secousse horizontale sèche sans rebond sur `#field` (`lockShake`, `260 ms`, `±9px → ±8px → ±5px → 0`), lame diagonale corail (`fieldSlash`, `280 ms`), entrée du bandeau d'erreur (`bannerIn`, `200 ms`).
- **Vérification PAM** : balayage lumineux cyan continu le long du filet inférieur (`verifySweep`, `900 ms`).
- **Déverrouillage** : bascule succès `#73F9BC` + lame diagonale verte + bandeau `SESSION DÉVERROUILLÉE`.
- **`prefers-reduced-motion: reduce`** : désactive toutes les animations/transitions tout en conservant les couleurs d'état, filets et bandeaux.

---

## 3. Comportements & états validés

1. **`idle`** : Horloge `17:43`, date, identité `MONZEY // GARDEVOIR`, champ centré vide avec placeholder `MOT DE PASSE…`, focus prêt à la frappe dès le verrouillage.
2. **`typing`** : Glyphes masqués `-7°`, curseur cyan en fin de saisie, bouton de soumission `→` activé en cyan, bascule `eye`/`eye-off` pour afficher/masquer le mot de passe.
3. **`caps-lock`** : Badge d'avertissement ambre `#FFBF65` (`VERR. MAJ`) dans la ligne d'input, visible uniquement quand Verr. Maj est actif.
4. **`error`** : Passage du filet, de la signature, des glyphes et des deux-points de l'horloge en corail `#FF887F` + bandeau stylisé `MOT DE PASSE INCORRECT` avec détail PAM et compteur de tentatives (`1 / 3`, puis message `Compte temporairement verrouillé · Patientez 30 s` à `3 / 3`). Dès que l'utilisateur retape, l'erreur s'efface proprement.
5. **`verifying`** : Champ désactivé, balayage cyan sur le filet, bandeau `VÉRIFICATION PAM` (`Authentification de monzey en cours…`), statut pied de page `Authentification…`.
6. **`unlocked`** : Icône `lock-keyhole-open`, filet et glyphes en `#73F9BC`, bandeau `SESSION DÉVERROUILLÉE`, statut pied de page `Session déverrouillée`.
7. **Raccourcis clavier** : `Entrée` soumet, `Échap` efface le champ (sans déverrouiller ni fermer la session).

---

## 4. Frontière prototype / prod & points d'ancrage (`greninja`)

Ignorer le mot de passe en dur (`greninja` / `milotic`), les raccourcis de démo `F5`–`F9` et l'heure figée `17:43` ; reprendre la géométrie, les tokens Ondée, l'ancrage centré sans layout shift, les glyphes `-7°` et les 6 états.

Points d'ancrage dans le dépôt :
- `shell/src/tokens.rs`, `shell/src/motif.rs`, `shell/src/motion.rs`, `shell/src/plate.wgsl`, `shell/src/plate_shader.rs` : tokens Ondée, motif 3 traits `31°`, surfaces inclinées `-7°` SDF.
- `shell/src/clock.rs` : formatage de l'heure et de la date locales.
- `shell/src/wayland.rs` & `shell/src/main.rs` : intégration du protocole Wayland `ext-session-lock-v1` (surface plein écran par sortie, saisie clavier exclusive sur le moniteur actif).
- Nouveau module `shell/src/lock.rs` (ou équivalent) : machine à états (`Idle`, `Typing`, `Verifying`, `Error`, `LockedOut`, `Unlocked`), liaison PAM asynchrone (worker dédié sans bloquer le thread UI), détection `CapsLock` et disposition clavier XKB (`FR`, etc.).

---

## 5. Protocole de vérification post-implémentation

1. **Tests automatisés hors écran (`iced_test`)** dans `shell/tests/` (sans fenêtre de bureau, sans toucher au clavier/focus/préférences du poste, moteur/polices/viewport `1920 × 1080` échelle `1` fixés) :
   - Couvrir les 6 états (`idle`, `typing`, `caps-lock`, `error`, `verifying`, `unlocked`), le verrouillage temporaire `3 / 3`, l'effacement sur `Échap`, le basculement afficher/masquer et le mode `prefers-reduced-motion`.
   - Produire les captures candidates sous `target/visual-candidates/`.
2. **Qualité Rust** : `cargo fmt --check`, `cargo clippy`, `cargo test` dans `devenv shell`.
3. **Critique visuelle comparative isolée** : lancer un subagent critique frais comparant `docs/design/lock-screen/sheet.png` + `handoff.md` aux captures `target/visual-candidates/` (JSON strict, corriger tout `blocker`/`major`, max 3 tours).
4. **Recette manuelle séparée (Wayland / Hyprland)** : vérifier `ext-session-lock-v1` sur multi-écrans, authentification PAM réelle, détection matérielle `CapsLock` et disposition XKB.

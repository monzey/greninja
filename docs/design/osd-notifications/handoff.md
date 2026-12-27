# Handoff — Lot 4 `milotic-shell` : OSD & Notifications (« Ligne de nuit »)

## 1. Références visuelles

- **Planche contact (6 états, 1920 × 1080)** : `sheet.png` (`volume-and-stack`, `osd-mute`, `osd-brightness`, `dnd-active`, `action-hover`, `swipe-preview`)
- **Rendu de référence (Volume 64 % + Pile ×3)** : `final.png`
- **Prototype interactif autonome** : `prototype.html` (source lisible sans base64 : `prototype-source.html`, icônes Lucide inlinées)
- **Assets partagés (DA « Ligne de nuit »)** :
  - `../ligne-de-nuit/assets/city.png`
  - Polices locales : `../ligne-de-nuit/fonts/barlowcondensed.ttf`, `../ligne-de-nuit/fonts/chakrapetch.ttf`, `../ligne-de-nuit/fonts/ibmplexmono.ttf`

---

## 2. Tokens, typographie, forme & motion

Strictement alignés sur `tokens/brand.tokens.json` et `.agents/skills/brand-director/references/art-direction.md` :

### Palette Ondée
- **Canvas** : `#07121F`, **Surface** : `#081623` (opacité `0.96` sur fond complexe), **Surface élevée** : `#0C1C2C`, **Encre** : `#030B17`
- **Filet au repos** : `#7192AB` (`2 px`), **Texte principal** : `#EEFAFF`, **Texte discret** : `#A5BFD4`, **Texte sur accent** : `#07121F`
- **Accent unique** : `#45FAFF` (OSD actif, bouton primaire « Ouvrir », barre latérale notif interactive, barre de timeout 2 px)
- **États** : Avertissement `#FFBF65` (mode « Ne pas déranger » actif), Erreur/Critique/Sourdine `#FF887F`

### Géométrie & hiérarchie visuelle
- **Coins** : strictement droits (`0 px`), zéro halo néon.
- **Inclinaison `-7°`** (`skewX(-7deg)`, contenu textuel redressé `+7°`) avec contour d'encre `2 px` + écho décalé à gauche et en bas + ombre diffuse sombre.
- **Motif signature 3 traits à `31°`** : découpé sur fond d'encre `#030B17` au bord supérieur droit de l'OSD actif et de la notification urgente/critique uniquement.
- **Hiérarchie à 3 niveaux des toasts** :
  1. **Normale (passive)** : cadre + barre gauche acier `#7192AB`, icône `#7192AB`, fine barre de timeout `2 px` en `#45FAFF` (en pause au survol).
  2. **Avec actions inline** : barre gauche `#45FAFF`, icône `#45FAFF`, bouton primaire « Ouvrir » `#45FAFF` + bouton secondaire « Ignorer » acier, barre de timeout `2 px`.
  3. **Urgente / critique** : bordure `3 px` + barre gauche `5 px` + motif 3 traits `31°` + badge `URGENT` en `#FF887F`, **aucun timeout automatique** (`expire_timeout = 0`).

### Mouvement (`cubic-bezier(.15, .82, .22, 1)`)
- **OSD** :
  - **Apparition (`osdIn`, `190 ms`)** : glissement vertical `translateY(24px) scaleX(0.95) → translateY(0) scaleX(1)` + opacité, lame diagonale (`osdSlice`, `240 ms`), reflet bord supérieur (`osdGlint`, `280 ms`), snap tuile icône (`160 ms`).
  - **Disparition (`osdOut`, `155 ms`, `cubic-bezier(.4, 0, 1, 1)`)** : retrait vers le bas `translateY(0 → 18px) scaleX(1 → 0.96)` + opacité `0`, interruptible immédiatement si Volume/Luminosité est réactivé pendant la sortie. Mode `Auto-hide` (2,4 s) testable dans le labo.
  - **Changement de valeur / mode** : jauge `140 ms`, reflet bord supérieur `280 ms`, lame diagonale sur bascule Volume / Sourdine / Luminosité.
- **Notifications** :
  - **Entrée (`toastIn`, `200 ms`)** : glissement latéral `translateX(46px → 0)`, lame diagonale (`toastSlice`, `250 ms`), impulsion tuile (`170 ms`) et décalage texte (`25 ms`).
  - **Confirmation d'action primaire** : lame diagonale et bordure succès `#73F9BC` (`150 ms`) avant sortie.
  - **Sortie & FLIP (`165 ms` / `200 ms`)** : glissement vers la droite (`translateX(64px)`) + réorganisation fluide par FLIP (`translateY`) des cartes restantes sans saut.
  - **Swipe-to-dismiss (souris + tactile)** : suivi 1:1 du pointeur vers la droite (résistance douce vers la gauche), badge `Relâcher · Fermer →` dès le seuil (`105 px` ou flick `> 0.55 px/ms`), expulsion continue au relâchement (`155 ms`) ou retour net sans rebond (`180 ms`).
- **`prefers-reduced-motion: reduce`** : coupe toutes les transitions/animations tout en gardant les couleurs d'état, les filets et les badges lisibles.

---

## 3. Comportements & micro-interactions vérifiés

1. **OSD bas-centre (`bottom: 44 px`)** : hors centre d'écran, au-dessus de la zone de bord bas `4 px`. Bascule instantanée Volume normal (`64 %`), Sourdine (`#FF887F`, repère fantôme du niveau mémorisé, label `MUET`), Luminosité (`78 %`).
2. **Pile de notifications haut-droite (`top: 26 px`, `right: 30 px`, largeur `424 px`)** : en-tête compacte avec compteur, bascule **Ne pas déranger** (`DND` ambre `#FFBF65` qui retient les notifs normales et laisse passer les urgentes) et **Tout effacer**.
3. **Actions inline & fermeture** : boutons alignés sur `-7°`, fermeture individuelle `×` avec cible explicite `24×24 px`, pause de la barre de timeout au survol.
4. **Raccourcis clavier du prototype** : `M` (sourdine), `B` (luminosité), `D` (DND) + boutons du Labo Lot 4 en bas à droite.

---

## 4. Frontière prototype / prod & points d'ancrage (`milotic-shell`)

Ignorer le Labo de test `#test-dock`, les textes fictifs de notifications et les valeurs simulées de volume/luminosité ; reprendre la géométrie `-7°` (pipeline SDF propre dans `plate.wgsl`), les tokens Ondée, la hiérarchie des 3 types de toasts, l'OSD bas-centre et les transitions.

Points d'ancrage dans le dépôt :
- `shell/src/tokens.rs`, `shell/src/motif.rs`, `shell/src/motion.rs`, `shell/src/plate.wgsl`, `shell/src/plate_shader.rs` : tokens Ondée, motif 3 traits `31°`, primitives inclinées `-7°` SDF.
- `shell/src/wayland.rs` & `shell/src/main.rs` : surfaces `layer-shell` dédiées (couche `Overlay`, sans prise de focus clavier pour OSD et toasts, ancrage bas-centre pour OSD et haut-droite pour la pile).
- Nouveaux modules : `shell/src/osd.rs` (sources audio PipeWire/wpctl + backlight/brightnessctl) et `shell/src/notifications.rs` (démon D-Bus `org.freedesktop.Notifications`, actions, timeouts, mode DND).

---

## 5. Révision — textes longs, pile pleine hauteur, glissement gauche

Références : `long-text-sheet.png` (pile repliée, une carte étendue, deux cartes étendues avec défilement, glissement gauche), `long-text-final.png`, `long-text-prototype.html` (sans icônes inlinées ; source lisible).

### Textes longs
1. Titre et corps en **pleine largeur** sous l'en-tête (plus de retrait de 44 px sous la tuile).
2. Titre : 21 px, ou 18 px au-delà de 38 caractères ; **2 lignes max** replié.
3. Corps replié : **3 lignes max** avec `…`. Bascule `+ VOIR PLUS` / `− RÉDUIRE` (IBM Plex Mono 10.5, accent, `#FF887F` sur urgente) alignée à droite du pied de carte, sur la rangée des actions s'il y en a.
4. Corps étendu : bloc `#0C1C2C` à 65 %, filet gauche 2 px `#7192AB` à 60 % (erreur sur urgente), texte `#CFE0EE`, sauts de ligne conservés, hauteur max 12 lignes (≈ 236 px) puis défilement interne. Étendre une carte met son timeout en pause.
5. Nom d'app tronqué par `…` pour garder l'heure et `×` visibles.
6. Géométrie −7° : le rectangle droit inscrit dans une carte de hauteur `h` perd `h·tan 7°` de largeur. La boîte d'une carte s'élargit vers la gauche de `h·tan 7°` (bord haut-droit commun à toute la pile) et le contenu reçoit ce retrait à gauche et à droite.
7. La hauteur d'une carte vient du retour à la ligne réel (IBM Plex Mono à chasse fixe), pas d'une estimation par longueur.

### Pile pleine hauteur
- Surface `Anchor::Top | Bottom | Right`, hauteur 0 (étirée), marges 12 px haut et bas ; au-delà de la hauteur de l'écran, la pile défile verticalement sans barre visible, avec la transition de 200 ms du sélecteur d’espaces.

### Glissement gauche
- Résistance douce bornée à −28 px ; réserve gauche dans la surface pour que la carte la plus haute ne soit jamais rognée.

Finitions non traitées : retour visuel pendant la saisie du glissement gauche ; zigzag des bords gauches quand une carte étendue est très haute (conséquence de l'ancrage haut-droit).

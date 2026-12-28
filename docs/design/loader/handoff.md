# Greninja · Chargement All-Out Cutout

[Aperçu](final.png) · [Cycle complet](prototype.html?demo) · [Libellé long](prototype.html?texte=Synchronisation%20des%20paramètres%20du%20bureau%20en%20cours) · [Planche Smeargle](sheet.png) · [Source avec police locale](prototype-source.html)

![Chargement en bas de l’écran](final.png)

Fond transparent. Le cartouche se place en bas, centré horizontalement. Sa marge inférieure de 44 px logiques reprend celle de l’OSD. L’ombre descend de 4 px dans la marge. Le parent définit la zone disponible. Le cartouche reste visible jusqu’au signal de fin de la tâche, sans durée maximale. Capture Chromium 400 × 180 échelle 1.

Chakra Petch 700 18/24 px #EEFAFF. Dégradé 110° #0C1C2C vers #07121F, filet #7192AB 1 px, angles droits −7°, ombre −4/4 #07121F puis 0/10 flou 24 #030B1733. Padding 16/76/16/24, écart 16. Traits 6 × 22 px espacés de 4, −31°, #45FAFF. Découpe 62 px, double encre #030B17 et #0C263B avec éclat #123852. Géométrie exacte dans prototype.html d'après docs/design/all-out-cutout.

## Mouvement

Voir motion-manifest.json et prototype.html. E = cubic-bezier(.15,.82,.22,1).

| Élément | Type | Déclencheur | Propriété | Durée et courbe | Repos → actif | Mouvement réduit |
|---|---|---|---|---|---|---|
| Cartouche | CSS | montage | position, opacité | 280 ms E | 22/−28 → 0/0, 0 → 1 | immédiat |
| Éclats | CSS | +40 ms | X, opacité | 240 ms E | 38 → 0, 0 → 1 | fixes |
| Zigzag | CSS | +55 ms | tracé | 260 ms E | décalage 100 → 0, blanc → cyan | cyan |
| Traits | CSS | attente | hauteur, opacité | 1440 ms ease-in-out phases 0/480/960 | .65/.42 → 1.2/1 → .65/.42 | fixes |
| Reflet | CSS | attente | décalage tiret 20 sur chemin normalisé à 100 | 1440 ms linéaire | 20 → −100 entre 24 et 88 % | masqué |
| Libellé | Web Animations | débordement | translation X | 30 px par seconde linéaire, pause 880 ms | origine → fin → origine | retour à la ligne |
| Bords du texte | Web Animations | défilement | masque alpha | synchronisé au libellé | fondu sur 8 px côté tronqué uniquement | désactivé |
| Texte | CSS | fin | opacité | 120 ms E | 1 → 0 | immédiat |
| Cartouche | CSS | fin | découpe, translation, opacité | 240 ms cubic-bezier(.4,0,1,1) | balayage vers la gauche, −12/+6, 1 → 0 | immédiat |

1. Ouvrir `prototype.html`. Le paramètre `texte` est facultatif. Un texte vide affiche « Chargement ». La fonction `setLabel` actualise le texte.
2. Boucler pendant la tâche. finish() lance la sortie puis masque le composant. Le paramètre demo déclenche la fin après 3,2 s pour la revue.

## Composant Iced

Le module [loader.rs](../../../shell/src/loader.rs) expose `Loader`. Exemple de composition dans [le README du shell](../../../shell/README.md#indicateur-de-chargement). Le parent conserve son contenu et superpose le cartouche sans voile ni capture du pointeur. Il fournit la surface transparente et sa région d’entrée sous Wayland.

- Par défaut, le texte est « Chargement ». Un changement de libellé relance uniquement son défilement. Les trois obliques et le reflet conservent leur phase.
- La largeur du cartouche s’adapte au texte jusqu’à 460 px, en préservant au moins 15 px de chaque côté sur un écran de largeur courante. Sur 400 px, le libellé dispose de 220 px. Le zigzag reste à droite, sans losange. Le reflet parcourt les cinq segments du tracé de haut en bas.
- Le texte long reste sur une ligne et marque une pause à chaque extrémité. En mouvement réduit, le cartouche est statique, le texte peut revenir à la ligne et la sortie est immédiate.
- Le rendu natif utilise les couleurs et la police du thème, les courbes de `shell/src/motion.rs` et les champs de distance signée du loader. La sortie native utilise une découpe rectangulaire vers la gauche. Le prototype incline ce bord. L’ombre portée native se limite au décalage d’encre.

## Pendant une commande

`greninja loading --texte "Génération de la scène" -- curl …` place le cartouche sur
la surface OSD de la sortie active après 200 ms. Les 44 px en bas comprennent les
16 px de marge Wayland. Les tâches terminées pendant le délai restent invisibles.
La fermeture du socket déclenche le repli. La tâche visible la plus récente prend
la priorité, puis son prédécesseur reprend sa place. L’OSD de réglage reste prioritaire.
Le script `greninja-scene` de Bonsly encadre uniquement la requête HTTP à Ollama.
Le sélecteur qui suit garde son propre cycle de vie.

## Contours et mise à l’échelle

Le cartouche, son ombre décalée, le filet, les trois traits, les facettes et le reflet
sont décrits par des distances signées. Les cinq segments du zigzag partagent
le même paramétrage par longueur. Au passage d’un angle, le reflet se déplace
sur la suite du chemin. Le texte utilise un champ dérivé des contours façonnés
par Iced. Le défilement par fractions de pixel échantillonne le champ en continu.
Le libellé et le décor sont composés en alpha prémultiplié sur le GPU.

Vérifier le biseau, les accents et les angles du reflet sur les captures WGPU à
100 %, 125 % et 200 % avec `devenv shell -- cargo test --locked --test loader loader_sdf_wgpu -- --ignored`.
Les captures candidates sont dans `target/visual-candidates/loader/`.

## Comparaison hors écran

Avant le passage en SDF, la revue indépendante du rendu tiny-skia à 400 × 180 donne 9/10. Les écarts mineurs concernent le flou de l’ombre et la pente du bord de sortie. Les captures candidates sont régénérables localement.

## Vérification

Lancer `devenv shell -- cargo test --locked --test loader` pour produire les captures sous `target/visual-candidates/loader/` avec iced_test, tiny-skia, polices locales, 400 × 180 et échelle 1. Comparer `default.png` à `final.png` à 850 ms, puis vérifier le texte long, la sortie et le mouvement réduit. Faire relire les images par un critique indépendant avec score, synthèse et écarts classés par gravité. Corriger les écarts majeurs puis recapturer avant validation.

La recette Wayland sur une surface hôte reste distincte. Vérifier la marge sur chaque sortie, le passage des clics et le maintien du focus sur le contenu.

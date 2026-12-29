# Ligne de nuit • Milotic

Ouvrir Ligne-de-nuit.html dans Chromium avec WebGPU. Les illustrations originales sont embarquées. Les états du bureau, les titres et les indicateurs sont fictifs. Le prototype simule le changement d’espace. Les fenêtres sont des décors. Sur un navigateur sans WebGPU, la navigation et les transitions CSS restent disponibles.

## Accès par les bords

Dans le shell Iced, la languette du haut affiche l’heure locale (`HH:MM`) et celle du bas annonce **FERMER**. Le libellé seul est centré dans un cadre de 200 × 30 px incliné à −7°. Les trois traits à 31° se placent à droite sur le côté intérieur, en bas pour l’ouverture et en haut pour la fermeture. Le filet cyan de 3 px progresse depuis le centre contre le bord de l’écran. À 32 px du bord, la languette glisse et apparaît en 120 ms. Le délai de contact vaut 280 ms par défaut. Voir [le réglage des déclencheurs](../../../shell/README.md#déclencheurs-de-bord-configgreninjaconfigjson).

### Gestes du prototype HTML

1. Sur le bureau, maintenir le pointeur sur les quatre premiers pixels du haut pendant 120 ms pour le système ou les quatre premiers pixels de gauche pour les espaces. Le coin supérieur gauche appartient au haut. Sortir de la zone avant le délai annule l’ouverture. Un clic sur la zone ouvre immédiatement. Chaque panneau conserve la main jusqu’à validation, Retour ou Échap. Les contrôles sont internes au navigateur. Utiliser F11 pour faire coïncider les limites et celles du moniteur.
2. S ouvre le système. Horloge et date locales du navigateur, relevés et historiques fictifs, réseau simulé, volume et sourdine internes à la maquette. La boîte d’arrêt demande une confirmation et ne déclenche aucune commande. Les cartes entrent en 280 ms avec 36 ms de décalage. Le mouvement réduit désactive ces animations.
3. Espace ouvre le sélecteur. Tab et flèches changent la cible, Entrée active. Accès direct par 1, M, 8, 9, A. L’espace dynamique Milotic est simulé. Le focus passe au clic d’une fenêtre à l’autre. Les coins sont entiers. Les contenus restent illustratifs.
4. Captures Chromium WebGPU à 1920 × 1080. Pour le portage Iced, prévoir deux surfaces de bord par sortie, en dehors des zones réservées. Assurer l’exclusion entre les deux panneaux, la restitution du clavier et la confirmation de l’espace par Hyprland. Le prototype ne modifie ni les données ni les préférences du poste.

Palette Ondée.json. Fond #07121f, surface #081623, texte #eefaff, secondaire #a5bfd4, sélection #45faff. Grille 8 px, coins droits, Barlow Condensed 900 italique pour les titres et numéros de carte, Chakra Petch 700 pour les contrôles et IBM Plex Mono 500 pour les données, le terminal et les raccourcis. Courbe cubic-bezier(.15,.82,.22,1). Les portraits ne changent pas la couleur de sélection.

Ligne.wgsl, groupe 0 binding 0, uniforme de 64 octets. Résolution physique vec2f à 0, secondes et impulsion f32 à 8 et 12, base, hot et cool vec4f à 16, 32 et 48. Triangle plein écran avec alpha prémultiplié. Pluie oblique et éclair de transition, impulsion exponentielle exp(-6t). Les personnages sont fixes.

Pour shell/src/bar.rs reprendre les espaces du moniteur et l’horloge réels. Distinguer sélection locale et activation confirmée par shell/src/hyprland.rs. Garder la prise clavier volontaire et la restitution au retrait du panneau. En production, les miniatures demandent une source d’aperçus autorisée. Données de statut et applications illustratives à remplacer. La session Wayland et le rendu natif Iced/wgpu ne sont pas testés ici.

## Icônes et caractères

Les trois familles sont embarquées dans le HTML avec les licences. Pour le shell, charger les mêmes TTF avant mesure dans Iced. À 1 920 px de large, 20 px pour le code, 19 px pour le terminal, 17,5 px pour les fichiers, 19,4 px pour les légendes. Conserver le corps droit des légendes sous les cartes inclinées. Chiffres de la barre en Chakra Petch 700 et horloge en chiffres de largeur stable.

Lucide intégré par Smeargle, grille 24 unités. Symboles des espaces : globe, code-xml, flask-conical, messages-square, square-terminal. Les fenêtres simulées partagent les mêmes compositions que leurs miniatures. Interface testée hors écran uniquement.

## Pluie du dessin

Ligne-de-nuit.html contient le bureau. Pluie.html permet de regarder le même fond sans ses fenêtres. Le dessin original reste fixe. Le shader anime la lumière des traits de pluie existants. Le masque est limité au ciel et à la ville de gauche. Les parties portant le personnage, les cheveux et le katana sont exclues. Une bonne partie de cet effet est donc cachée quand le projet Milotic est ouvert. L’éclair de transition des panneaux est indépendant.

1. Texte et illustrations autonomes, pluie animée avec WebGPU. En mouvement réduit ou sans WebGPU le dessin d’origine reste disponible.
2. Captures bureau, système, espaces, espace Web et trois instants au format 1920 × 1080. Filmstrip séparé sur le fond seul au format source 1672 × 941.
3. Ligne.wgsl conserve le bloc uniforme de 64 octets. Groupe 0, liaison 1, mask.png RGBA8Unorm, teinte du pixel original en RGB et poids du trait dans le canal alpha, sans prémultiplication au chargement. Liaison 2, échantillonneur linéaire clamp-to-edge. Centrer et recadrer le masque comme le fond, avec le même facteur max sur les deux axes. Parcours des reflets vers le bas et la gauche à environ 340 pixels source par seconde sur l’axe vertical. Ce masque est spécifique à cette image. Pour le portage Iced, conserver ces liaisons et brancher le temps réel de rendu. Les actions système restent simulées.

## Trait de vitesse

Toutes les surfaces ont quatre coins intacts. Conserver l’inclinaison des cartes et du panneau système. Dessiner le cadre de la fenêtre derrière le contenu. Ajouter les accents en surimpression et réserver la zone du motif dans la marge du haut. Aucune action sur le motif. Dans Iced, découpler l’ombre opaque de la zone interactive.

- Trait au repos 2 px bleu acier #7192ab sur encre #030b17. Focus 3 px cyan #45faff et écho décalé à gauche et en bas de 0,22 % de la largeur écran. La carte ciblée conserve ses 4 px. Le badge Actif identifie l’espace réel.
- Signature en trois traits obliques à 31 degrés. Groupe de 5,5 % de la largeur écran par 0,64 % sur la fenêtre, plus petit sur les portraits et les composants système. Aucun ajout sur les fenêtres réduites des aperçus.
- Reflet du bord supérieur au changement de focus pendant 340 ms, courbe cubic-bezier(.15,.82,.22,1). Les cartes glissent sans masque de découpe. En mouvement réduit, le signal fixe reste visible.
- Smeargle à 1 920 × 1 080 : bureau, clic nnn, panneau système, espaces, survol de la carte 09, activation Web. Observations hors écran.

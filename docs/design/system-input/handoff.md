# Greninja — Panneaux Système et saisie

Maquette candidate pour une future implémentation Iced. Le prototype simule le lecteur, les métriques, le réseau, le volume et les actions de session. Seules l’heure et la date suivent l’horloge locale. Les boutons de session ne lancent aucune commande.

## Essayer la maquette

Ouvrir [prototype.html](prototype.html) dans Chromium depuis le dépôt. Le [source HTML, CSS et JavaScript](prototype-source.html) utilise les mêmes chemins relatifs vers les [images](../ligne-de-nuit/assets/) et [polices et licences](../ligne-de-nuit/fonts/). Garder ces dossiers ensemble pour une consultation hors ligne.

- [Vue Système](final.png) et [vue Saisie](input.png) à 1920 × 1080, échelle 1.
- [Planche des huit états](sheet.png). De gauche à droite et de haut en bas, système, survol de Redémarrer, pause, confirmation d’extinction, sourdine, piste suivante, champ vide et champ rempli. Pour les captures, l’heure est fixée à 08:38 et la progression automatique est suspendue.
- [Saisie directe](prototype.html#input). Depuis Système, appuyer sur **I** ou utiliser le bouton de retour pour passer à la saisie. Dans la démo, fermer la saisie ramène au système.

La composition reprend le [système d’origine](../ligne-de-nuit/sheet.png), la [recherche du lanceur](../launcher/handoff.md) et les [notifications et indicateurs de volume](../osd-notifications/handoff.md). Utiliser les [tokens de marque](../../../tokens/brand.tokens.json) pour le portage.

## Système

À 1920 × 1080, centrer la composition sur 84 % de la largeur. L’horloge et la date occupent la partie gauche, le lecteur la droite. Aligner sous cette rangée les trois historiques CPU, RAM et GPU de même largeur, puis les six cartes de contrôle. Laisser le fond illustré visible dans les intervalles. Conserver les portes d’entrée du shell, bord haut et `greninja system`.

### Lecteur

Afficher la pochette, l’état de lecture, le titre, l’artiste, la position et la durée. Tronquer les titres longs avec une ellipse. Le rail compte 40 segments obliques. Distinguer le temps écoulé en cyan, la durée totale en acier et le curseur en blanc. Le déplacement dans le morceau passe par le curseur ou les touches du contrôle.

Reprendre les tracés SVG intégrés à `.controls .transport` dans le prototype, dans un repère de 32 × 32. Chaque double flèche se termine par une butée. Le bouton central cyan est plus large. Il affiche deux lames pendant la lecture et un triangle en pause. Son nom accessible décrit l’action disponible.

Pour les données réelles, prévoir une source de lecture indépendante du volume système. MPRIS est une piste d’intégration. Afficher les capacités du lecteur actif, désactiver les actions indisponibles et masquer la durée inconnue. Prévoir les cas sans lecteur, sans pochette et sans position disponible. Les trois titres et l’illustration de la démo servent de jeux de données.

### Cartes et signature

Reprendre les angles droits et l’inclinaison de −7° avec contenu redressé à +7°. Fond #081623 à 96 %, cadre acier #7192ab de 2 px et ombre encre #030b17 décalée de −4/+4 px. Utiliser Barlow Condensed 900 italique pour les valeurs et titres, Chakra Petch 700 pour les libellés et IBM Plex Mono 500 pour les détails techniques.

Les dix cartes portent trois traits sur le bord supérieur droit. Réutiliser [BANDS](../../../shell/src/motif.rs) et `sd_speed_marks` dans [plate.wgsl](../../../shell/src/plate.wgsl). À l’échelle de référence, le motif du volume mesure 66 × 8 px et son inclinaison totale est de 31°. Les traits occupent 7–11 %, 15–23 % et 27–100 % de sa largeur. Les deux intervalles de 4 % laissent voir le filet et le décor. Garder le fond transparent et laisser passer les clics. Sur les trois boutons de session, limiter la largeur à 48 % du bouton.

| Carte | Présentation et interaction |
| --- | --- |
| CPU, RAM, GPU | Conserver les historiques et détails matériels. Reprendre le cyan #45faff, le lilas #cdabff et le vert #73f9bc de chaque série pour les traits. |
| Ethernet et Wi-Fi | Une carte par interface. Icône encadrée, titre et état écrit. Liseré gauche de 4 px cyan si connecté, acier sinon. Afficher le débit ou le détail disponible. |
| Volume | Cadre de 3 px, écho décalé, icône encadrée de 48 px, curseur et pourcentage. En sourdine, afficher **MUET** en corail #ff887f et vider le rail en masquant le curseur. Restaurer le niveau mémorisé à la réactivation. |
| Verrouiller, redémarrer, éteindre | Icônes seules au repos. Afficher le nom au survol et au focus clavier. Réserver le corail à l’extinction et aux états d’alerte. |

### Confirmation dans le bouton

1. Une première activation remplace l’icône par le nom de l’action et **Confirmer**, dans les mêmes limites. Un filet indique les quatre secondes restantes. Annoncer l’état au lecteur d’écran.
2. Une seconde activation du même bouton avant expiration valide une seule fois. Ignorer la répétition automatique d’Entrée. Le prototype affiche « Simulé » pendant 1,1 s. En production, utiliser le résultat réel et signaler les erreurs.
3. Échap, clic extérieur, perte du focus du bouton, fermeture du panneau ou expiration annulent la demande. Changer d’action invalide la précédente. Échap annule d’abord la confirmation en cours.

Le [contrat actuel de session](../../../shell/src/system.rs) confirme uniquement le redémarrage et l’extinction. La maquette étend la confirmation au verrouillage. Traiter explicitement cet écart lors du raccordement à [main.rs](../../../shell/src/main.rs) pour éviter une double confirmation ou un déclenchement au premier clic.

## Saisie générique

Le champ seul est centré dans la fenêtre. Le titre facultatif se place au-dessus, aligné à gauche. Le panneau se limite à ces deux éléments. Le champ reçoit le focus dès l’ouverture. Exemples pour une ouverture locale depuis le dossier de la maquette :

- `prototype.html?titre=Nom%20du%20projet&exemple=Mon%20projet#input` personnalise le titre et le texte indicatif.
- `prototype.html?titre=&exemple=#input` ouvre la saisie seule, sans titre ni indication.

Le titre reprend le lanceur en Barlow Condensed 900 italique, 56 px, interligne 0,92 et approche −0,025 em. Largeur du bloc de 54 % du viewport plafonnée à 960 px. Le champ de 58 px reprend le texte de recherche à 34 px, le filet cyan de 3 px et sa signature à droite, sans loupe. Préserver la sélection, le défilement horizontal et le curseur natif.

**Entrée** valide la chaîne originale avec sa casse et ses accents. Le prototype émet l’événement `validate` sur `#entry`, avec la valeur dans `detail`. **Échap** annule. Attendre la fin de composition du clavier avant de valider. Dans le shell, restituer le focus à l’appelant et lui transmettre uniquement la valeur validée. La touche I sert à naviguer dans la maquette.

## Animations

La courbe du prototype est `cubic-bezier(.15,.82,.22,1)`. En mouvement réduit, appliquer directement les états finaux et conserver le délai de confirmation.

| Interaction | Mouvement |
| --- | --- |
| Ouverture | Fondu de 245 ms. Les éléments entrent depuis +2 vw et −5 vh en 280 ms, avec un décalage de 36 ms. |
| Commandes de lecture | Remplissage directionnel de 180 ms au survol ou au focus. Décalage des flèches vers leur destination. Changement de piste avec glissement de la pochette, du titre et de l’artiste sur 240 ms. |
| Session | Le verrou se ferme en 280 ms, la flèche tourne et le bouton d’extinction pulse en 340 ms. La confirmation apparaît en 180 ms. |
| Frappe | Chaque graphème ajouté part de +8/−7 px à 122 % et se place en 180 ms. Blanc au départ, cyan à 45 %, puis texte clair. Reflet de 220 ms sur le filet. Éviter de rejouer les lettres déjà présentes lors d’une insertion ou d’un collage. |

## Portage et vérification

- Composer le panneau dans [panel.rs](../../../shell/src/panel.rs) en partant de `animated_system`. Conserver les données de [system.rs](../../../shell/src/system.rs) et les commandes audio existantes. Reprendre les surfaces de [notifications.rs](../../../shell/src/notifications.rs) et [osd.rs](../../../shell/src/osd.rs).
- Réutiliser la recherche et les animations de [card_panel.rs](../../../shell/src/card_panel.rs) pour la saisie. Raccorder le cycle de vie et le focus dans [main.rs](../../../shell/src/main.rs) et [focus.rs](../../../shell/src/focus.rs).
- Tester les compositions hors écran avec `iced_test` dans [shell/tests](../../../shell/tests/), avec données simulées, polices locales, moteur fixé, 1920 × 1080 et échelle 1. Couvrir les huit états de la planche, le changement de piste, la restauration du volume, l’expiration, le changement de bouton, la saisie accentuée, le titre vide et le mouvement réduit.
- Produire les captures sous `target/visual-candidates/` et comparer les écarts avec une revue indépendante. Vérifier séparément sur Wayland le focus, le lecteur réel et l’audio. Isoler les commandes de session dans les tests pour éviter tout effet sur le poste.

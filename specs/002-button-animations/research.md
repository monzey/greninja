# Recherche — Button R2

Recherche fondée sur les sources locales et verrouillées, pas sur une nouvelle exécution des tests. Les constats R1 sont distincts des choix R2. Voir [archive](history/r1-design.md).

## Origine de l’activation

**Decision** : fournir explicitement une position normalisée à l’activation privée ; position du relâchement souris valide, centre pour clavier, opération accessible et replay.

**Rationale** : dans `components/mod.rs`, la position de survol est mise à jour après les branches d’activation. Sa valeur mémorisée peut donc être périmée. La publication actuelle au relâchement reste immédiate. Le pont accessible existant transmet une action sans coordonnées.

**Alternatives considered** : utiliser la position du press modifierait la demande ; utiliser le pointeur mémorisé introduirait un décalage ; centrer tous les modes reproduirait R1.

## Continuité spatiale bornée

**Decision** : remplacer le Pulse scalaire de `components/button_effects.rs` par une diffusion à origine figée et rayon croissant. À l’interruption, photographier le champ de diffusion courant sur une grille fixe, puis le raccorder continûment au nouveau champ.

**Rationale** : conserver seulement une amplitude ne garantit pas la continuité lorsque le foyer change. Une photographie unique borne l’état indépendamment du nombre de clics. Photographie et rendu doivent utiliser les mêmes nœuds et le même temps. Le rayon utilise les distances locales, avec portée jusqu’au coin le plus éloigné ; les coordonnées normalisées conservent l’origine au resize.

**Alternatives considered** : conserver toutes les diffusions ferait croître coût et mémoire ; déplacer instantanément une seule origine créerait un saut ; capturer aussi le survol figerait une lumière qui doit continuer à suivre le pointeur.

## Rendu commun et échantillonnage

**Decision** : conserver gradients linéaires sur quads arrondis complets découpés en portions ; candidat de 57 nœuds horizontaux et au plus 48 bandes, huit portions par bande, donc au plus 384 quads lumineux.

**Rationale** : les primitives core verrouillées proposent les gradients linéaires ; le chemin tiny-skia ne rend pas les meshes bas niveau. Les huit échantillons horizontaux R1 risquent de manquer un foyer étroit sur un bouton large. Conserver les bornes arrondies complètes évite les coutures observées avec des quads minces indépendants. 2 736 valeurs f32 occupent 10 944 octets, hors métadonnées et tampon temporaire borné.

**Alternatives considered** : shader wgpu seul exclurait tiny-skia ; mesh imposerait un chemin non commun ; conserver huit stops sur toute la largeur manquerait de précision. La grille candidate devra être ajustée si les preuves montrent un foyer perdu ou un coût excessif, sans dégrader silencieusement un backend.

## Profils, accessibilité et preuve

**Decision** : réutiliser Design, Transition de survol et le plafond d’opacité/contraste existant ; conserver le pont AccessKit/AT-SPI et son transport de test isolé. Défaut candidat feedback/standard ; autres profils effectifs en galerie.

**Rationale** : aucun nouveau rôle de token n’est nécessaire pour planifier. La réduction doit supprimer immédiatement les champs temporels. Les réussites et candidats R1 ne démontrent ni la propagation ni les nouvelles origines.

**Alternatives considered** : créer un token ou une dépendance par effet serait inutile ; réutiliser les captures R1 ferait disparaître la distinction entre comportement passé et comportement demandé. L’apparence reste à approuver après comparaison des nouveaux candidats.

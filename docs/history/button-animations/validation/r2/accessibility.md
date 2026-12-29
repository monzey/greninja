# Accessibilité R2

La signature Button et le pont existant sont conservés. Le test d’intégration applique `accessibility::request(..., Activate)` puis vérifie une action et un rendu identique au centre clavier, indépendamment d’un ancien pointeur ; replay centré sans action. Les tests sémantiques existants conservent noms/rôles/états, focus, désactivation et consommation unique des demandes.

Le test natif AccessKit/AT-SPI du workspace utilise le worker et le bus privés existants, sans bus personnel ni écran. Son résultat de passe finale figure dans [checks.md](checks.md). Ce test de transport n’est pas une recette avec lecteur d’écran réel.

Le plafond d’opacité existant est conservé : contraste texte/surface éclairée au moins 4,5:1 en composition sRGB et linéaire sur les deux surfaces existantes. La somme survol/diffusion/pressed est bornée à un avant ce plafond ; texte et focus sont dessinés après les effets. Le test de contraste reste actif.

Limite : confort natif, portail et lecteur d’écran réel non validés ; aucune conformité intégrale déclarée.

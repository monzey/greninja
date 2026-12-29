# Observations historiques

## Adaptations vérifiées pendant l’implémentation

- Les sorties sont observées avec wayland-client sur la même connexion que le backend ; les surfaces ciblent un objet wl_output, pour éviter un repli sur un autre écran si le nom disparaît. Une vérification préalable des protocoles produit un diagnostic avant le backend.
- L’identité d’espace est `WorkspaceId::Number` ou `WorkspaceId::Named` : aucun entier synthétique pour les adresses nommées. Le protocole JSON à adresses détermine l’encodage Lua `hl.dsp.focus`, le schéma historique conserve son dispatch classique. Voir les sources et fixtures dans validation/environment.md.
- Le pont AT-SPI partagé expose des textes nommés, états sélectionnés et actions Focus/Click par surface. Son test privé couvre deux racines et le retrait d’une racine ; cela ne prouve pas le lecteur d’écran réel.
- Le banc visuel utilise le rendu hors écran explicitement aux échelles 1/2 : Simulator::snapshot fixe lui-même 2, donc n’est pas utilisé pour prétendre mesurer l’échelle 1. Chargement unique des polices avant le renderer ; candidats uniquement sous target/.
- Les noms longs ont une infobulle au survol et sont développés au focus clavier, avec défilement horizontal vers le contrôle ciblé. La région d’horloge est protégée des couches de défilement. Aucun token ajouté.


## Environnement VM dédié — 2026-11-11

Le pilote `shell/tests/vm/default.nix` décrit une VM NixOS jetable, Nixpkgs fixé
par devenv.lock, Hyprland et GPU virtio. Voir `shell/tests/vm/README.md`. Aucun
profil Bonsly importé ; contrôle uniquement des périphériques virtuels invités.
Le partage de target est en lecture seule. KVM absent ici : le mode TCG ne
fournit pas une mesure représentative des seuils de performance natifs. Le
test de démarrage de cette VM reste distinct de la recette complète et ne
suffit pas à cocher T018/T030/T039. Les résultats réellement obtenus sont
consignés dans validation/manual-wayland.md.

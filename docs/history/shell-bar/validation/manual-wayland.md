# Recette Wayland / Hyprland

Les recettes T018, T030 et T039 restent non exécutées et non cochées. Les tests hors écran et AT-SPI privé ne les remplacent pas.

## Tentative d’environnement dédié — 2026-11-11

À la demande de l’utilisateur, tentative de lancement isolé, sans connexion aux sockets du bureau personnel. HOME, XDG_CONFIG_HOME, XDG_CACHE_HOME, XDG_DATA_HOME et XDG_RUNTIME_DIR privés sous /tmp ; configuration Hyprland minimale explicite, variables de session personnelles non héritées.

- Hyprland installé : 0.55.2, commit 39d7e209c79d451efab1b21151d5938289da838d.
- Weston 16.0.0 récupéré via Nixpkgs 1d060086d60cb76a40cf37109f979d88a5bd6396, révision du devenv.lock, sans modifier le devenv ou la configuration du système.
- Weston headless avec pixman puis OpenGL logiciel : démarrage réussi hors sandbox (la sandbox interdit bind sur les sockets Wayland).
- Hyprland lancé seul puis imbriqué sur le socket Weston privé : échec `CBackend::create() failed!`, sortie SIGABRT. Aucun périphérique /dev/dri exposé dans l’environnement. Les traces libseat signalent aussi l’indisponibilité du seat/TTY ; ces faits ne suffisent pas à isoler une cause unique de l’échec du backend imbriqué.
- Processus de recette arrêtés ; aucun shell Milotic graphique lancé. Aucun test de focus, de réservation ou de hotplug réel attesté par cette tentative. Aucun réglage du bureau personnel modifié.

Scripts et journaux de diagnostic locaux : `target/isolated-wayland/` (hors versionnement). Une VM disposant d’un GPU virtuel compatible ou une autre session graphique dédiée reste nécessaire pour poursuivre la recette native avec ce backend.

## VM dédiée opérationnelle — 2026-11-11

La limitation du lancement imbriqué a été contournée par une vraie VM NixOS,
définie dans `shell/tests/vm/default.nix`, avec GPU virtio et rendu logiciel.
Nixpkgs provient du devenv.lock existant (révision
1d060086d60cb76a40cf37109f979d88a5bd6396), Hyprland 0.57.1. Aucun KVM
accessible : QEMU utilise TCG. Aucun profil Bonsly importé, aucun accès au serveur
Wayland du bureau. Seul target est partagé explicitement en lecture seule ; le
store Nix de l’hôte est aussi fourni par le pilote en lecture seule.

Contrôles exécutés :

- Construction du pilote et contrôles Python type/lint : PASS.
- Démarrage NixOS, GPU /dev/dri/card0, processus Hyprland utilisateur et socket
  Wayland invité : PASS.
- `milotic-shell-test --help`, lancement du vrai binaire compilé, présence du
  processus et socket de contrôle : PASS.
- Capture de la barre sous Hyprland inspectée : espace « 1 · actif », heure et
  barre supérieure visibles, sans fenêtre sur le bureau personnel.
- `milotic-shell-test quit` et suppression du socket : PASS.
- Arrêt de la VM et des daemons de partage par le pilote : PASS.

Commande : `target/shell-vm-driver/bin/nixos-test-driver -o target/shell-vm-smoke`
avec DISPLAY/WAYLAND_DISPLAY/HYPRLAND_INSTANCE_SIGNATURE/DBUS_SESSION_BUS_ADDRESS
retirées de l’environnement hôte. Résultat : code 0, scénario complet 23,38 s.
Journaux : target/shell-vm-smoke.log et target/shell-vm-smoke/milotic-shell.log
(vide, aucune erreur émise). Capture :
target/shell-vm-smoke/milotic-shell-running.png. Ces fichiers sont des preuves
locales candidates, pas des références visuelles approuvées.

Ce contrôle de démarrage ne vérifie pas encore réservation/libération avec
fenêtre maximisée, focus, 20 changements d’espaces, lecteur d’écran, hotplug ou
panne IPC de 30 s. Les seuils natifs ne sont pas attestés par le mode TCG.
T018/T030/T039 restent donc non cochées. L’environnement est désormais disponible
pour poursuivre leurs scénarios isolés. Voir shell/tests/vm/README.md.

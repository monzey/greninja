# VM Wayland isolée

VM NixOS dédiée, Nixpkgs fixé par `devenv.lock`, Hyprland, GPU virtio et rendu
logiciel. Aucun profil Bonsly ni configuration du bureau personnel importé.
Le pilote NixOS utilise un affichage virtuel et ses propres sockets de contrôle.
Il ne faut pas le connecter au serveur Wayland personnel.

Depuis la racine du dépôt :

```sh
devenv shell -- cargo build -p milotic-shell --locked
nix-build shell/tests/vm/default.nix -A driver --out-link target/shell-vm-driver
mkdir -p target/shell-vm-results
env -u DISPLAY -u WAYLAND_DISPLAY -u HYPRLAND_INSTANCE_SIGNATURE -u DBUS_SESSION_BUS_ADDRESS \
  target/shell-vm-driver/bin/nixos-test-driver -o target/shell-vm-results
```

Le test vérifie le démarrage de Hyprland et le GPU invité, puis lance Milotic,
contrôle sa présence et son socket, prend une capture `milotic-shell-running`,
ouvre le sélecteur par `focus` et prend `milotic-spaces`, exécute `quit` et
vérifie le nettoyage du socket. Le journal invité est exporté.
Il arrête la VM à la fin. Il ne clôt pas les recettes complètes T018/T030/T039.

Exécuté le 2026-11-11 : construction et test PASS (23,38 s pour le scénario complet,
ce temps ne mesure pas la latence de lancement de la barre). Capture réelle du
shell inspectée : espace « 1 · actif » et horloge visibles. Hyprland 0.57.1,
QEMU avec TCG, GPU virtio, rendu logiciel, viewport 1280 × 720.

Pour voir la VM en direct, lancer le pilote depuis un terminal de la session
graphique, sans retirer `WAYLAND_DISPLAY`. Le pilote utilise le QEMU complet :
il ouvre une fenêtre GTK. Le QEMU des tests automatiques (`qemu_test`) ne sait
pas ouvrir de fenêtre. L’invité ne se branche pas sur le bureau. `--interactive` ouvre un REPL Python (ptpython) :
un collage de plusieurs lignes n’y est pas exécuté. Utiliser plutôt :

```sh
mkdir -p target/shell-vm-live
target/shell-vm-driver/bin/nixos-test-driver \
  --test-script shell/tests/vm/watch.py \
  -o target/shell-vm-live
```

La fenêtre reste ouverte et Milotic tourne. Ctrl-C dans ce terminal arrête la VM.
Les identifiants `tester` / `test-only` sont réservés à cette VM jetable.

Sans `/dev/kvm`, QEMU utilise TCG : les mesures de performance ne sont pas
représentatives d’une session native. Les disques et preuves restent sous target.

Dans le REPL du pilote, après démarrage du compositeur :

```python
machine.succeed("su - tester -c 'milotic-shell-test --help'")
```

Le lanceur `milotic-shell-test` trouve exclusivement les sockets de l’invité et
configure les polices et bibliothèques du rendu. `target/` est monté en lecture
seule sous `/mnt/milotic` ; aucun répertoire personnel de l’hôte n’est partagé.

Référence : [pilote de tests NixOS](https://nixos.org/manual/nixos/unstable/#sec-nixos-tests).

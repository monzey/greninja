# Nixpkgs is pinned to devenv.lock; no host configuration is imported.
let
  lock = (builtins.fromJSON (builtins.readFile ../../../devenv.lock)).nodes.nixpkgs.locked;
  source = builtins.fetchTree {
    type = "github";
    inherit (lock) owner repo rev narHash;
  };
  pkgs = import source { system = "x86_64-linux"; };
in
pkgs.testers.runNixOSTest {
  name = "milotic-shell-wayland";
  # qemu_test n’a pas de fenêtre (seulement none et dbus). Le QEMU complet ouvre GTK
  # quand WAYLAND_DISPLAY est présent ; sans affichage le pilote passe -nographic.
  qemu.package = pkgs.qemu;
  nodes.machine = { pkgs, lib, ... }: let
    fonts = pkgs.google-fonts.override { fonts = [ "Instrument Sans" "IBM Plex Mono" "Barlow Condensed" "Chakra Petch" ]; };
    shell = pkgs.writeShellScriptBin "milotic-shell-test" ''
      export XDG_RUNTIME_DIR=/run/user/1000
      export WAYLAND_DISPLAY=$(basename "$(find "$XDG_RUNTIME_DIR" -maxdepth 1 -type s -name 'wayland-*' | head -n1)")
      export HYPRLAND_INSTANCE_SIGNATURE=$(basename "$(find "$XDG_RUNTIME_DIR/hypr" -mindepth 1 -maxdepth 1 -type d | head -n1)")
      export DBUS_SESSION_BUS_ADDRESS=unix:path=$XDG_RUNTIME_DIR/bus
      export LD_LIBRARY_PATH=${lib.makeLibraryPath [ pkgs.wayland pkgs.libxkbcommon pkgs.vulkan-loader ]}
      export MILOTIC_SANS_DIR=${fonts}/share/fonts
      export ICED_BACKEND=tiny-skia
      exec /mnt/milotic/debug/milotic-shell "$@"
    '';
    monitors = pkgs.writeShellScriptBin "milotic-monitors" ''
      export XDG_RUNTIME_DIR=/run/user/1000
      export HYPRLAND_INSTANCE_SIGNATURE=$(basename "$(find "$XDG_RUNTIME_DIR/hypr" -mindepth 1 -maxdepth 1 -type d | head -n1)")
      exec hyprctl monitors -j
    '';
  in {
    services.getty.autologinUser = "tester";
    users.users.tester = {
      isNormalUser = true;
      uid = 1000;
      extraGroups = [ "video" "render" ];
      initialPassword = "test-only";
    };
    programs.hyprland.enable = true;
    hardware.graphics.enable = true;
    services.dbus.enable = true;
    environment.systemPackages = with pkgs; [ wayland-utils mesa-demos foot python3 shell monitors ];
    fonts.packages = [ (pkgs.google-fonts.override { fonts = [ "Instrument Sans" "IBM Plex Mono" "Barlow Condensed" "Chakra Petch" ]; }) ];
    environment.etc."milotic-hyprland.lua".text = ''
      hl.monitor({ output = "", mode = "1280x720@60", position = "auto", scale = 1 })
      hl.config({
        debug = { disable_logs = false },
        misc = { disable_hyprland_logo = true },
        animations = { enabled = false },
      })
    '';
    programs.bash.loginShellInit = ''
      if [ "$(tty)" = /dev/tty1 ]; then
        export LIBGL_ALWAYS_SOFTWARE=1
        export HYPRLAND_NO_SD_NOTIFY=1
        exec dbus-run-session Hyprland --config /etc/milotic-hyprland.lua > /tmp/hyprland.log 2>&1
      fi
    '';
    virtualisation.sharedDirectories.milotic = {
      source = "${toString ../../../.}/target";
      target = "/mnt/milotic";
      writable = false;
    };
    virtualisation.memorySize = 4096;
    virtualisation.cores = 2;
    virtualisation.qemu.options = [ "-vga none -device virtio-gpu-pci" ];
    system.stateVersion = "26.05";
  };
  testScript = ''
    from datetime import timedelta
    start_all()
    machine.wait_for_unit("multi-user.target")
    machine.wait_until_succeeds("test -e /run/user/1000/wayland-1 || test -e /run/user/1000/wayland-0", timeout=300)
    machine.succeed("test -e /dev/dri/card0")
    machine.succeed("pgrep -u tester Hyprland")
    machine.screenshot("hyprland-ready")
    machine.succeed("su - tester -c 'milotic-shell-test --help'")
    machine.succeed("su - tester -c 'milotic-shell-test > /tmp/milotic-shell.log 2>&1 &'")
    try:
        machine.wait_until_succeeds("test -S /run/user/1000/milotic-shell/control.sock", timeout=30)
        machine.sleep(5)
        machine.succeed("pgrep -u tester -f /mnt/milotic/debug/milotic-shell")
        machine.screenshot("milotic-shell-running")
        import json
        name = json.loads(machine.succeed("su - tester -c milotic-monitors"))[0]["name"]
        print("OUTPUT", name)
        machine.execute(f"su - tester -c 'milotic-shell-test focus --output {name} > /tmp/focus.out 2>&1 &'")
        machine.sleep(timedelta(milliseconds=400))
        machine.screenshot("milotic-spaces")
        machine.sleep(2)
        print("FOCUS", machine.succeed("cat /tmp/focus.out || true"))
        machine.succeed("su - tester -c 'milotic-shell-test quit'")
        machine.wait_until_succeeds("test ! -e /run/user/1000/milotic-shell/control.sock", timeout=10)
    finally:
        print(machine.execute("cat /tmp/milotic-shell.log"))
        machine.copy_from_machine("/tmp/milotic-shell.log")
  '';
}

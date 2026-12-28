{ pkgs, lib, ... }:
let
  fonts = pkgs.google-fonts.override {
    fonts = [ "Instrument Sans" "IBM Plex Mono" "Barlow Condensed" "Chakra Petch" ];
  };
in
{
  languages.rust = {
    enable = true;
    channel = "nixpkgs";
    components = [ "rustc" "cargo" "clippy" "rustfmt" ];
  };
  packages = with pkgs; [ dbus at-spi2-core pkg-config foot wayland libglvnd libxkbcommon vulkan-loader fontconfig fonts ];
  env.GRENINJA_DBUS_CONFIG = "${pkgs.dbus}/share/dbus-1/session.conf";
  env.GRENINJA_ATSPI_DIR = "${pkgs.at-spi2-core}";
  env.LD_LIBRARY_PATH = lib.makeLibraryPath (with pkgs; [ wayland libglvnd libxkbcommon vulkan-loader ]);
  env.GRENINJA_SANS_DIR = "${fonts}/share/fonts";
  env.GRENINJA_MONO_DIR = "${fonts}/share/fonts";
}

{ pkgs, lib, ... }:
{
  languages.rust = {
    enable = true;
    channel = "nixpkgs";
    components = [ "rustc" "cargo" "clippy" "rustfmt" ];
  };
  packages = with pkgs; [ dbus at-spi2-core pkg-config wayland libxkbcommon vulkan-loader fontconfig (google-fonts.override { fonts = [ "Instrument Sans" "IBM Plex Mono" ]; }) ];
  env.MILOTIC_DBUS_CONFIG = "${pkgs.dbus}/share/dbus-1/session.conf";
  env.MILOTIC_ATSPI_DIR = "${pkgs.at-spi2-core}";
  env.LD_LIBRARY_PATH = lib.makeLibraryPath (with pkgs; [ wayland libxkbcommon vulkan-loader ]);
  env.MILOTIC_SANS_DIR = "${pkgs.google-fonts.override { fonts = [ "Instrument Sans" "IBM Plex Mono" ]; }}/share/fonts";
  env.MILOTIC_MONO_DIR = "${pkgs.google-fonts.override { fonts = [ "Instrument Sans" "IBM Plex Mono" ]; }}/share/fonts";
}

{
  description = "Greninja — Shell Wayland / Hyprland natif en Rust (Iced + wgpu) avec direction artistique Ligne de nuit";

  inputs.nixpkgs.url = "github:NixOS/nixpkgs/nixpkgs-unstable";

  outputs =
    { self, nixpkgs }:
    let
      systems = [ "x86_64-linux" ];
      forAllSystems = nixpkgs.lib.genAttrs systems;
    in
    {
      packages = forAllSystems (
        system:
        let
          pkgs = nixpkgs.legacyPackages.${system};
          lib = pkgs.lib;
          fonts = pkgs.google-fonts.override {
            fonts = [
              "Instrument Sans"
              "IBM Plex Mono"
              "Barlow Condensed"
              "Chakra Petch"
            ];
          };
          runtimeLibs = with pkgs; [
            wayland
            libxkbcommon
            vulkan-loader
            fontconfig
          ];
        in
        {
          default = pkgs.rustPlatform.buildRustPackage {
            pname = "greninja";
            version = "0.1.0";
            src = ./.;

            cargoLock.lockFile = ./Cargo.lock;
            cargoBuildFlags = [
              "-p"
              "greninja"
            ];
            # Les tests d'intégration hors écran utilisent dbus/AT-SPI dans devenv shell.
            doCheck = false;

            nativeBuildInputs = with pkgs; [
              pkg-config
              makeWrapper
            ];

            buildInputs = runtimeLibs;

            postInstall = ''
              wrapProgram $out/bin/greninja \
                --set-default GRENINJA_SANS_DIR "${fonts}/share/fonts" \
                --set-default GRENINJA_MONO_DIR "${fonts}/share/fonts" \
                --prefix LD_LIBRARY_PATH : "${lib.makeLibraryPath runtimeLibs}"
            '';

            meta = with lib; {
              description = "Shell Wayland / Hyprland natif en Rust (Iced + wgpu)";
              license = licenses.mit;
              platforms = platforms.linux;
              mainProgram = "greninja";
            };
          };
        }
      );

      devShells = forAllSystems (
        system:
        let
          pkgs = nixpkgs.legacyPackages.${system};
          lib = pkgs.lib;
          fonts = pkgs.google-fonts.override {
            fonts = [
              "Instrument Sans"
              "IBM Plex Mono"
              "Barlow Condensed"
              "Chakra Petch"
            ];
          };
          runtimeLibs = with pkgs; [
            wayland
            libglvnd
            libxkbcommon
            vulkan-loader
          ];
        in
        {
          default = pkgs.mkShell {
            packages = with pkgs; [
              rustc
              cargo
              clippy
              rustfmt
              foot
              pkg-config
              dbus
              at-spi2-core
              fontconfig
              fonts
            ] ++ runtimeLibs;

            GRENINJA_DBUS_CONFIG = "${pkgs.dbus}/share/dbus-1/session.conf";
            GRENINJA_ATSPI_DIR = "${pkgs.at-spi2-core}";
            GRENINJA_SANS_DIR = "${fonts}/share/fonts";
            GRENINJA_MONO_DIR = "${fonts}/share/fonts";
            LD_LIBRARY_PATH = lib.makeLibraryPath runtimeLibs;
          };
        }
      );

      homeModules.default =
        { pkgs, ... }:
        {
          home.packages = [ self.packages.${pkgs.stdenv.hostPlatform.system}.default ];
        };
    };
}

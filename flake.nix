{
  description = "dcat terminal document viewer";

  inputs.nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";

  outputs = { self, nixpkgs }:
    let
      systems = [ "x86_64-linux" "aarch64-linux" "aarch64-darwin" ];
      forAllSystems = nixpkgs.lib.genAttrs systems;
      packageFor = system:
        let
          pkgs = nixpkgs.legacyPackages.${system};
          manifest = builtins.fromTOML (builtins.readFile ./Cargo.toml);
        in pkgs.rustPlatform.buildRustPackage {
          pname = manifest.package.name;
          version = manifest.package.version;
          src = pkgs.lib.cleanSourceWith {
            src = ./.;
            filter = path: type:
              let name = baseNameOf path;
              in !(builtins.elem name [ "target" ".git" "result" ] && type == "directory")
                && !(pkgs.lib.hasPrefix "result" name);
          };
          cargoLock.lockFile = ./Cargo.lock;
          nativeBuildInputs = [ pkgs.pkg-config ];
          buildInputs = [ pkgs.oniguruma ];
          meta = {
            description = manifest.package.description;
            license = pkgs.lib.licenses.mit;
            mainProgram = "dcat";
            platforms = systems;
          };
        };
    in {
      packages = forAllSystems (system: {
        default = packageFor system;
        dcat = self.packages.${system}.default;
      });
      apps = forAllSystems (system: {
        default = { type = "app"; program = "${self.packages.${system}.default}/bin/dcat"; meta.description = "Terminal document viewer"; };
      });
      checks = forAllSystems (system: { dcat = self.packages.${system}.default; });
      devShells = forAllSystems (system:
        let pkgs = nixpkgs.legacyPackages.${system};
        in { default = pkgs.mkShell {
          packages = with pkgs; [ cargo rustc rustfmt clippy rust-analyzer pkg-config ];
          buildInputs = [ pkgs.oniguruma ];
          RUST_SRC_PATH = "${pkgs.rustPlatform.rustLibSrc}";
        }; });
    };
}

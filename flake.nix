{
  description = "Source generators for F#, to use with WoofWare.Doggerel";

  inputs = {
    flake-utils.url = "github:numtide/flake-utils";
    nixpkgs.url = "github:NixOS/nixpkgs/nixpkgs-unstable";
    rust-overlay = {
      url = "github:oxalica/rust-overlay";
      inputs.nixpkgs.follows = "nixpkgs";
    };
  };

  outputs = {
    nixpkgs,
    flake-utils,
    rust-overlay,
    ...
  }:
    flake-utils.lib.eachSystem ["aarch64-darwin" "aarch64-linux" "x86_64-linux"] (system: let
      pkgs = import nixpkgs {
        inherit system;
        overlays = [(import rust-overlay)];
      };
      rust = pkgs.rust-bin.stable.latest.default.override {
        # `tools/notices.py` reads the standard library's source.
        extensions = ["rust-src"];
        # Generators are WebAssembly modules.
        targets = ["wasm32-unknown-unknown"];
      };
    in {
      formatter = pkgs.alejandra;
      devShells.default = pkgs.mkShell {
        packages = [
          rust
          pkgs.dotnetCorePackages.sdk_10_0
          pkgs.python3
          pkgs.shellcheck
        ];
      };
    });
}

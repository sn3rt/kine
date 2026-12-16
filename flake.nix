{
  description = "kine — zero-dependency pure-math motion, spring physics, and visual effect engine";

  inputs = {
    nixpkgs.url = "github:NixOS/nixpkgs?rev=78cc855faf4382e44b781c23bf9f456b924ef0e2";
    flake-utils.url = "github:numtide/flake-utils";
    rust-overlay = {
      url = "github:oxalica/rust-overlay";
      inputs.nixpkgs.follows = "nixpkgs";
    };
  };

  outputs =
    {
      self,
      nixpkgs,
      flake-utils,
      rust-overlay,
      ...
    }:
    let
      systems = [
        "x86_64-linux"
        "aarch64-linux"
      ];
      manifest = builtins.fromTOML (builtins.readFile ./Cargo.toml);
      version = manifest.package.version;
      rustChannel = (builtins.fromTOML (builtins.readFile ./rust-toolchain.toml)).toolchain.channel;
    in
    flake-utils.lib.eachSystem systems (
      system:
      let
        pkgs = import nixpkgs {
          inherit system;
          overlays = [ rust-overlay.overlays.default ];
        };

        rustToolchain = pkgs.rust-bin.stable.${rustChannel}.default.override {
          extensions = [
            "rust-src"
            "rust-analyzer"
            "clippy"
            "rustfmt"
          ];
        };

        rustPlatform = pkgs.makeRustPlatform {
          cargo = rustToolchain;
          rustc = rustToolchain;
        };

        kineCheck = rustPlatform.buildRustPackage {
          pname = "kine-check";
          inherit version;
          src = pkgs.lib.cleanSource ./.;
          cargoLock.lockFile = ./Cargo.lock;

          buildPhase = ''
            runHook preBuild
            cargo check --offline --no-default-features
            cargo check --offline --all-targets --all-features
            runHook postBuild
          '';

          checkPhase = ''
            runHook preCheck
            cargo fmt --check
            cargo test --offline --no-default-features
            cargo test --offline --all-features
            cargo clippy --offline --all-targets --all-features -- -D warnings
            RUSTDOCFLAGS="-D warnings" cargo doc --offline --all-features --no-deps
            runHook postCheck
          '';

          installPhase = ''
            mkdir -p "$out"
            touch "$out/ok"
          '';
        };
      in
      {
        checks = {
          kine = kineCheck;
          default = kineCheck;
        };

        devShells.default = pkgs.mkShell {
          packages = [
            rustToolchain
            pkgs.git
          ];
          RUST_BACKTRACE = 1;
        };
      }
    );
}

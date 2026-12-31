{
  description = "Annotation Station development environment";

  inputs = {
    nixpkgs.url = "github:NixOS/nixpkgs/nixos-26.05";
    rust-overlay = {
      url = "github:oxalica/rust-overlay";
      inputs.nixpkgs.follows = "nixpkgs";
    };
  };

  outputs =
    { nixpkgs, rust-overlay, ... }:
    let
      systems = [
        "x86_64-linux"
        "aarch64-linux"
        "aarch64-darwin"
      ];
    in
    {
      devShells = nixpkgs.lib.genAttrs systems (
        system:
        let
          pkgs = import nixpkgs {
            inherit system;
            overlays = [ rust-overlay.overlays.default ];
          };

          # Version and components come from rust-toolchain.toml.
          rust = pkgs.rust-bin.fromRustupToolchainFile ./rust-toolchain.toml;

          # Must equal the `wasm-bindgen` version pinned in Cargo.toml (`=x.y.z`);
          # the CLI refuses to process a module built with a different version.
          wasm-bindgen-cli = pkgs.wasm-bindgen-cli_0_2_126;

          python = pkgs.python3.withPackages (ps: [
            ps.pytest
            ps.playwright
            ps.pytest-playwright
            ps.pytest-xdist
          ]);
        in
        {
          default = pkgs.mkShell (
            {
              packages = [
                rust
                wasm-bindgen-cli
                pkgs.nodejs_24
                pkgs.just
                pkgs.biome
                python
                pkgs.ruff
                pkgs.basedpyright
                pkgs.cargo-audit
              ];

              # Playwright uses nixpkgs' browser builds, which match its driver version.
              PLAYWRIGHT_BROWSERS_PATH = pkgs.playwright-driver.browsers;
              PLAYWRIGHT_SKIP_VALIDATE_HOST_REQUIREMENTS = "true";
            }
            // pkgs.lib.optionalAttrs pkgs.stdenv.isLinux {
              # WebKit draws with OpenGL. The tests give it this driver (e2e/conftest.py), because the
              # machine's own is built for other packages than these and may not load.
              E2E_EGL_DRIVER = "${pkgs.mesa}/share/glvnd/egl_vendor.d/50_mesa.json";
            }
          );

          # Only for `just agreement-reference`: the independent implementation that the
          # agreement statistics are checked against. Not needed to build or test.
          agreement-reference = pkgs.mkShell {
            packages = [ (pkgs.rWrapper.override { packages = [ pkgs.rPackages.irr ]; }) ];
          };
        }
      );
    };
}

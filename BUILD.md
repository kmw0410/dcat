# Build and development

## Rust build and installation

You need stable Rust (Cargo and rustc), a C compiler, and a linker. On Nix, the development shell below provides the required tools and libraries. Run these commands from the repository root.

```sh
# Development build
cargo build --locked
./target/debug/dcat README.md

# Optimized release build
cargo build --locked --release
./target/release/dcat README.md

# Install into Cargo's binary directory
cargo install --path . --locked
```

`cargo build` only builds the executable; it does not replace an existing `dcat` installation on your PATH. After installation, make sure Cargo's binary directory is on your PATH.

## Nix

The flake provides a package, app, and development shell for Linux on x86_64/aarch64 and macOS on aarch64. `flake.lock` pins the nixpkgs version. The pinned nixpkgs no longer supports Intel macOS. Enable the `nix-command` and `flakes` experimental features in your Nix configuration.

```sh
# Run directly
nix run . -- README.md

# Build the package
nix build .
./result/bin/dcat README.md

# Enter a shell with development tools
nix develop

# Run checks without entering the shell
nix develop --command cargo test --locked
nix flake check
```

## Validation

```sh
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
cargo build --locked
```

After changing GitHub Actions configuration, also validate the workflows:

```sh
nix shell nixpkgs#actionlint --command actionlint .github/workflows/*.yml
```

## GitHub Actions releases

[validate.yml](.github/workflows/validate.yml) supports pull requests, manual runs, and calls from other workflows. It runs the four validation commands above using stable Rust.

[release.yml](.github/workflows/release.yml) runs on every push to `main`, or manually on `main`. It calls validation, reads the Cargo version, builds each architecture, and publishes a regular release, in that order. All builds must succeed before publication. Every job uses a standard GitHub-hosted runner.

[flake-update.yml](.github/workflows/flake-update.yml) refreshes `flake.lock` on regular `main` pushes or manual runs. It runs `nix flake check` before committing and pushing a changed lock file. After that push it dispatches [nix-check.yml](.github/workflows/nix-check.yml), which checks the updated commit. Direct pushes that change only `flake.nix` or `flake.lock` also run only the Nix check; they do not start the release workflow. The update uses the workflow's `GITHUB_TOKEN`, so its push does not itself trigger another push workflow.

| Platform | Rust target | Runner | Build method |
| --- | --- | --- | --- |
| Linux x86_64 | `x86_64-unknown-linux-musl` | `ubuntu-24.04` | Native musl |
| Linux x86 | `i686-unknown-linux-musl` | `ubuntu-24.04` | cross |
| Linux ARM64 | `aarch64-unknown-linux-musl` | `ubuntu-24.04-arm` | Native musl |
| Linux ARMv7 hard-float | `armv7-unknown-linux-musleabihf` | `ubuntu-24.04` | cross |

The 32-bit targets are built using Docker-based `cross` 0.2.5. Each output is checked for static linking. Release assets are uncompressed executables named `dcat-<target>` and a `SHA256SUMS` checksum file. The release body includes a changelog since the previous reachable version tag (all commits for the first release), a download table, and SHA-256 checksums. Rerunning publication also updates an existing release body. GitHub's automatically generated source archive links are listed separately.

### Publishing a version

Push changes to `main`; no manual tag push is required. The workflow derives `vMAJOR.MINOR.PATCH` from `Cargo.toml` and creates the tag when creating a new release. To publish a new version, update `Cargo.toml` and `Cargo.lock` before committing:

```sh
git push origin main
```

The release title follows the format **dcat v0.1.0**. It is published as a regular release, not a draft or prerelease. Pushes with the same Cargo version update the existing release assets and notes without moving its Git tag; the notes identify the actual build commit. Bump the Cargo version for a distinct release with a matching source tag. Manual runs must select `main`. Publication uses the workflow's `GITHUB_TOKEN` with `contents: write` permission on the release job.

### Using a release binary

Download the file matching your architecture, then rename it and make it executable:

```sh
mv dcat-x86_64-unknown-linux-musl dcat
chmod +x dcat
./dcat --version
```

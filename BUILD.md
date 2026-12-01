# 빌드 및 개발

[English README](README.md) · [한국어 README](README_ko.md)

## Rust 빌드 및 설치

Rust stable의 Cargo와 rustc, C 컴파일러 및 링커가 필요합니다. Nix에서는 아래 개발 셸로 필요한 도구와 라이브러리를 준비할 수 있습니다. 명령은 저장소 루트에서 실행합니다.

```sh
# 개발용 빌드
cargo build --locked
./target/debug/dcat README.md

# 최적화된 릴리즈 빌드
cargo build --locked --release
./target/release/dcat README.md

# Cargo 바이너리 디렉터리에 설치
cargo install --path . --locked
```

`cargo build`는 실행 파일을 빌드할 뿐 PATH에 설치된 기존 `dcat`을 교체하지 않습니다. 설치 후에는 Cargo 바이너리 디렉터리가 PATH에 포함되어 있어야 합니다.

## Nix

flake는 Linux x86_64·aarch64와 macOS aarch64용 패키지, 앱, 개발 셸을 제공합니다. `flake.lock`으로 nixpkgs 버전을 고정합니다. 현재 고정된 nixpkgs는 Intel macOS를 지원하지 않습니다. Nix의 `nix-command`와 `flakes` 기능을 활성화한 환경에서 사용합니다.

```sh
# 바로 실행
nix run . -- README.md

# 패키지 빌드
nix build .
./result/bin/dcat README.md

# 개발 도구가 있는 셸 진입
nix develop

# 셸에 진입하지 않고 검증
nix develop --command cargo test --locked
nix flake check
```

## 검증

```sh
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
cargo build --locked
```

GitHub Actions 설정을 수정했다면 워크플로도 검사합니다.

```sh
nix shell nixpkgs#actionlint --command actionlint .github/workflows/validate.yml .github/workflows/release.yml
```

## GitHub Actions 릴리즈

[validate.yml](.github/workflows/validate.yml)은 pull request, `main` push, 수동 실행 및 다른 워크플로의 호출을 지원합니다. Rust stable에서 위의 네 가지 검증 명령을 실행합니다.

[release.yml](.github/workflows/release.yml)은 `v*` 태그 push 시 실행됩니다. 검증 → 버전 확인 → 아키텍처별 빌드 → 정식 릴리즈 게시 순서로 진행하며, 모든 빌드가 성공해야 게시합니다. 모든 작업은 GitHub 기본 제공 러너에서 실행합니다.

| 대상 | Rust target | 러너 | 빌드 방식 |
| --- | --- | --- | --- |
| Linux x86_64 | `x86_64-unknown-linux-musl` | `ubuntu-24.04` | 네이티브 musl |
| Linux x86 | `i686-unknown-linux-musl` | `ubuntu-24.04` | cross |
| Linux ARM64 | `aarch64-unknown-linux-musl` | `ubuntu-24.04-arm` | 네이티브 musl |
| Linux ARMv7 hard-float | `armv7-unknown-linux-musleabihf` | `ubuntu-24.04` | cross |

32비트 대상은 Docker 기반 `cross` 0.2.5로 빌드합니다. 각 결과물은 정적으로 링크되었는지 확인합니다. 릴리즈에 올리는 파일은 압축하지 않은 실행 파일 `dcat-<target>`입니다. GitHub가 자동 제공하는 소스 아카이브 링크는 별도로 표시됩니다.

### 버전 게시 절차

`Cargo.toml`의 패키지 버전과 `Cargo.lock`을 함께 갱신하고 변경 사항을 커밋합니다. 태그는 `vMAJOR.MINOR.PATCH` 형식이어야 하며 Cargo 버전과 정확히 일치해야 합니다. 예를 들어 버전이 `0.1.0`인 커밋에서 다음을 실행합니다.

```sh
git tag v0.1.0
git push origin v0.1.0
```

릴리즈 제목은 **dcat v0.1.0** 형식입니다. draft나 prerelease가 아닌 정식 릴리즈로 게시합니다. 수동 실행 시에도 버전 태그를 선택해야 하며, 브랜치에서 실행하면 릴리즈 작업은 생략됩니다. 게시에는 워크플로의 `GITHUB_TOKEN`과 해당 작업의 `contents: write` 권한을 사용합니다.

### 배포 바이너리 사용

아키텍처에 맞는 파일을 다운로드한 뒤 이름과 실행 권한을 설정합니다.

```sh
mv dcat-x86_64-unknown-linux-musl dcat
chmod +x dcat
./dcat --version
```

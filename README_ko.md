[English](./README.md)

# dcat
Rust로 제작된 리눅스용 터미널 마크다운·텍스트 뷰어

## 기능
dcat은 다음과 같은 기능을 제공합니다.

- 마크다운 렌더링 (체크박스 목록, 취소선, 링크 등)
- 파일 확장자에 따른 문법 강조
- 마크다운에 포함된 이미지 표시 **(지원하는 터미널에서만 가능)**
- CLI 옵션과 `dcat configure` 설정 지원

<details>
<summary>지원 언어 및 파일 형식</summary>

Rust, Python, C, C++, C#, Java, Go, JavaScript, TypeScript, TSX, TOML, Nix, Dockerfile, Ruby, PHP, Lua, Scala, Haskell, HTML, CSS, JSON, YAML, XML, SQL, Markdown, LaTeX, reStructuredText, Bash, Makefile, Diff 등

</details>

## 빌드 및 설치
[BUILD.md](./BUILD.md) (영문)에서 릴리스 바이너리 설치, Nix 사용, 소스 빌드 방법을 확인하세요.

## 사용 방법
터미널에서 다음과 같이 명령어를 사용하세요. 예시는 Markdown 및 코드 파일을 기준으로 작성했으며, 상황에 따라 적절히 조합하여 사용할 수 있습니다.

```sh
# Markdown
dcat YOUR_DOCUMENTS.md
dcat YOUR_DOCUMENTS.md --source # 렌더링 없이 원문을 문법 강조해 표시
dcat YOUR_DOCUMENTS.md --render # 렌더링 후 표시 (일회성 플래그)
```

```sh
# 코드
dcat main.rs
dcat --language python main.py # 언어 지정
dcat --list-languages # 지원하는 문법 이름과 확장자 확인
dcat main.rs lib.rs # 여러 파일을 순서대로 출력
```

```sh
# 기타
dcat configure # 설정 메뉴 열기
# 색상 표시 끄기
dcat main.css --no-color

# 파이프 조합
cat index.html | dcat
```

이미지 파일은 직접 열 수 없습니다. Markdown에서 참조한 이미지는 dcat이 터미널의 이미지 프로토콜을 감지하면 표시하고, 감지하지 못하면 이미지 설명을 표시합니다. Kitty 이미지 지원 여부는 이미지가 나올 때 터미널에 질의해 확인합니다. 소스 파일과 일반 stdin 입력은 들어오는 대로 출력합니다. Markdown 렌더링은 문서 전체를 읽으며 입력 크기는 64 MiB로 제한됩니다. 더 큰 Markdown 파일은 `--source`로 볼 수 있습니다.

## 설정
`dcat configure`에서 방향키와 Enter 키로 렌더링 여부, 이미지 프로토콜, 줄번호, 파일명 표시 여부를 변경할 수 있습니다. 설정 파일은 `$XDG_CONFIG_HOME/dcat/config.toml`에 저장됩니다. `XDG_CONFIG_HOME`이 설정되지 않은 경우 `~/.config/dcat/config.toml`에 저장됩니다.

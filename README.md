[한국어](./README_ko.md)

# dcat
A terminal Markdown and text viewer for Linux, written in Rust.

## Features
dcat provides the following features:

- Markdown rendering with task lists, strikethrough, and links
- Syntax highlighting based on file extensions
- Images embedded in Markdown **(on supported terminals)**
- CLI options and settings managed with `dcat configure`

<details>
<summary>Supported languages and file types</summary>

Rust, Python, C, C++, C#, Java, Go, JavaScript, TypeScript, TSX, TOML, Nix, Dockerfile, Ruby, PHP, Lua, Scala, Haskell, HTML, CSS, JSON, YAML, XML, SQL, Markdown, LaTeX, reStructuredText, Bash, Makefile, Diff, and more.

</details>

## Build and installation
See [BUILD.md](./BUILD.md) for release binary installation, Nix usage, and source builds.

## Usage
Run the following commands in your terminal. These examples use Markdown and source code files; combine the options as needed.

```sh
# Markdown
dcat YOUR_DOCUMENTS.md
dcat YOUR_DOCUMENTS.md --source # Show syntax-highlighted Markdown source
dcat YOUR_DOCUMENTS.md --render # Display rendered Markdown (for this invocation)
```

```sh
# Source code
dcat main.rs
dcat --language python main.py # Specify the language
dcat --list-languages # Show all supported syntax names and extensions
dcat main.rs lib.rs # Display multiple files in order
```

```sh
# Other
dcat configure # Open the settings menu
# Disable colors
dcat main.css --no-color

# Pipe input
cat index.html | dcat
```

Image files cannot be opened directly. Images referenced in Markdown are displayed when dcat recognizes the terminal's image protocol; otherwise, an image label is shown. Kitty graphics support is checked with a terminal query when an image is encountered. Source files and plain stdin are printed as they arrive. Rendered Markdown is processed as a complete document, with a 64 MiB input limit. Larger Markdown files can still be viewed with `--source`.

## Configuration
Use the arrow keys and Enter in `dcat configure` to change rendering, image protocol, line numbers, and filename display. The configuration file is saved to `$XDG_CONFIG_HOME/dcat/config.toml`. If `XDG_CONFIG_HOME` is not set, it is saved to `~/.config/dcat/config.toml`.

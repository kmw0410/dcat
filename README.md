[한국어](./README_ko.md)

# dcat
A terminal Markdown and document viewer for Linux, written in Rust.

## Features
dcat provides the following features:

- Markdown rendering
- Syntax highlighting
- Image display **(available only in supported terminals)**
- Command-line flags and options

<details>
<summary>Supported languages and file types</summary>

Rust, Python, C, C++, C#, Java, Go, JavaScript, TypeScript, TSX, TOML, Nix, Dockerfile, Ruby, PHP, Lua, Scala, Haskell, HTML, CSS, JSON, YAML, XML, SQL, Markdown, LaTeX, reStructuredText, Bash, Makefile, Diff, and more.

</details>

## Build and installation
Follow [BUILD.md](./BUILD.md) to build and install dcat, or use a prebuilt binary available under Releases.

**The guide also covers Nix usage.**

## Usage
Run the following commands in your terminal. These examples use Markdown and source code files; combine the options as needed.

```sh
# Markdown
dcat YOUR_DOCUMENTS.md
dcat YOUR_DOCUMENTS.md --source # Display without rendering (for this invocation)
dcat YOUR_DOCUMENTS.md --render # Display rendered Markdown (for this invocation)

# Source code
dcat main.rs
dcat --language python main.py # Specify the language

# Disable colors
dcat main.css --no-color

# Pipe input
cat index.html | dcat
```

## Configuration
Use the arrow keys and Enter in `dcat configure` to change rendering, image protocol, line numbers, and filename display. The configuration file is saved to `$XDG_CONFIG_HOME/dcat/config.toml`. If `XDG_CONFIG_HOME` is not set, it is saved to `~/.config/dcat/config.toml`.

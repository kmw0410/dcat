use pulldown_cmark::HeadingLevel;
use std::{
    io::{self, BufWriter, Write},
    path::Path,
};
mod layout;
mod parser;
fn heading_style(level: HeadingLevel) -> &'static str {
    match level {
        HeadingLevel::H1 => "\x1b[1;36m",
        HeadingLevel::H2 => "\x1b[1;34m",
        HeadingLevel::H3 => "\x1b[1;35m",
        HeadingLevel::H4 => "\x1b[1m",
        HeadingLevel::H5 => "\x1b[3;36m",
        HeadingLevel::H6 => "\x1b[2;3m",
    }
}
pub fn render_to(
    source: &str,
    color: bool,
    width: usize,
    base: &Path,
    protocol: crate::config::Protocol,
    images: bool,
    out: &mut dyn Write,
) -> io::Result<()> {
    let mut out = BufWriter::with_capacity(32 * 1024, out);
    let renderer = layout::Renderer {
        color,
        width: width.max(1),
        base,
        protocol,
        images,
    };
    let mut inline = Vec::new();
    for node in parser::parse(source) {
        if !layout::is_block(&node) {
            inline.push(node);
            continue;
        }
        if !inline.is_empty() {
            out.write_all(renderer.blocks(&inline, "").as_bytes())?;
            inline.clear();
        }
        out.write_all(renderer.blocks(&[node], "").as_bytes())?;
    }
    if !inline.is_empty() {
        out.write_all(renderer.blocks(&inline, "").as_bytes())?;
    }
    out.flush()
}

#[cfg(test)]
pub fn render(
    source: &str,
    color: bool,
    width: usize,
    base: &Path,
    protocol: crate::config::Protocol,
    images: bool,
) -> String {
    let mut out = Vec::new();
    render_to(source, color, width, base, protocol, images, &mut out)
        .expect("writing to Vec cannot fail");
    String::from_utf8(out).expect("renderer produces UTF-8")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Protocol;
    fn plain(source: &str, width: usize) -> String {
        render(source, false, width, Path::new("."), Protocol::None, false)
    }
    #[test]
    fn streaming_matches_whole_document_rendering() {
        let source = "# Title\n\nParagraph with **bold** and [link](https://example.com).\n\n<div>one</div>\n\n<div>two</div>\n\n- first\n- second\n\n| A | B |\n|---|---|\n| 1 | 2 |\n\n```rust\nfn main() {}\n```\n\n---\n";
        let nodes: Vec<_> = parser::parse(source).collect();
        let renderer = layout::Renderer {
            color: false,
            width: 32,
            base: Path::new("."),
            protocol: Protocol::None,
            images: false,
        };
        assert_eq!(plain(source, 32), renderer.blocks(&nodes, ""));
    }
    #[test]
    fn code_preserves_tabs_spaces_and_long_lines() {
        let code = "\tlet    x = 12345678901234567890;\n\n    indented\n";
        assert!(plain(&format!("```rust\n{code}```"), 10).contains(code));
    }
    #[test]
    fn nested_lists_and_quotes_keep_continuation_prefixes() {
        let result = plain(
            "> - one **two** three four five six\n>   - nested words continue here",
            18,
        );
        assert!(result.contains("│ • one two"));
        assert!(result.contains("│   • nested"));
        for line in result.lines().filter(|l| !l.trim().is_empty()) {
            assert!(line.starts_with("│ "));
            assert!(unicode_width::UnicodeWidthStr::width(line) <= 18, "{line}");
        }
    }
    #[test]
    fn v_checkbox_and_standalone_checkbox_lines_render() {
        let list = plain(
            "- [ ] todo\n- [V] done\n- [v] also done\n- [x] standard",
            80,
        );
        assert!(list.contains("• ☐ todo"), "{list}");
        assert!(list.contains("• ☑ done"), "{list}");
        assert!(list.contains("• ☑ also done"), "{list}");
        assert!(list.contains("• ☑ standard"), "{list}");

        let standalone = plain("[ ] todo\n[V] done", 80);
        assert!(standalone.contains("☐ todo\n☑ done\n"), "{standalone}");
        assert!(plain("A [V] marker in text", 80).contains("A [V] marker in text"));
        assert!(plain("- `[V] code`", 80).contains("[V] code"));
    }
    #[test]
    fn tables_align_and_fit_terminal() {
        let result = plain(
            "| Name | Count |\n| :--- | ---: |\n| 가나다 | 1 |\n| Long name here | 200 |",
            24,
        );
        assert!(result.contains('┼'));
        let lines: Vec<_> = result.lines().filter(|l| !l.is_empty()).collect();
        let widths: Vec<_> = lines
            .iter()
            .map(|l| unicode_width::UnicodeWidthStr::width(*l))
            .collect();
        assert!(widths.iter().all(|w| *w == widths[0] && *w <= 24));
        assert!(result.contains("   1 │"));
    }
    #[test]
    fn heading_levels_have_distinct_styles_and_block_spacing() {
        let text = "# One\n## Two\n### Three\n#### Four\n##### Five\n###### Six\n\nBody";
        let rendered = render(text, true, 80, Path::new("."), Protocol::None, false);
        for level in [
            HeadingLevel::H1,
            HeadingLevel::H2,
            HeadingLevel::H3,
            HeadingLevel::H4,
            HeadingLevel::H5,
            HeadingLevel::H6,
        ] {
            assert!(rendered.contains(heading_style(level)));
        }
        let plain = render(text, false, 80, Path::new("."), Protocol::None, false);
        assert!(plain.contains("One\n═══\n"));
        assert!(plain.contains("Two\n───\n"));
        assert!(plain.contains("Six\n\nBody"));
    }
    #[test]
    fn heading_rule_counts_unicode_and_inline_code() {
        let rendered = render(
            "# 한글 `code`",
            false,
            6,
            Path::new("."),
            Protocol::None,
            false,
        );
        assert!(rendered.contains("══════\n"));
    }
    #[test]
    fn markdown_image_uses_selected_backend_or_fallback() {
        let dir = std::env::temp_dir().join(format!("dcat-markdown-image-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("sample.png");
        image::RgbImage::from_pixel(2, 2, image::Rgb([0, 0, 255]))
            .save(&path)
            .unwrap();
        let source = "![sample](sample.png)";
        let iterm = render(source, false, 80, &dir, Protocol::Iterm2, true);
        let fallback = render(source, false, 80, &dir, Protocol::None, true);
        std::fs::remove_dir_all(dir).unwrap();
        assert!(iterm.contains("\x1b]1337;File=inline=1;"));
        assert!(fallback.contains("[Image: sample"));
        assert!(!fallback.contains('\x1b'));
    }
    #[test]
    fn table_images_are_emitted_outside_table_cells() {
        let dir = std::env::temp_dir().join(format!("dcat-table-image-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("sample.png");
        image::RgbImage::from_pixel(2, 2, image::Rgb([0, 0, 255]))
            .save(&path)
            .unwrap();
        let source = "| ![preview](sample.png) | Description |\n|:---:|:---:|\n| Markdown | Code |";
        let rendered = render(source, false, 80, &dir, Protocol::Iterm2, true);
        std::fs::remove_dir_all(dir).unwrap();
        let image_end = rendered.find('\x07').unwrap();
        let table_start = rendered.find('│').unwrap();
        assert!(image_end < table_start);
        assert!(rendered[image_end + 1..table_start].starts_with('\n'));
        assert!(rendered[table_start..].contains("[Image: preview"));
        assert!(!rendered[table_start..].contains("\x1b]1337;"));
    }
    #[test]
    fn links_are_clickable_only_with_terminal_formatting() {
        let source = "[A long website label](https://example.com/path)";
        let colored = render(source, true, 15, Path::new("."), Protocol::None, false);
        assert!(colored.contains("\x1b]8;;https://example.com/path\x1b\\"));
        assert!(colored.contains("\x1b]8;;\x1b\\"));
        for line in colored.lines().filter(|line| !line.is_empty()) {
            assert!(textwrap::core::display_width(line) <= 15, "{line:?}");
        }
        let plain = render(source, false, 80, Path::new("."), Protocol::None, false);
        assert!(!plain.contains("\x1b]8;;"));
        assert!(plain.contains("https://example.com/path"));
    }
    #[test]
    fn markdown_controls_cannot_inject_terminal_commands() {
        let source = "before \x1b]52;c;SGVsbG8=\x07 after\n\n`code\x1b[31m`";
        let result = plain(source, 80);
        assert!(!result.contains('\x1b'));
        assert!(!result.contains('\x07'));
        assert!(result.contains('�'));
        let colored = render(source, true, 80, Path::new("."), Protocol::None, false);
        assert!(!colored.contains("\x1b]52"));
    }
}

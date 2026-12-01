use pulldown_cmark::HeadingLevel;
use std::path::Path;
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
pub fn render(
    source: &str,
    color: bool,
    width: usize,
    base: &Path,
    protocol: crate::config::Protocol,
    images: bool,
) -> String {
    layout::Renderer {
        color,
        width: width.max(1),
        base,
        protocol,
        images,
    }
    .blocks(&parser::parse(source), "")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Protocol;
    fn plain(source: &str, width: usize) -> String {
        render(source, false, width, Path::new("."), Protocol::None, false)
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
        let kitty = render(source, false, 80, &dir, Protocol::Kitty, true);
        let fallback = render(source, false, 80, &dir, Protocol::None, true);
        std::fs::remove_dir_all(dir).unwrap();
        assert!(kitty.contains("\x1b_Ga=T,f=100,q=2,"));
        assert!(fallback.contains("[Image: sample"));
        assert!(!fallback.contains('\x1b'));
    }
}

use pulldown_cmark::{CodeBlockKind, Event, HeadingLevel, Tag, TagEnd};
use std::path::Path;
use unicode_width::UnicodeWidthStr;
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
pub fn parse(source: &str) -> Vec<Event<'_>> {
    parser::parse(source)
        .into_iter()
        .flat_map(parser::Node::events)
        .collect()
}
pub fn render(
    source: &str,
    color: bool,
    width: usize,
    base: &Path,
    protocol: crate::config::Protocol,
    images: bool,
) -> String {
    let mut output = String::new();
    let mut lists: Vec<Option<u64>> = Vec::new();
    let mut code: Option<(String, String)> = None;
    let mut links = Vec::new();
    let mut image: Option<(String, String)> = None;
    let mut heading = None;
    let mut heading_width = 0;
    for event in parse(source) {
        if let Some((_, text)) = image.as_mut() {
            if let Event::Text(t) = &event {
                text.push_str(t);
                continue;
            }
        }
        match event {
            Event::Start(Tag::CodeBlock(kind)) => {
                code = Some((
                    match kind {
                        CodeBlockKind::Fenced(l) => {
                            l.split_whitespace().next().unwrap_or("").to_owned()
                        }
                        _ => String::new(),
                    },
                    String::new(),
                ))
            }
            Event::End(TagEnd::CodeBlock) => {
                if let Some((lang, text)) = code.take() {
                    output.push_str(&crate::highlight::render(&text, &lang, color));
                    output.push('\n');
                }
            }
            Event::Text(t) => {
                if heading.is_some() {
                    heading_width += UnicodeWidthStr::width(t.as_ref());
                }
                if let Some((_, text)) = code.as_mut() {
                    text.push_str(&t);
                } else {
                    output.push_str(&t);
                }
            }
            Event::Start(Tag::Heading { level, .. }) => {
                heading = Some(level);
                heading_width = 0;
                output.push('\n');
                if color {
                    output.push_str(heading_style(level));
                }
            }
            Event::End(TagEnd::Heading(level)) => {
                if color {
                    output.push_str("\x1b[0m");
                }
                output.push('\n');
                if matches!(level, HeadingLevel::H1 | HeadingLevel::H2) {
                    output.push_str(
                        &if level == HeadingLevel::H1 {
                            "═"
                        } else {
                            "─"
                        }
                        .repeat(heading_width.min(width).max(1)),
                    );
                    output.push('\n');
                }
                output.push('\n');
                heading = None;
            }
            Event::Start(Tag::Strong) => {
                if color {
                    output.push_str("\x1b[1m");
                }
            }
            Event::Start(Tag::Emphasis) => {
                if color {
                    output.push_str("\x1b[3m");
                }
            }
            Event::End(TagEnd::Strong | TagEnd::Emphasis) => {
                if color {
                    output.push_str("\x1b[0m");
                    if let Some(level) = heading {
                        output.push_str(heading_style(level));
                    }
                }
            }
            Event::Code(t) => {
                if heading.is_some() {
                    heading_width += UnicodeWidthStr::width(t.as_ref());
                }
                if color {
                    output.push_str("\x1b[33m");
                }
                output.push_str(&t);
                if color {
                    output.push_str("\x1b[0m");
                    if let Some(level) = heading {
                        output.push_str(heading_style(level));
                    }
                }
            }
            Event::Start(Tag::List(n)) => lists.push(n),
            Event::End(TagEnd::List(_)) => {
                lists.pop();
                output.push('\n');
            }
            Event::Start(Tag::Item) => {
                output.push('\n');
                output.push_str(&"  ".repeat(lists.len().saturating_sub(1)));
                match lists.last_mut() {
                    Some(Some(n)) => {
                        output.push_str(&format!("{n}. "));
                        *n += 1;
                    }
                    _ => output.push_str("• "),
                }
            }
            Event::Start(Tag::BlockQuote(_)) => output.push_str("│ "),
            Event::Start(Tag::Link { dest_url, .. }) => links.push(dest_url.to_string()),
            Event::End(TagEnd::Link) => {
                if let Some(url) = links.pop() {
                    output.push_str(&format!(" ({url})"));
                }
            }
            Event::Start(Tag::Image { dest_url, .. }) => {
                image = Some((dest_url.to_string(), String::new()))
            }
            Event::End(TagEnd::Image) => {
                if let Some((url, alt)) = image.take() {
                    output.push_str(&crate::images::render(
                        &base.join(&url),
                        &alt,
                        protocol,
                        images,
                    ));
                }
            }
            Event::End(TagEnd::Paragraph | TagEnd::BlockQuote(_)) => output.push_str("\n\n"),
            Event::End(TagEnd::TableCell) => output.push_str(" │ "),
            Event::End(TagEnd::TableHead | TagEnd::TableRow) => output.push('\n'),
            Event::Rule => {
                output.push_str(&"─".repeat(width.min(80)));
                output.push('\n');
            }
            Event::SoftBreak => output.push(' '),
            Event::HardBreak => output.push('\n'),
            Event::Html(t) | Event::InlineHtml(t) => output.push_str(&t),
            _ => {}
        }
    }
    output
        .lines()
        .map(|line| {
            if line.contains("\x1b_G") || line.contains("\x1bP") || line.contains("\x1b]") {
                line.to_owned()
            } else {
                textwrap::fill(line, width.max(1))
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
        + "\n"
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Protocol;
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
}

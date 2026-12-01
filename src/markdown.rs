use pulldown_cmark::{CodeBlockKind, Event, Tag, TagEnd};
use std::path::Path;
mod parser;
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
                if let Some((_, text)) = code.as_mut() {
                    text.push_str(&t);
                } else {
                    output.push_str(&t);
                }
            }
            Event::Start(Tag::Heading { .. }) => {
                output.push('\n');
                if color {
                    output.push_str("\x1b[1;36m");
                }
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
            Event::End(TagEnd::Strong | TagEnd::Emphasis | TagEnd::Heading(_)) => {
                if color {
                    output.push_str("\x1b[0m");
                }
            }
            Event::Code(t) => {
                if color {
                    output.push_str("\x1b[33m");
                }
                output.push_str(&t);
                if color {
                    output.push_str("\x1b[0m");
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

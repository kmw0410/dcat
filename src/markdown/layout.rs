use super::{
    heading_style,
    parser::{self, Node},
};
use pulldown_cmark::{Alignment, CodeBlockKind, Event, HeadingLevel, Tag};
use std::path::Path;
use unicode_width::UnicodeWidthStr;

const LINK_END: &str = "\x1b]8;;\x1b\\";

fn plain_inline(nodes: &[Node<'_>]) -> String {
    let mut out = String::new();
    for node in nodes {
        match node {
            Node::Leaf(Event::Text(t) | Event::Code(t) | Event::Html(t) | Event::InlineHtml(t)) => {
                out.push_str(&crate::output::safe_text(t));
            }
            Node::Leaf(Event::SoftBreak | Event::HardBreak) => out.push(' '),
            Node::Container(_, children) => out.push_str(&plain_inline(children)),
            _ => {}
        }
    }
    out
}

fn code_text(nodes: &[Node<'_>]) -> String {
    let mut out = String::new();
    for node in nodes {
        match node {
            Node::Leaf(Event::Text(t) | Event::Code(t) | Event::Html(t) | Event::InlineHtml(t)) => {
                out.push_str(&crate::output::safe_code(t));
            }
            Node::Container(_, children) => out.push_str(&code_text(children)),
            _ => {}
        }
    }
    out
}

fn encode_file_uri(path: &Path) -> String {
    let mut uri = String::from("file://");
    for byte in path.to_string_lossy().as_bytes() {
        if byte.is_ascii_alphanumeric() || b"/-._~".contains(byte) {
            uri.push(char::from(*byte));
        } else {
            uri.push_str(&format!("%{byte:02X}"));
        }
    }
    uri
}

fn decode_uri_path(value: &str) -> Option<String> {
    let bytes = value.as_bytes();
    let mut decoded = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index] == b'%' && index + 2 < bytes.len() {
            let hex = |byte: u8| (byte as char).to_digit(16).map(|digit| digit as u8);
            if let (Some(high), Some(low)) = (hex(bytes[index + 1]), hex(bytes[index + 2])) {
                decoded.push(high * 16 + low);
                index += 3;
                continue;
            }
        }
        decoded.push(bytes[index]);
        index += 1;
    }
    String::from_utf8(decoded).ok()
}

fn link_target(dest: &str, base: &Path) -> Option<String> {
    if dest.chars().any(char::is_control) {
        return None;
    }
    let lower = dest.to_ascii_lowercase();
    if lower.starts_with("https://")
        || lower.starts_with("http://")
        || lower.starts_with("mailto:")
        || lower.starts_with("file://")
    {
        return (!dest.chars().any(char::is_whitespace)).then(|| dest.to_owned());
    }
    if dest.is_empty() || dest.starts_with('#') || dest.contains(':') {
        return None;
    }
    let (file, fragment) = dest.split_once('#').unwrap_or((dest, ""));
    let file = decode_uri_path(file)?;
    if file.chars().any(char::is_control) {
        return None;
    }
    let path = base.join(file);
    let path = if path.is_absolute() {
        path
    } else {
        std::env::current_dir().ok()?.join(path)
    };
    let mut uri = encode_file_uri(&path);
    if !fragment.is_empty() {
        uri.push('#');
        for byte in fragment.as_bytes() {
            if byte.is_ascii_alphanumeric() || b"-._~".contains(byte) {
                uri.push(char::from(*byte));
            } else {
                uri.push_str(&format!("%{byte:02X}"));
            }
        }
    }
    Some(uri)
}

pub struct Renderer<'a> {
    pub color: bool,
    pub width: usize,
    pub base: &'a Path,
    pub protocol: crate::config::Protocol,
    pub images: bool,
}

pub fn is_block(node: &Node<'_>) -> bool {
    matches!(
        node,
        Node::Container(
            Tag::Paragraph
                | Tag::Heading { .. }
                | Tag::CodeBlock(_)
                | Tag::BlockQuote(_)
                | Tag::List(_)
                | Tag::Table(_),
            _
        ) | Node::Leaf(Event::Rule)
    )
}

impl Renderer<'_> {
    fn inline(&self, nodes: &[Node<'_>]) -> String {
        let mut out = String::new();
        for node in nodes {
            match node {
                Node::Leaf(Event::Text(t) | Event::Html(t) | Event::InlineHtml(t)) => {
                    out.push_str(&crate::output::safe_text(t))
                }
                Node::Leaf(Event::Code(t)) => {
                    out.push_str(&self.styled(&crate::output::safe_text(t), "\x1b[33m"))
                }
                Node::Leaf(Event::SoftBreak) => out.push(' '),
                Node::Leaf(Event::HardBreak) => out.push('\n'),
                Node::Leaf(Event::TaskListMarker(done)) => {
                    out.push_str(if *done { "☑ " } else { "☐ " })
                }
                Node::Container(Tag::Image { dest_url, .. }, children) => {
                    out.push_str(&crate::images::render(
                        &self.base.join(dest_url.as_ref()),
                        &plain_inline(children),
                        self.protocol,
                        self.images,
                    ));
                }
                Node::Container(tag, children) => {
                    let text = self.inline(children);
                    match tag {
                        Tag::Strong => out.push_str(&self.styled(&text, "\x1b[1m")),
                        Tag::Emphasis => out.push_str(&self.styled(&text, "\x1b[3m")),
                        Tag::Link { dest_url, .. } => {
                            let destination = crate::output::safe_text(dest_url);
                            let label = self.styled(&text, "\x1b[4;34m");
                            let displayed = if text == destination {
                                label
                            } else {
                                format!("{label} ({destination})")
                            };
                            if self.color
                                && !text.contains("\x1b_G")
                                && !text.contains("\x1b]1337;")
                                && !text.contains("\x1bP")
                            {
                                if let Some(target) = link_target(dest_url, self.base) {
                                    out.push_str(&format!(
                                        "\x1b]8;;{target}\x1b\\{displayed}{LINK_END}"
                                    ));
                                } else {
                                    out.push_str(&displayed);
                                }
                            } else {
                                out.push_str(&displayed);
                            }
                        }
                        Tag::Strikethrough => out.push_str(&self.styled(&text, "\x1b[9m")),
                        _ => out.push_str(&text),
                    }
                }
                _ => {}
            }
        }
        out
    }
    fn styled(&self, text: &str, style: &str) -> String {
        if self.color {
            format!(
                "{style}{}\x1b[0m",
                text.replace("\x1b[0m", &format!("\x1b[0m{style}"))
            )
        } else {
            text.to_owned()
        }
    }
    fn paragraph(&self, text: &str, prefix: &str) -> String {
        if text.contains("\x1b_G") || text.contains("\x1bP") || text.contains("\x1b]1337;") {
            return format!("{prefix}{text}\n");
        }
        text.split('\n')
            .map(|line| {
                textwrap::wrap(
                    line,
                    textwrap::Options::new(self.width.saturating_sub(prefix.width()).max(1))
                        .wrap_algorithm(textwrap::WrapAlgorithm::FirstFit),
                )
                .iter()
                .map(|part| format!("{prefix}{part}\n"))
                .collect::<String>()
            })
            .collect()
    }

    fn standalone_tasks(&self, nodes: &[Node<'_>], prefix: &str) -> Option<String> {
        if !matches!(nodes.first(), Some(Node::Leaf(Event::Text(text))) if text.starts_with('[')) {
            return None;
        }
        let mut lines = vec![Vec::new()];
        for node in nodes {
            match node {
                Node::Leaf(Event::SoftBreak | Event::HardBreak) => lines.push(Vec::new()),
                other => lines.last_mut()?.push(other.clone()),
            }
        }
        if lines.is_empty() || !lines.iter_mut().all(parser::replace_task_prefix) {
            return None;
        }
        let mut out = String::new();
        for line in lines {
            out.push_str(&self.paragraph(&self.inline(&line), prefix));
        }
        Some(out)
    }

    pub fn blocks(&self, nodes: &[Node<'_>], prefix: &str) -> String {
        let mut out = String::new();
        let mut inline = Vec::new();
        for node in nodes {
            if !is_block(node) {
                inline.push(node.clone());
                continue;
            }
            if !inline.is_empty() {
                out.push_str(&self.paragraph(&self.inline(&inline), prefix));
                inline.clear();
            }
            match node {
                Node::Container(Tag::Paragraph, children) => {
                    if let Some(tasks) = self.standalone_tasks(children, prefix) {
                        out.push_str(&tasks);
                    } else {
                        out.push_str(&self.paragraph(&self.inline(children), prefix));
                    }
                    out.push_str(&format!("{prefix}\n"));
                }
                Node::Container(Tag::Heading { level, .. }, children) => {
                    let text = self.inline(children);
                    out.push_str(
                        &self.paragraph(&self.styled(&text, heading_style(*level)), prefix),
                    );
                    if matches!(level, HeadingLevel::H1 | HeadingLevel::H2) {
                        let rule = if *level == HeadingLevel::H1 {
                            "═"
                        } else {
                            "─"
                        };
                        let length = textwrap::core::display_width(&text)
                            .min(self.width.saturating_sub(prefix.width()))
                            .max(1);
                        out.push_str(&format!("{prefix}{}\n", rule.repeat(length)));
                    }
                    out.push_str(&format!("{prefix}\n"));
                }
                Node::Container(Tag::CodeBlock(kind), children) => {
                    let text = code_text(children);
                    let lang = match kind {
                        CodeBlockKind::Fenced(l) => l.split_whitespace().next().unwrap_or(""),
                        _ => "",
                    };
                    // Preserve code whitespace and physical lines; never pass it through text wrapping.
                    let highlighted = crate::highlight::render(&text, lang, self.color);
                    for line in highlighted.split_inclusive('\n') {
                        out.push_str(prefix);
                        out.push_str(line);
                    }
                    if !out.ends_with('\n') {
                        out.push('\n');
                    }
                    out.push_str(&format!("{prefix}\n"));
                }
                Node::Container(Tag::BlockQuote(_), children) => {
                    out.push_str(&self.blocks(children, &format!("{prefix}│ ")))
                }
                Node::Container(Tag::List(start), children) => {
                    for (index, item) in children.iter().enumerate() {
                        if let Node::Container(Tag::Item, content) = item {
                            let marker = start
                                .map(|n| format!("{}. ", n + index as u64))
                                .unwrap_or_else(|| "• ".into());
                            let continuation = format!("{prefix}{}", " ".repeat(marker.width()));
                            let rendered = self.blocks(content, &continuation);
                            if let Some(rest) = rendered.strip_prefix(&continuation) {
                                out.push_str(&format!("{prefix}{marker}{rest}"));
                            }
                        }
                    }
                }
                Node::Container(Tag::Table(alignments), children) => {
                    out.push_str(&self.table(children, alignments, prefix))
                }
                Node::Leaf(Event::Rule) => out.push_str(&format!(
                    "{prefix}{}\n",
                    "─".repeat(self.width.saturating_sub(prefix.width()).max(1))
                )),
                _ => {}
            }
        }
        if !inline.is_empty() {
            out.push_str(&self.paragraph(&self.inline(&inline), prefix));
        }
        out
    }
    fn table(&self, nodes: &[Node<'_>], alignments: &[Alignment], prefix: &str) -> String {
        let text_renderer = Renderer {
            color: self.color,
            width: self.width,
            base: self.base,
            protocol: self.protocol,
            images: false,
        };
        let mut image_output = String::new();
        let rows: Vec<Vec<String>> = nodes
            .iter()
            .filter_map(|n| {
                if let Node::Container(_, cells) = n {
                    Some(
                        cells
                            .iter()
                            .filter_map(|c| {
                                if let Node::Container(Tag::TableCell, content) = c {
                                    if self.images && self.protocol != crate::config::Protocol::None
                                    {
                                        self.table_images(content, &mut image_output);
                                    }
                                    Some(text_renderer.inline(content))
                                } else {
                                    None
                                }
                            })
                            .collect(),
                    )
                } else {
                    None
                }
            })
            .collect();
        let count = alignments.len();
        if count == 0 {
            return String::new();
        }
        let available = self.width.saturating_sub(prefix.width());
        // Very narrow terminals use stacked cells rather than overflowing a wide table.
        if available < count * 4 + 1 {
            image_output.push_str(
                &rows
                    .iter()
                    .map(|row| {
                        row.iter()
                            .map(|cell| self.paragraph(cell, prefix))
                            .collect::<String>()
                            + "\n"
                    })
                    .collect::<String>(),
            );
            return image_output;
        }
        let mut widths = vec![1; count];
        for row in &rows {
            for (i, cell) in row.iter().enumerate().take(count) {
                widths[i] = widths[i].max(textwrap::core::display_width(cell));
            }
        }
        let budget = available - (count * 3 + 1);
        while widths.iter().sum::<usize>() > budget {
            let index = (0..count).max_by_key(|i| widths[*i]).unwrap();
            widths[index] -= 1;
        }
        let border = format!(
            "{prefix}├{}┤\n",
            widths
                .iter()
                .map(|w| "─".repeat(w + 2))
                .collect::<Vec<_>>()
                .join("┼")
        );
        let mut out = image_output;
        for (row_index, row) in rows.iter().enumerate() {
            let wrapped: Vec<Vec<String>> = (0..count)
                .map(|i| {
                    textwrap::wrap(
                        row.get(i).map(String::as_str).unwrap_or(""),
                        textwrap::Options::new(widths[i])
                            .wrap_algorithm(textwrap::WrapAlgorithm::FirstFit),
                    )
                    .iter()
                    .map(ToString::to_string)
                    .collect()
                })
                .collect();
            for line in 0..wrapped.iter().map(Vec::len).max().unwrap_or(1) {
                out.push_str(&format!("{prefix}│"));
                for i in 0..count {
                    let cell = wrapped[i].get(line).map(String::as_str).unwrap_or("");
                    let padding = widths[i].saturating_sub(textwrap::core::display_width(cell));
                    let left = match alignments[i] {
                        Alignment::Right => padding,
                        Alignment::Center => padding / 2,
                        _ => 0,
                    };
                    out.push_str(&format!(
                        " {}{cell}{} │",
                        " ".repeat(left),
                        " ".repeat(padding - left)
                    ));
                }
                out.push('\n');
            }
            if row_index == 0 {
                out.push_str(&border);
            }
        }
        out.push('\n');
        out
    }

    fn table_images(&self, nodes: &[Node<'_>], out: &mut String) {
        for node in nodes {
            match node {
                Node::Container(Tag::Image { dest_url, .. }, children) => {
                    let image = crate::images::render(
                        &self.base.join(dest_url.as_ref()),
                        &plain_inline(children),
                        self.protocol,
                        self.images,
                    );
                    if image.starts_with('\x1b') {
                        out.push_str(&image);
                    }
                }
                Node::Container(_, children) => self.table_images(children, out),
                _ => {}
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn link_targets_reject_controls_and_unsafe_schemes() {
        let base = Path::new("docs");
        assert!(link_target("https://example.com/\x1b]52", base).is_none());
        assert!(link_target("javascript:alert(1)", base).is_none());
        assert!(link_target("#fragment", base).is_none());
        let relative = link_target("a file.md", base).unwrap();
        assert!(relative.contains("docs/a%20file.md"));
        let relative = link_target("a%20file.md", base).unwrap();
        assert!(relative.starts_with("file://"));
        assert!(relative.contains("docs/a%20file.md"));
    }
}

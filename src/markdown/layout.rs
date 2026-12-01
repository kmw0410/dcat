use super::{heading_style, parser::Node};
use pulldown_cmark::{Alignment, CodeBlockKind, Event, HeadingLevel, Tag};
use std::path::Path;
use unicode_width::UnicodeWidthStr;

pub struct Renderer<'a> {
    pub color: bool,
    pub width: usize,
    pub base: &'a Path,
    pub protocol: crate::config::Protocol,
    pub images: bool,
}
impl Renderer<'_> {
    fn inline(&self, nodes: &[Node<'_>]) -> String {
        let mut out = String::new();
        for node in nodes {
            match node {
                Node::Leaf(Event::Text(t) | Event::Html(t) | Event::InlineHtml(t)) => {
                    out.push_str(t)
                }
                Node::Leaf(Event::Code(t)) => out.push_str(&self.styled(t, "\x1b[33m")),
                Node::Leaf(Event::SoftBreak) => out.push(' '),
                Node::Leaf(Event::HardBreak) => out.push('\n'),
                Node::Leaf(Event::TaskListMarker(done)) => {
                    out.push_str(if *done { "☑ " } else { "☐ " })
                }
                Node::Container(tag, children) => {
                    let text = self.inline(children);
                    match tag {
                        Tag::Strong => out.push_str(&self.styled(&text, "\x1b[1m")),
                        Tag::Emphasis => out.push_str(&self.styled(&text, "\x1b[3m")),
                        Tag::Link { dest_url, .. } => {
                            if text == dest_url.as_ref() {
                                out.push_str(&self.styled(&text, "\x1b[4;34m"));
                            } else {
                                out.push_str(&format!(
                                    "{} ({dest_url})",
                                    self.styled(&text, "\x1b[4;34m")
                                ));
                            }
                        }
                        Tag::Strikethrough => out.push_str(&self.styled(&text, "\x1b[9m")),
                        Tag::Image { dest_url, .. } => out.push_str(&crate::images::render(
                            &self.base.join(dest_url.as_ref()),
                            &text,
                            self.protocol,
                            self.images,
                        )),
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
        if text.contains("\x1b_G") || text.contains("\x1bP") || text.contains("\x1b]") {
            return format!("{prefix}{text}\n");
        }
        text.split('\n')
            .map(|line| {
                textwrap::wrap(line, self.width.saturating_sub(prefix.width()).max(1))
                    .iter()
                    .map(|part| format!("{prefix}{part}\n"))
                    .collect::<String>()
            })
            .collect()
    }
    pub fn blocks(&self, nodes: &[Node<'_>], prefix: &str) -> String {
        let mut out = String::new();
        let mut inline = Vec::new();
        for node in nodes {
            let block = matches!(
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
            );
            if !block {
                inline.push(node.clone());
                continue;
            }
            if !inline.is_empty() {
                out.push_str(&self.paragraph(&self.inline(&inline), prefix));
                inline.clear();
            }
            match node {
                Node::Container(Tag::Paragraph, children) => {
                    out.push_str(&self.paragraph(&self.inline(children), prefix));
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
                    let text = self.inline(children);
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
        let rows: Vec<Vec<String>> = nodes
            .iter()
            .filter_map(|n| {
                if let Node::Container(_, cells) = n {
                    Some(
                        cells
                            .iter()
                            .filter_map(|c| {
                                if let Node::Container(Tag::TableCell, content) = c {
                                    Some(self.inline(content))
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
            return rows
                .iter()
                .map(|row| {
                    row.iter()
                        .map(|cell| self.paragraph(cell, prefix))
                        .collect::<String>()
                        + "\n"
                })
                .collect();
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
        let mut out = String::new();
        for (row_index, row) in rows.iter().enumerate() {
            let wrapped: Vec<Vec<String>> = (0..count)
                .map(|i| {
                    textwrap::wrap(row.get(i).map(String::as_str).unwrap_or(""), widths[i])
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
}

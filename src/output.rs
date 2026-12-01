use std::{borrow::Cow, path::Path};
use unicode_width::UnicodeWidthChar;

pub fn safe_text(text: &str) -> Cow<'_, str> {
    if !text.chars().any(char::is_control) {
        return Cow::Borrowed(text);
    }
    Cow::Owned(
        text.chars()
            .map(|c| if c.is_control() { '�' } else { c })
            .collect(),
    )
}

pub fn safe_code(text: &str) -> Cow<'_, str> {
    if !text
        .chars()
        .any(|c| c.is_control() && c != '\n' && c != '\t')
    {
        return Cow::Borrowed(text);
    }
    Cow::Owned(
        text.chars()
            .map(|c| {
                if c.is_control() && c != '\n' && c != '\t' {
                    '�'
                } else {
                    c
                }
            })
            .collect(),
    )
}

// SGR sequences occupy no cells; wrap by terminal cells rather than bytes.
fn wrap_source(line: &str, width: usize) -> Vec<String> {
    let mut lines = vec![String::new()];
    let mut cells = 0;
    let mut chars = line.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\x1b' && chars.peek() == Some(&'[') {
            let current = lines.last_mut().unwrap();
            current.push(c);
            current.push(chars.next().unwrap());
            for part in chars.by_ref() {
                current.push(part);
                if ('@'..='~').contains(&part) {
                    break;
                }
            }
            continue;
        }
        let token = if c == '\t' {
            " ".repeat(4 - cells % 4)
        } else {
            c.to_string()
        };
        for ch in token.chars() {
            let size = ch.width().unwrap_or(0);
            if cells > 0 && cells + size > width {
                lines.push(String::new());
                cells = 0;
            }
            lines.last_mut().unwrap().push(ch);
            cells += size;
        }
    }
    lines
}

#[cfg(test)]
pub fn source(
    text: &str,
    line_count: usize,
    path: &Path,
    color: bool,
    display: &crate::config::Display,
    width: usize,
) -> String {
    if !display.line_numbers && !display.file_name {
        return text.to_owned();
    }
    let label: String = path
        .to_string_lossy()
        .chars()
        .map(|c| if c.is_control() { '�' } else { c })
        .collect();
    let digits = line_count.max(1).to_string().len().max(3);
    let dim = if color { "\x1b[2m" } else { "" };
    let reset = if color { "\x1b[0m" } else { "" };
    let mut out = String::new();
    if display.file_name {
        if display.line_numbers {
            out.push_str(&format!(
                "{dim}{:digits$} │ {label}\n{}┼{}{reset}\n",
                "",
                "─".repeat(digits + 1),
                "─".repeat(width.saturating_sub(digits + 2))
            ));
        } else {
            out.push_str(&format!("{dim}{label}\n{}{reset}\n", "─".repeat(width)));
        }
    }
    // The trailing ANSI reset is not a source line.
    let body = if color {
        text.strip_suffix("\x1b[0m").unwrap_or(text)
    } else {
        text
    };
    for (index, line) in body.split_inclusive('\n').enumerate() {
        if display.line_numbers {
            let content_width = width.saturating_sub(digits + 3).max(1);
            let line = line.strip_suffix('\n').unwrap_or(line);
            for (part, content) in wrap_source(line.trim_end_matches('\r'), content_width)
                .iter()
                .enumerate()
            {
                // Avoid SGR resets here so a wrapped highlighted span keeps its style.
                let number = if part == 0 {
                    (index + 1).to_string()
                } else {
                    String::new()
                };
                out.push_str(&format!("{number:>digits$} │ {content}\n"));
            }
        } else {
            out.push_str(line);
        }
    }
    out.push_str(reset);
    if !out.ends_with('\n') {
        out.push('\n');
    }
    out
}
pub fn header(
    path: &Path,
    digits: usize,
    width: usize,
    display: &crate::config::Display,
    color: bool,
) -> String {
    if !display.file_name {
        return String::new();
    }
    let label: String = path
        .to_string_lossy()
        .chars()
        .map(|c| if c.is_control() { '�' } else { c })
        .collect();
    let dim = if color { "\x1b[2m" } else { "" };
    let reset = if color { "\x1b[0m" } else { "" };
    if display.line_numbers {
        format!(
            "{dim}{:digits$} │ {label}\n{}┼{}{reset}\n",
            "",
            "─".repeat(digits + 1),
            "─".repeat(width.saturating_sub(digits + 2))
        )
    } else {
        format!("{dim}{label}\n{}{reset}\n", "─".repeat(width))
    }
}
pub fn document_header(path: &Path, color: bool, width: usize) -> String {
    let label: String = path
        .to_string_lossy()
        .chars()
        .map(|c| if c.is_control() { '�' } else { c })
        .collect();
    let dim = if color { "\x1b[2m" } else { "" };
    let reset = if color { "\x1b[0m" } else { "" };
    format!("{dim}{label}\n{}{reset}\n", "─".repeat(width))
}
pub fn numbered_line(
    line: &str,
    number: usize,
    digits: usize,
    width: usize,
    color: bool,
) -> String {
    let content_width = width.saturating_sub(digits + 3).max(1);
    let line = line
        .strip_suffix("\n\x1b[0m")
        .or_else(|| line.strip_suffix('\n'))
        .unwrap_or(line);
    let mut out = String::new();
    let mut active_style = ActiveStyle::default();
    for (part, content) in wrap_source(line.trim_end_matches('\r'), content_width)
        .iter()
        .enumerate()
    {
        let number = if part == 0 {
            number.to_string()
        } else {
            String::new()
        };
        if color {
            out.push_str("\x1b[2m");
        }
        out.push_str(&format!("{number:>digits$} │ "));
        if color {
            out.push_str("\x1b[0m");
            active_style.write_to(&mut out);
        }
        out.push_str(content);
        if color {
            active_style.update(content);
        }
        if color {
            out.push_str("\x1b[0m");
        }
        out.push('\n');
    }
    out
}

#[derive(Default)]
struct ActiveStyle {
    other: Vec<String>,
    foreground: String,
    background: String,
}
impl ActiveStyle {
    fn write_to(&self, out: &mut String) {
        for style in &self.other {
            out.push_str(style);
        }
        out.push_str(&self.foreground);
        out.push_str(&self.background);
    }
    fn update(&mut self, text: &str) {
        let bytes = text.as_bytes();
        let mut index = 0;
        while index + 2 < bytes.len() {
            if bytes[index] == 0x1b && bytes[index + 1] == b'[' {
                if let Some(end) = bytes[index + 2..]
                    .iter()
                    .position(|b| (b'@'..=b'~').contains(b))
                {
                    let end = index + 2 + end;
                    if bytes[end] == b'm' {
                        let params = &text[index + 2..end];
                        let values: Vec<_> = params
                            .split(';')
                            .filter_map(|n| n.parse::<u16>().ok())
                            .collect();
                        if params.is_empty() || values.first() == Some(&0) {
                            *self = Self::default();
                        }
                        let sequence = &text[index..=end];
                        let code = values.first().copied().unwrap_or(0);
                        let fg = code == 38
                            || code == 39
                            || (30..=37).contains(&code)
                            || (90..=97).contains(&code);
                        let bg = code == 48
                            || code == 49
                            || (40..=47).contains(&code)
                            || (100..=107).contains(&code);
                        if fg {
                            self.foreground.clear();
                            self.foreground.push_str(sequence);
                        }
                        if bg {
                            self.background.clear();
                            self.background.push_str(sequence);
                        }
                        if !fg && !bg && !params.is_empty() && params != "0" {
                            if let Some(position) = self.other.iter().position(|s| s == sequence) {
                                self.other.remove(position);
                            }
                            if self.other.len() == 8 {
                                self.other.remove(0);
                            }
                            self.other.push(sequence.to_owned());
                        }
                    }
                    index = end + 1;
                    continue;
                }
            }
            index += 1;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rendered_text_replaces_terminal_controls() {
        assert_eq!(safe_text("a\x1b]52;c;data\x07\rb"), "a�]52;c;data��b");
        assert_eq!(safe_text("\tcode\n"), "�code�");
        assert_eq!(safe_code("\tcode\n"), "\tcode\n");
    }
    #[test]
    fn wrapped_lines_keep_the_gutter() {
        let display = crate::config::Display {
            line_numbers: true,
            file_name: false,
        };
        assert_eq!(
            source(
                "abcdefghij\nnext",
                2,
                Path::new("test"),
                false,
                &display,
                12
            ),
            "  1 │ abcdef\n    │ ghij\n  2 │ next\n"
        );
    }
    #[test]
    fn wrapping_counts_wide_characters_and_ignores_ansi() {
        assert_eq!(
            wrap_source("\x1b[31m가나다\x1b[0m", 4),
            vec!["\x1b[31m가나", "다\x1b[0m"]
        );
        assert_eq!(wrap_source("a\tb", 4), vec!["a   ", "b"]);
    }
    #[test]
    fn wrapped_highlight_keeps_color_after_gutter() {
        let result = numbered_line("\x1b[1m\x1b[31mabcdef\x1b[0m\n", 1, 3, 10, true);
        assert!(result.contains("\x1b[0m\x1b[1m\x1b[31mef"), "{result:?}");
        assert!(result.ends_with("\x1b[0m\n"));
        let reset = numbered_line("\x1b[31mab\x1b[0mcd\n", 1, 3, 8, true);
        assert!(reset.contains("\x1b[0mcd"));
        let rgb = numbered_line(
            "\x1b[38;2;30;100;0m\x1b[48;2;40;50;60mabcdef\n",
            1,
            3,
            10,
            true,
        );
        assert!(rgb.contains("\x1b[0m\x1b[38;2;30;100;0m\x1b[48;2;40;50;60mef"));
        let repeated = "\x1b[38;2;255;0;0mx".repeat(500);
        let wrapped = numbered_line(&repeated, 1, 3, 8, true);
        assert!(wrapped.len() < repeated.len() * 6);
    }
    #[test]
    fn independent_display_options() {
        let mut display = crate::config::Display {
            line_numbers: false,
            file_name: false,
        };
        assert_eq!(
            source("abc", 1, Path::new("test"), false, &display, 12),
            "abc"
        );
        display.line_numbers = true;
        assert_eq!(
            source("abc", 1, Path::new("test"), false, &display, 12),
            "  1 │ abc\n"
        );
        display.line_numbers = false;
        display.file_name = true;
        let result = source("abc", 1, Path::new("test"), false, &display, 12);
        assert!(result.starts_with("test\n"));
        assert!(!result.contains('│'));
    }
    #[test]
    fn numbers_blank_lines_and_final_line() {
        assert_eq!(
            source(
                "a\n\nb",
                3,
                Path::new("file.rs"),
                false,
                &Default::default(),
                12
            ),
            "    │ file.rs\n────┼───────\n  1 │ a\n  2 │ \n  3 │ b\n"
        );
    }
    #[test]
    fn aligns_double_digit_numbers() {
        let result = source(
            &"x\n".repeat(10),
            10,
            Path::new("test"),
            false,
            &Default::default(),
            80,
        );
        assert!(result.contains(" 1 │ x\n"));
        assert!(result.contains("10 │ x\n"));
    }
    #[test]
    fn reset_is_not_an_extra_line() {
        let result = source(
            "a\n\x1b[0m",
            1,
            Path::new("test"),
            true,
            &Default::default(),
            80,
        );
        assert!(!result.contains("2 │"));
    }
}

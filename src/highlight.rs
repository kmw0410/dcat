use std::sync::OnceLock;
use syntect::{
    easy::HighlightLines,
    highlighting::ThemeSet,
    parsing::SyntaxSet,
    util::{as_24_bit_terminal_escaped, LinesWithEndings},
};
pub fn syntax_set() -> &'static SyntaxSet {
    static SYNTAX: OnceLock<SyntaxSet> = OnceLock::new();
    SYNTAX.get_or_init(two_face::syntax::extra_newlines)
}
pub fn list_languages() -> String {
    let mut entries: Vec<_> = syntax_set()
        .syntaxes()
        .iter()
        .map(|syntax| format!("{}: {}", syntax.name, syntax.file_extensions.join(", ")))
        .collect();
    entries.sort_unstable();
    entries.join("\n") + "\n"
}
pub fn validate(language: &str) -> Result<(), String> {
    if language.eq_ignore_ascii_case("plain")
        || language.eq_ignore_ascii_case("text")
        || language.eq_ignore_ascii_case("mkd")
        || syntax_set().find_syntax_by_token(language).is_some()
    {
        Ok(())
    } else {
        Err(format!(
            "unknown language '{language}'; run dcat --list-languages to see supported names"
        ))
    }
}
pub struct Streaming {
    highlighter: HighlightLines<'static>,
    color: bool,
}
impl Streaming {
    pub fn new(language: &str, color: bool) -> Self {
        let set = syntax_set();
        static THEMES: OnceLock<ThemeSet> = OnceLock::new();
        let themes = THEMES.get_or_init(ThemeSet::load_defaults);
        let language = if language.eq_ignore_ascii_case("mkd") {
            "Markdown"
        } else {
            language
        };
        let syntax = set
            .find_syntax_by_token(language)
            .unwrap_or_else(|| set.find_syntax_plain_text());
        Self {
            highlighter: HighlightLines::new(syntax, &themes.themes["base16-ocean.dark"]),
            color,
        }
    }
    pub fn line(&mut self, line: &str) -> String {
        if !self.color {
            return line.to_owned();
        }
        match self.highlighter.highlight_line(line, syntax_set()) {
            Ok(ranges) => format!("{}\x1b[0m", as_24_bit_terminal_escaped(&ranges, false)),
            Err(_) => line.to_owned(),
        }
    }
}
pub fn render(source: &str, language: &str, color: bool) -> String {
    if !color {
        return source.to_owned();
    }
    static THEMES: OnceLock<ThemeSet> = OnceLock::new();
    let set = syntax_set();
    let themes = THEMES.get_or_init(ThemeSet::load_defaults);
    let syntax = set
        .find_syntax_by_token(language)
        .or_else(|| set.find_syntax_by_first_line(source.lines().next().unwrap_or("")))
        .unwrap_or_else(|| set.find_syntax_plain_text());
    let mut highlighter = HighlightLines::new(syntax, &themes.themes["base16-ocean.dark"]);
    let mut result = String::new();
    for line in LinesWithEndings::from(source) {
        match highlighter.highlight_line(line, set) {
            Ok(ranges) => result.push_str(&as_24_bit_terminal_escaped(&ranges, false)),
            Err(_) => result.push_str(line),
        }
    }
    result.push_str("\x1b[0m");
    result
}

#[cfg(test)]
mod tests {
    #[test]
    fn bundled_languages_include_requested_syntaxes() {
        let set = two_face::syntax::extra_newlines();
        for language in ["toml", "ts", "tsx", "nix", "Dockerfile"] {
            assert!(set.find_syntax_by_token(language).is_some(), "{language}");
        }
    }
}

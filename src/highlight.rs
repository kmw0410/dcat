use std::sync::OnceLock;
use syntect::{
    easy::HighlightLines,
    highlighting::ThemeSet,
    parsing::SyntaxSet,
    util::{as_24_bit_terminal_escaped, LinesWithEndings},
};
pub fn render(source: &str, language: &str, color: bool) -> String {
    if !color {
        return source.to_owned();
    }
    static SYNTAX: OnceLock<SyntaxSet> = OnceLock::new();
    static THEMES: OnceLock<ThemeSet> = OnceLock::new();
    let set = SYNTAX.get_or_init(two_face::syntax::extra_newlines);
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

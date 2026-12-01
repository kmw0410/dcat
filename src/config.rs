use serde::{Deserialize, Serialize};
use std::path::PathBuf;
#[derive(Debug, Default, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Config {
    pub rendering: Rendering,
    pub display: Display,
}
#[derive(Debug, Clone, Copy, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Display {
    pub line_numbers: bool,
    pub file_name: bool,
}
impl Default for Display {
    fn default() -> Self {
        Self {
            line_numbers: true,
            file_name: true,
        }
    }
}
#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Rendering {
    pub enabled: bool,
    pub image_protocol: Protocol,
}
#[derive(Debug, Clone, Copy, Deserialize, Serialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum Protocol {
    Auto,
    Kitty,
    Sixel,
    Iterm2,
    None,
}
impl Default for Rendering {
    fn default() -> Self {
        Self {
            enabled: true,
            image_protocol: Protocol::Auto,
        }
    }
}
impl Config {
    pub fn path() -> Result<PathBuf, Box<dyn std::error::Error>> {
        let base = std::env::var_os("XDG_CONFIG_HOME")
            .filter(|s| !s.is_empty())
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|p| PathBuf::from(p).join(".config")))
            .ok_or("cannot locate configuration: set HOME or XDG_CONFIG_HOME")?;
        if !base.is_absolute() {
            return Err("configuration directory must be absolute".into());
        }
        Ok(base.join("dcat/config.toml"))
    }
    pub fn load() -> Result<Self, Box<dyn std::error::Error>> {
        let path = Self::path()?;
        match std::fs::read_to_string(&path) {
            Ok(s) => toml::from_str(&s).map_err(|e: toml::de::Error| {
                let offset = e.span().map(|span| span.start).unwrap_or(0).min(s.len());
                let prefix = &s[..offset];
                let line = prefix.bytes().filter(|b| *b == b'\n').count() + 1;
                let column = prefix.rsplit('\n').next().unwrap_or("").chars().count() + 1;
                format!(
                    "invalid configuration {}:{line}:{column}\n{}",
                    path.display(),
                    e.message()
                )
                .into()
            }),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Self::default()),
            Err(e) => Err(format!("{}: {e}", path.display()).into()),
        }
    }
    pub fn save(&self) -> Result<(), Box<dyn std::error::Error>> {
        let path = Self::path()?;
        std::fs::create_dir_all(path.parent().ok_or("invalid config path")?)?;
        let temp = path.with_extension(format!("{}.tmp", std::process::id()));
        std::fs::write(&temp, toml::to_string_pretty(self)?)?;
        std::fs::rename(temp, path)?;
        Ok(())
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn defaults_and_roundtrip() {
        let c = Config::default();
        assert!(c.rendering.enabled);
        let s = toml::to_string(&c).unwrap();
        let d: Config = toml::from_str(&s).unwrap();
        assert_eq!(d.rendering.image_protocol, Protocol::Auto);
    }
    #[test]
    fn invalid_protocol() {
        assert!(toml::from_str::<Config>("[rendering]\nimage_protocol='bad'").is_err());
    }
    #[test]
    fn missing_fields_are_rejected() {
        for source in [
            "",
            "[rendering]",
            "[rendering]\nenabled = true",
            "[rendering]\nimage_protocol = 'auto'",
        ] {
            assert!(toml::from_str::<Config>(source).is_err(), "{source}");
        }
    }
    #[test]
    fn unknown_fields_and_wrong_types_are_rejected() {
        for source in [
            "[rendering]\nenabled = true\nimage_protcol = 'auto'",
            "[rendering]\nenabled = true\nimage_protocol = 'auto'\ntheme = 'dark'",
            "[rendering]\nenabled = 'true'\nimage_protocol = 'auto'",
            "theme = 'dark'\n[rendering]\nenabled = true\nimage_protocol = 'auto'",
        ] {
            assert!(toml::from_str::<Config>(source).is_err(), "{source}");
        }
    }
}

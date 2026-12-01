use crate::config::Protocol;
use base64::{engine::general_purpose::STANDARD, Engine};
use std::{io::Cursor, path::Path};
mod probe;
pub fn select(protocol: Protocol, terminal: bool) -> Protocol {
    let env = TerminalEnv::current();
    select_with_env(protocol, terminal, &env)
}

#[derive(Default)]
struct TerminalEnv {
    term: String,
    program: String,
    kitty_window: bool,
    iterm_session: bool,
    multiplexer: bool,
}

impl TerminalEnv {
    fn current() -> Self {
        Self {
            term: std::env::var("TERM").unwrap_or_default(),
            program: std::env::var("TERM_PROGRAM").unwrap_or_default(),
            kitty_window: std::env::var_os("KITTY_WINDOW_ID").is_some(),
            iterm_session: std::env::var_os("ITERM_SESSION_ID").is_some(),
            multiplexer: std::env::var_os("TMUX").is_some() || std::env::var_os("STY").is_some(),
        }
    }

    fn detected(&self) -> Protocol {
        // A multiplexer may not forward graphics escapes to its host terminal.
        if self.multiplexer || self.term.starts_with("screen") || self.term.starts_with("tmux") {
            Protocol::None
        } else if self.kitty_window || self.term.contains("kitty") {
            Protocol::Kitty
        } else if self.program == "iTerm.app" || self.iterm_session {
            Protocol::Iterm2
        } else if self.term.contains("sixel") {
            Protocol::Sixel
        } else {
            Protocol::None
        }
    }
}

fn select_with_env(protocol: Protocol, terminal: bool, env: &TerminalEnv) -> Protocol {
    if !terminal || protocol == Protocol::None || env.term == "dumb" {
        return Protocol::None;
    }
    let detected = env.detected();
    match protocol {
        // Kitty is a candidate on unknown terminals. The graphics query at image
        // output time confirms support before any image escape is emitted.
        Protocol::Auto if matches!(detected, Protocol::Iterm2 | Protocol::Sixel) => detected,
        Protocol::Auto | Protocol::Kitty => Protocol::Kitty,
        requested if requested == detected => requested,
        _ => Protocol::None,
    }
}

pub fn render(path: &Path, alt: &str, protocol: Protocol, enabled: bool) -> String {
    render_with_probe(path, alt, protocol, enabled, true)
}

fn render_with_probe(
    path: &Path,
    alt: &str,
    protocol: Protocol,
    enabled: bool,
    verify_kitty: bool,
) -> String {
    let fallback = || {
        format!(
            "[Image: {} ({})]",
            crate::output::safe_text(alt),
            crate::output::safe_text(&path.to_string_lossy())
        )
    };
    if !enabled || protocol == Protocol::None {
        return fallback();
    }
    let Ok(img) = image::open(path) else {
        return fallback();
    };
    if verify_kitty && protocol == Protocol::Kitty && !probe::supports_kitty() {
        return fallback();
    }
    let (max_width, max_height) = image_bounds();
    let img = img.thumbnail(max_width, max_height);
    if protocol == Protocol::Sixel {
        let rgb = img.to_rgb8();
        let mut s = format!("\x1bPq\"1;1;{};{}", rgb.width(), rgb.height());
        for index in 0..216u32 {
            s.push_str(&format!(
                "#{index};2;{};{};{}",
                (index / 36) * 20,
                ((index / 6) % 6) * 20,
                (index % 6) * 20
            ));
        }
        for y in (0..rgb.height()).step_by(6) {
            for c in 0..216u32 {
                s.push_str(&format!("#{c}"));
                for x in 0..rgb.width() {
                    let mut bits = 0u8;
                    for dy in 0..6 {
                        if y + dy < rgb.height() {
                            let p = rgb.get_pixel(x, y + dy);
                            let index = u32::from(p[0]) / 51 * 36
                                + u32::from(p[1]) / 51 * 6
                                + u32::from(p[2]) / 51;
                            if index == c {
                                bits |= 1 << dy;
                            }
                        }
                    }
                    s.push(char::from(63 + bits));
                }
                s.push('$');
            }
            s.push('-');
        }
        s.push_str("\x1b\\\n");
        return s;
    }
    let mut png = Cursor::new(Vec::new());
    if img.write_to(&mut png, image::ImageFormat::Png).is_err() {
        return fallback();
    }
    let data = STANDARD.encode(png.into_inner());
    match protocol {
        Protocol::Kitty => {
            let mut s = String::new();
            let chunks: Vec<_> = data.as_bytes().chunks(4096).collect();
            for (i, chunk) in chunks.iter().enumerate() {
                s.push_str(&format!(
                    "\x1b_G{}m={};{}\x1b\\",
                    if i == 0 { "a=T,f=100,q=2," } else { "" },
                    u8::from(i + 1 < chunks.len()),
                    std::str::from_utf8(chunk).unwrap_or("")
                ));
            }
            s.push('\n');
            s
        }
        Protocol::Iterm2 => format!(
            "\x1b]1337;File=inline=1;width=auto;height=auto;preserveAspectRatio=1:{data}\x07\n"
        ),
        _ => fallback(),
    }
}

fn image_bounds() -> (u32, u32) {
    if let Ok(size) = crossterm::terminal::window_size() {
        return bounds(size.columns, size.rows, size.width, size.height);
    }
    let (columns, rows) = crossterm::terminal::size().unwrap_or((80, 24));
    bounds(columns, rows, 0, 0)
}

fn bounds(columns: u16, rows: u16, pixel_width: u16, pixel_height: u16) -> (u32, u32) {
    let width = if pixel_width > 0 {
        u32::from(pixel_width)
    } else {
        u32::from(columns.max(1)) * 8
    };
    let height = if pixel_height > 0 {
        u32::from(pixel_height)
    } else {
        u32::from(rows.max(1)) * 16
    };
    (
        width.saturating_sub(16).clamp(1, 4096),
        height.saturating_sub(32).clamp(1, 4096),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn image_size_tracks_terminal_and_handles_missing_pixels() {
        assert_eq!(bounds(80, 24, 800, 480), (784, 448));
        assert_eq!(bounds(40, 10, 0, 0), (304, 128));
        assert_eq!(bounds(0, 0, 0, 0), (1, 1));
    }
    #[test]
    fn redirected_output_disables_protocols() {
        for p in [
            Protocol::Auto,
            Protocol::Kitty,
            Protocol::Sixel,
            Protocol::Iterm2,
            Protocol::None,
        ] {
            assert_eq!(select(p, false), Protocol::None);
        }
    }
    #[test]
    fn kitty_is_probed_and_other_protocols_require_matching_environment() {
        for (env, expected) in [
            (
                TerminalEnv {
                    term: "xterm-kitty".into(),
                    ..Default::default()
                },
                Protocol::Kitty,
            ),
            (
                TerminalEnv {
                    program: "iTerm.app".into(),
                    ..Default::default()
                },
                Protocol::Iterm2,
            ),
            (
                TerminalEnv {
                    term: "xterm-sixel".into(),
                    ..Default::default()
                },
                Protocol::Sixel,
            ),
            (TerminalEnv::default(), Protocol::Kitty),
            (
                TerminalEnv {
                    term: "tmux-256color".into(),
                    kitty_window: true,
                    ..Default::default()
                },
                Protocol::Kitty,
            ),
        ] {
            assert_eq!(select_with_env(Protocol::Auto, true, &env), expected);
            for protocol in [Protocol::Kitty, Protocol::Sixel, Protocol::Iterm2] {
                let selected = select_with_env(protocol, true, &env);
                assert_eq!(
                    selected,
                    if protocol == Protocol::Kitty || protocol == env.detected() {
                        protocol
                    } else {
                        Protocol::None
                    }
                );
            }
        }
        let dumb = TerminalEnv {
            term: "dumb".into(),
            ..Default::default()
        };
        assert_eq!(select_with_env(Protocol::Auto, true, &dumb), Protocol::None);
        assert_eq!(
            select_with_env(Protocol::Kitty, true, &dumb),
            Protocol::None
        );
    }
    #[test]
    fn missing_image_falls_back() {
        let s = render(
            Path::new("/nonexistent.png"),
            "diagram",
            Protocol::Kitty,
            true,
        );
        assert!(s.contains("diagram"));
        assert!(!s.contains('\x1b'));
        let unsafe_path = Path::new("/missing-\x1b]52.png");
        let fallback = render(unsafe_path, "alt\x1b]52", Protocol::None, true);
        assert!(!fallback.contains('\x1b'));
        assert!(fallback.contains('�'));
    }
    #[test]
    fn image_backends_emit_expected_protocols() {
        let path =
            std::env::temp_dir().join(format!("dcat-image-protocol-{}.png", std::process::id()));
        image::RgbImage::from_pixel(2, 2, image::Rgb([255, 0, 0]))
            .save(&path)
            .unwrap();
        let kitty = render_with_probe(&path, "sample", Protocol::Kitty, true, false);
        let sixel = render(&path, "sample", Protocol::Sixel, true);
        let iterm = render(&path, "sample", Protocol::Iterm2, true);
        let none = render(&path, "sample", Protocol::None, true);
        std::fs::remove_file(path).unwrap();
        assert!(kitty.starts_with("\x1b_Ga=T,f=100,q=2,"));
        assert!(sixel.starts_with("\x1bPq"));
        assert!(iterm.starts_with("\x1b]1337;File=inline=1;"));
        assert!(none.starts_with("[Image: sample"));
        assert!(!none.contains('\x1b'));
    }
}

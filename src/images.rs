use crate::config::Protocol;
use base64::{engine::general_purpose::STANDARD, Engine};
use std::{io::Cursor, path::Path};
pub fn select(protocol: Protocol, terminal: bool) -> Protocol {
    if !terminal {
        return Protocol::None;
    }
    if protocol != Protocol::Auto {
        return protocol;
    }
    let term = std::env::var("TERM").unwrap_or_default();
    let program = std::env::var("TERM_PROGRAM").unwrap_or_default();
    if std::env::var_os("KITTY_WINDOW_ID").is_some() || term.contains("kitty") {
        Protocol::Kitty
    } else if program == "iTerm.app" || std::env::var_os("ITERM_SESSION_ID").is_some() {
        Protocol::Iterm2
    } else if term.contains("sixel") {
        Protocol::Sixel
    } else {
        Protocol::None
    }
}

pub fn render(path: &Path, alt: &str, protocol: Protocol, enabled: bool) -> String {
    let fallback = || format!("[Image: {alt} ({})]", path.display());
    if !enabled || protocol == Protocol::None {
        return fallback();
    }
    let Ok(img) = image::open(path) else {
        return fallback();
    };
    let img = img.thumbnail(800, 600);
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

#[cfg(test)]
mod tests {
    use super::*;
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
    fn missing_image_falls_back() {
        let s = render(
            Path::new("/nonexistent.png"),
            "diagram",
            Protocol::Kitty,
            true,
        );
        assert!(s.contains("diagram"));
        assert!(!s.contains('\x1b'));
    }
}

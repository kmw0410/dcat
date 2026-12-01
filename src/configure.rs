use crate::config::{Config, Protocol};
use crossterm::{
    cursor,
    event::{self, Event, KeyCode, KeyEventKind, KeyModifiers},
    execute,
    terminal::{self, ClearType},
};
use std::io::{self, IsTerminal, Write};
struct Restore;
impl Drop for Restore {
    fn drop(&mut self) {
        let _ = terminal::disable_raw_mode();
        let _ = execute!(io::stdout(), cursor::Show);
    }
}
pub fn run(config: &mut Config) -> Result<(), Box<dyn std::error::Error>> {
    if !io::stdin().is_terminal() || !io::stdout().is_terminal() {
        return Err("configure requires an interactive terminal".into());
    }
    terminal::enable_raw_mode()?;
    let _restore = Restore;
    let mut out = io::stdout();
    execute!(out, cursor::Hide)?;
    let mut selected = 0;
    let mut drawn = 0u16;
    let mut status = String::new();
    loop {
        let (columns, rows) = terminal::size()?;
        let width = columns as usize;
        if drawn > 1 {
            execute!(out, cursor::MoveUp((drawn - 1).min(rows.saturating_sub(1))))?;
        }
        execute!(out, cursor::MoveToColumn(0))?;
        let mut lines = vec![
            "dcat configuration".to_owned(),
            String::new(),
            format!(
                "{} Rendering          {}",
                if selected == 0 { ">" } else { " " },
                if config.rendering.enabled {
                    "ON"
                } else {
                    "OFF"
                }
            ),
            format!(
                "{} Image protocol     {:?}",
                if selected == 1 { ">" } else { " " },
                config.rendering.image_protocol
            ),
            format!(
                "{} Line numbers       {}",
                if selected == 2 { ">" } else { " " },
                if config.display.line_numbers {
                    "ON"
                } else {
                    "OFF"
                }
            ),
            format!(
                "{} File name          {}",
                if selected == 3 { ">" } else { " " },
                if config.display.file_name {
                    "ON"
                } else {
                    "OFF"
                }
            ),
            status.clone(),
            "↑/↓ Navigate  ←/→ Change  Enter Select  Esc/q Quit".to_owned(),
        ];
        if rows < 8 {
            let item = lines[2 + selected].clone();
            lines = vec![item];
            if rows > 1 {
                lines.push(status.clone());
            }
            if rows > 2 {
                lines.push("↑/↓ Move ←/→ Change q Quit".into());
            }
        }
        let visible = lines
            .len()
            .max(usize::from(drawn.min(rows)))
            .min(rows.max(1) as usize);
        lines.resize(visible, String::new());
        drawn = visible as u16;
        for (index, line) in lines.into_iter().take(drawn as usize).enumerate() {
            execute!(out, terminal::Clear(ClearType::CurrentLine))?;
            write!(out, "{}", clip(&line, width.saturating_sub(1)))?;
            if index + 1 < drawn as usize {
                write!(out, "\r\n")?;
            }
        }
        out.flush()?;
        match event::read()? {
            Event::Key(k) if k.kind != KeyEventKind::Release => match k.code {
                KeyCode::Esc | KeyCode::Char('q') => break,
                KeyCode::Char('c') if k.modifiers.contains(KeyModifiers::CONTROL) => break,
                KeyCode::Up => selected = (selected + 3) % 4,
                KeyCode::Down => selected = (selected + 1) % 4,
                KeyCode::Left | KeyCode::Right | KeyCode::Enter => {
                    let previous = (
                        config.rendering.enabled,
                        config.rendering.image_protocol,
                        config.display.line_numbers,
                        config.display.file_name,
                    );
                    if selected == 0 {
                        config.rendering.enabled = !config.rendering.enabled;
                    } else if selected == 2 {
                        config.display.line_numbers = !config.display.line_numbers;
                    } else if selected == 3 {
                        config.display.file_name = !config.display.file_name;
                    } else {
                        let values = [
                            Protocol::Auto,
                            Protocol::Kitty,
                            Protocol::Sixel,
                            Protocol::Iterm2,
                            Protocol::None,
                        ];
                        let index = values
                            .iter()
                            .position(|p| *p == config.rendering.image_protocol)
                            .unwrap_or(0);
                        let step = if k.code == KeyCode::Left { 4 } else { 1 };
                        config.rendering.image_protocol = values[(index + step) % 5];
                    }
                    match config.save() {
                        Ok(()) => status = "Saved".into(),
                        Err(error) => {
                            (
                                config.rendering.enabled,
                                config.rendering.image_protocol,
                                config.display.line_numbers,
                                config.display.file_name,
                            ) = previous;
                            status = format!("Save failed: {error}");
                        }
                    }
                }
                _ => {}
            },
            Event::Resize(_, _) => {}
            _ => {}
        }
    }
    write!(out, "\r\n")?;
    Ok(())
}

fn clip(text: &str, width: usize) -> String {
    use unicode_width::UnicodeWidthChar;
    let mut used = 0;
    text.chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .take_while(|c| {
            used += c.width().unwrap_or(0);
            used <= width
        })
        .collect()
}

#[cfg(test)]
mod tests {
    #[test]
    fn clipping_respects_terminal_cells() {
        assert_eq!(super::clip("가나다", 3), "가");
        assert_eq!(super::clip("abc", 0), "");
        assert_eq!(super::clip("a\nb", 3), "a b");
    }
}

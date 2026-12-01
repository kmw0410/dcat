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
    loop {
        let width = terminal::size()?.0 as usize;
        let lines = [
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
            String::new(),
            "↑/↓ Navigate  ←/→ Change  Enter Select  Esc/q Quit".to_owned(),
        ];
        for line in lines {
            execute!(out, terminal::Clear(ClearType::CurrentLine))?;
            write!(
                out,
                "{}\r\n",
                line.chars()
                    .take(width.saturating_sub(1))
                    .collect::<String>()
            )?;
        }
        execute!(out, cursor::MoveUp(8))?;
        out.flush()?;
        match event::read()? {
            Event::Key(k) if k.kind != KeyEventKind::Release => match k.code {
                KeyCode::Esc | KeyCode::Char('q') => break,
                KeyCode::Char('c') if k.modifiers.contains(KeyModifiers::CONTROL) => break,
                KeyCode::Up => selected = (selected + 3) % 4,
                KeyCode::Down => selected = (selected + 1) % 4,
                KeyCode::Left | KeyCode::Right | KeyCode::Enter => {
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
                    config.save()?;
                }
                _ => {}
            },
            Event::Resize(_, _) => {}
            _ => {}
        }
    }
    execute!(out, cursor::MoveDown(8))?;
    Ok(())
}

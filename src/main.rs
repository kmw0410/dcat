mod config;
mod configure;
mod highlight;
mod images;
mod markdown;
mod output;
use clap::Parser;
use std::{
    io::{self, BufRead, IsTerminal, Read, Write},
    path::{Path, PathBuf},
};
const MAX_MARKDOWN_BYTES: u64 = 64 * 1024 * 1024;

#[derive(Parser)]
#[command(
    version,
    about = "Print documents immediately; use configure to edit settings"
)]
struct Cli {
    #[arg(long, conflicts_with = "source")]
    render: bool,
    #[arg(long)]
    source: bool,
    #[arg(long)]
    language: Option<String>,
    #[arg(long)]
    no_color: bool,
    #[arg(long)]
    no_images: bool,
    /// Hide filename headers and line numbers
    #[arg(long)]
    plain: bool,
    /// List supported syntax names and extensions
    #[arg(long)]
    list_languages: bool,
    files: Vec<PathBuf>,
}
fn run() -> Result<(), Box<dyn std::error::Error>> {
    let args = Cli::parse();
    if args.list_languages {
        print!("{}", highlight::list_languages());
        return Ok(());
    }
    let mut config = config::Config::load()?;
    if args.files == [PathBuf::from("configure")] {
        return configure::run(&mut config);
    }
    if let Some(language) = args.language.as_deref() {
        highlight::validate(language)?;
    }
    let terminal = io::stdout().is_terminal();
    let color = terminal && !args.no_color && std::env::var_os("NO_COLOR").is_none();
    let rendering = args.render || (!args.source && config.rendering.enabled);
    let protocol = images::select(config.rendering.image_protocol, terminal);
    let width = crossterm::terminal::size()
        .ok()
        .filter(|s| s.0 > 0)
        .map(|s| usize::from(s.0))
        .unwrap_or(80);
    let render_markdown =
        |data: &[u8], path: &Path, out: &mut dyn Write| -> Result<(), Box<dyn std::error::Error>> {
            if image::guess_format(data).is_ok() {
                return Err(format!(
            "{}: direct image viewing is unsupported; images in Markdown documents are supported",
                path.display()
            )
                .into());
            }
            let text = std::str::from_utf8(data).map_err(|_| {
                format!(
                    "{}: unsupported file type: expected UTF-8 text",
                    path.display()
                )
            })?;
            markdown::render_to(
                text,
                color,
                width,
                path.parent().unwrap_or(Path::new(".")),
                protocol,
                !args.no_images,
                out,
            )?;
            Ok(())
        };
    let mut out = io::stdout().lock();
    if args.files.is_empty() {
        if io::stdin().is_terminal() {
            return Err("provide a file or pipe text into dcat".into());
        }
        let path = Path::new("stdin");
        let language = language(path, args.language.as_deref());
        if rendering && is_markdown(language) {
            let data = read_markdown(io::stdin().lock(), path)?;
            render_markdown(&data, path, &mut out)?;
        } else {
            stream_source(
                io::stdin().lock(),
                &mut out,
                path,
                language,
                SourceView {
                    display_enabled: terminal && !args.plain,
                    color,
                    display: &config.display,
                    width,
                },
            )?;
        }
    } else {
        for (index, path) in args.files.iter().enumerate() {
            if is_image_path(path) {
                return Err(format!("{}: direct image viewing is unsupported; images in Markdown documents are supported", path.display()).into());
            }
            let label = if path == Path::new("-") {
                Path::new("stdin")
            } else {
                path.as_path()
            };
            let language = language(label, args.language.as_deref());
            if index > 0 && terminal && !args.plain {
                out.write_all(b"\n")?;
            }
            if rendering && is_markdown(language) {
                let data = if path == Path::new("-") {
                    read_markdown(io::stdin().lock(), label)?
                } else {
                    let file = std::fs::File::open(path)
                        .map_err(|e| format!("{}: {e}", path.display()))?;
                    read_markdown(file, label)?
                };
                if args.files.len() > 1 && terminal && !args.plain {
                    out.write_all(output::document_header(label, color, width).as_bytes())?;
                }
                render_markdown(&data, label, &mut out)?;
            } else if path == Path::new("-") {
                let mut display = config.display;
                display.file_name |= args.files.len() > 1;
                stream_source(
                    io::stdin().lock(),
                    &mut out,
                    label,
                    language,
                    SourceView {
                        display_enabled: terminal && !args.plain,
                        color,
                        display: &display,
                        width,
                    },
                )?;
            } else {
                let file =
                    std::fs::File::open(path).map_err(|e| format!("{}: {e}", path.display()))?;
                let mut display = config.display;
                display.file_name |= args.files.len() > 1;
                stream_source(
                    io::BufReader::new(file),
                    &mut out,
                    label,
                    language,
                    SourceView {
                        display_enabled: terminal && !args.plain,
                        color,
                        display: &display,
                        width,
                    },
                )?;
            }
        }
    }
    Ok(())
}
fn language<'a>(path: &'a Path, explicit: Option<&'a str>) -> &'a str {
    if let Some(language) = explicit {
        return language;
    }
    let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
    if name == "Dockerfile" || name.starts_with("Dockerfile.") || name == "Containerfile" {
        "Dockerfile"
    } else if name == "Makefile" {
        "Makefile"
    } else {
        path.extension().and_then(|e| e.to_str()).unwrap_or("")
    }
}
fn is_markdown(language: &str) -> bool {
    matches!(
        language.to_ascii_lowercase().as_str(),
        "md" | "markdown" | "mdown" | "mkd" | "markdn"
    )
}
fn is_image_path(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|ext| {
            matches!(
                ext.to_ascii_lowercase().as_str(),
                "png"
                    | "jpg"
                    | "jpeg"
                    | "gif"
                    | "webp"
                    | "bmp"
                    | "ico"
                    | "svg"
                    | "avif"
                    | "tif"
                    | "tiff"
            )
        })
}
fn read_markdown(reader: impl Read, path: &Path) -> Result<Vec<u8>, Box<dyn std::error::Error>> {
    read_markdown_with_limit(reader, path, MAX_MARKDOWN_BYTES)
}
fn read_markdown_with_limit(
    reader: impl Read,
    path: &Path,
    limit: u64,
) -> Result<Vec<u8>, Box<dyn std::error::Error>> {
    let mut data = Vec::new();
    reader
        .take(limit + 1)
        .read_to_end(&mut data)
        .map_err(|e| format!("{}: {e}", path.display()))?;
    if data.len() as u64 > limit {
        return Err(format!("{}: Markdown input exceeds the 64 MiB rendering limit; use --source to view it as text", path.display()).into());
    }
    Ok(data)
}
struct SourceView<'a> {
    display_enabled: bool,
    color: bool,
    display: &'a config::Display,
    width: usize,
}
fn stream_source(
    mut reader: impl BufRead,
    out: &mut impl Write,
    path: &Path,
    language: &str,
    view: SourceView<'_>,
) -> Result<(), Box<dyn std::error::Error>> {
    let digits = 3;
    let mut highlighter = highlight::Streaming::new(language, view.color);
    if view.display_enabled {
        out.write_all(
            output::header(path, digits, view.width, view.display, view.color).as_bytes(),
        )?;
    }
    let mut line = Vec::new();
    let mut line_number = 0;
    loop {
        line.clear();
        if reader.read_until(b'\n', &mut line)? == 0 {
            break;
        }
        let text = std::str::from_utf8(&line).map_err(|_| {
            format!(
                "{}: unsupported file type: expected UTF-8 text",
                path.display()
            )
        })?;
        line_number += 1;
        let highlighted = highlighter.line(text);
        if view.display_enabled && view.display.line_numbers {
            out.write_all(
                output::numbered_line(
                    &highlighted,
                    line_number,
                    digits.max(line_number.to_string().len()),
                    view.width,
                    view.color,
                )
                .as_bytes(),
            )?;
        } else {
            out.write_all(highlighted.as_bytes())?;
        }
        out.flush()?;
    }
    Ok(())
}
fn main() {
    if let Err(e) = run() {
        if e.downcast_ref::<io::Error>()
            .is_some_and(|e| e.kind() == io::ErrorKind::BrokenPipe)
        {
            return;
        }
        eprintln!("dcat: {e}");
        std::process::exit(1);
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn markdown_reader_accepts_limit_and_rejects_more() {
        let path = Path::new("large.md");
        assert_eq!(
            read_markdown_with_limit(&b"abcd"[..], path, 4).unwrap(),
            b"abcd"
        );
        let error = read_markdown_with_limit(&b"abcde"[..], path, 4)
            .unwrap_err()
            .to_string();
        assert!(error.contains("large.md"));
        assert!(error.contains("--source"));
    }
}

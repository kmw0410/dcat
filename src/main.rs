mod config;
mod configure;
mod highlight;
mod images;
mod markdown;
mod output;
use clap::Parser;
use std::{
    io::{self, IsTerminal, Read, Write},
    path::PathBuf,
};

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
    files: Vec<PathBuf>,
}
fn run() -> Result<(), Box<dyn std::error::Error>> {
    let args = Cli::parse();
    let mut config = config::Config::load()?;
    if args.files == [PathBuf::from("configure")] {
        return configure::run(&mut config);
    }
    let terminal = io::stdout().is_terminal();
    let color = terminal && !args.no_color && std::env::var_os("NO_COLOR").is_none();
    let rendering = args.render || (!args.source && config.rendering.enabled);
    let protocol = images::select(config.rendering.image_protocol, terminal);
    let width = crossterm::terminal::size()
        .map(|s| usize::from(s.0))
        .unwrap_or(80);
    let print = |data: &[u8],
                 path: &std::path::Path|
     -> Result<String, Box<dyn std::error::Error>> {
        if image::guess_format(data).is_ok() {
            return Ok(images::render(path, "", protocol, !args.no_images));
        }
        let text = std::str::from_utf8(data).map_err(|_| {
            format!(
                "{}: input is not UTF-8 text or a supported image",
                path.display()
            )
        })?;
        let lang = args
            .language
            .as_deref()
            .or_else(|| {
                let name = path.file_name()?.to_str()?;
                if name == "Dockerfile"
                    || name.starts_with("Dockerfile.")
                    || name == "Containerfile"
                {
                    Some("Dockerfile")
                } else if name == "Makefile" {
                    Some("Makefile")
                } else {
                    path.extension().and_then(|e| e.to_str())
                }
            })
            .unwrap_or("");
        let md = matches!(
            lang.to_ascii_lowercase().as_str(),
            "md" | "markdown" | "mdown" | "mkd"
        );
        Ok(if md && rendering {
            markdown::render(
                text,
                color,
                width,
                path.parent().unwrap_or(std::path::Path::new(".")),
                protocol,
                !args.no_images,
            )
        } else {
            let highlighted = highlight::render(text, if md { "Markdown" } else { lang }, color);
            if terminal && !args.plain {
                output::source(
                    &highlighted,
                    text.lines().count(),
                    path,
                    color,
                    &config.display,
                    width,
                )
            } else {
                highlighted
            }
        })
    };
    let mut out = io::stdout().lock();
    if args.files.is_empty() {
        if io::stdin().is_terminal() {
            return Err("provide a file or pipe text into dcat".into());
        }
        let mut data = Vec::new();
        io::stdin().read_to_end(&mut data)?;
        out.write_all(print(&data, std::path::Path::new("stdin"))?.as_bytes())?;
    } else {
        for path in &args.files {
            if path == std::path::Path::new("-") {
                let mut data = Vec::new();
                io::stdin().read_to_end(&mut data)?;
                out.write_all(print(&data, std::path::Path::new("stdin"))?.as_bytes())?;
            } else {
                let mut file =
                    std::fs::File::open(path).map_err(|e| format!("{}: {e}", path.display()))?;
                let mut data = Vec::new();
                file.read_to_end(&mut data)?;
                out.write_all(print(&data, path)?.as_bytes())?;
            }
        }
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

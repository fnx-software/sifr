mod preview;
mod check;

use clap::{Parser, Subcommand, ValueEnum};
use std::borrow::Cow;
use std::path::PathBuf;

#[derive(Parser)]
#[command(name = "sifr", version, about = "Sifr Engine — Markdown Plus with Data/Style separation")]
pub struct Cli {
    /// Print diagnostic stage timings to stderr.
    #[arg(long, global = true)]
    pub timings: bool,
    /// Allow bounded local Rhai component programs in a trusted project.
    #[arg(long, global = true)]
    pub allow_scripts: bool,
    #[command(subcommand)]
    pub command: Commands,
}

#[derive(Subcommand)]
pub enum Commands {
    /// List built-in starter templates and their advertised formats.
    Templates,
    /// Inspect primitive IDs, supported properties and output formats without scripts.
    Primitives,
    /// Inspect component metadata from a local TOML file without executing scripts.
    Components { data_file: PathBuf },
    /// Create a project in a new directory from a built-in or local template.
    New {
        directory: PathBuf,
        #[arg(long, conflicts_with = "template_dir")]
        template: Option<String>,
        #[arg(long, conflicts_with = "template")]
        template_dir: Option<PathBuf>,
    },
    /// Validate a real export in a disposable directory; leave the project unchanged.
    Check {
        input: PathBuf,
        #[arg(short, long, value_enum, default_value_t = OutputFormat::Pdf)]
        format: OutputFormat,
    },
    /// Serve a live, local-only HTML or paginated PDF preview.
    Preview {
        input: PathBuf,
        #[arg(long, default_value_t = 8787)]
        port: u16,
        #[arg(short, long, value_enum, default_value_t = PreviewFormat::Html)]
        format: PreviewFormat,
    },
    /// Compile a .sifr file to PDF, HTML, EPUB, PNG, or DOCX
    Compile {
        input: PathBuf,
        #[arg(short, long, value_enum, default_value_t = OutputFormat::Pdf)]
        format: OutputFormat,
        #[arg(short, long)]
        output: Option<PathBuf>,
    },
    /// Watch file and recompile on changes
    Watch {
        input: PathBuf,
        /// Disable layout reuse and reflow the entire document after every edit.
        #[arg(long)]
        full_layout: bool,
        #[arg(short, long, value_enum, default_value_t = OutputFormat::Pdf)]
        format: OutputFormat,
        #[arg(short, long)]
        output: Option<PathBuf>,
    },
}

#[derive(Debug, Copy, Clone, PartialEq, Eq, ValueEnum)]
pub enum PreviewFormat { Html, Pdf }

#[derive(Debug, Copy, Clone, PartialEq, Eq, ValueEnum)]
pub enum OutputFormat {
    Pdf,
    Html,
    Epub,
    Png,
    Docx,
}

use std::fs;
use std::io::Read;
use std::path::Path;
use std::thread;
use std::time::{Duration, Instant, SystemTime};
use cosmic_text::{FontSystem, SwashCache};
use crate::parser::{load_document_tracked, script_digest, ScriptDigests, MAX_SCRIPT, Block};
use crate::plugin::PluginRegistry;
use crate::layout::{layout_pages, LayoutCache};
use crate::renderer::{PdfRenderer, PngRenderer, HtmlRenderer, EpubRenderer, DocxRenderer, Renderer};

fn default_output_path(input: &Path, format: OutputFormat) -> PathBuf {
    let ext = match format {
        OutputFormat::Pdf => "pdf",
        OutputFormat::Html => "html",
        OutputFormat::Epub => "epub",
        OutputFormat::Png => "png",
        OutputFormat::Docx => "docx",
    };
    input.with_extension(ext)
}

pub fn compile_once(
    input: &Path,
    format: OutputFormat,
    output: Option<&Path>,
    font_system: &mut FontSystem,
    swash_cache: &mut SwashCache,
) -> Result<(Vec<PathBuf>, PathBuf, u128), String> {
    compile_inner(input, format, output, Some(font_system), Some(swash_cache), None, false, false)
        .map(|(files, output, ms, _)| (files, output, ms))
}

fn compile_inner(
    input: &Path,
    format: OutputFormat,
    output: Option<&Path>,
    font_system: Option<&mut FontSystem>,
    swash_cache: Option<&mut SwashCache>,
    layout_cache: Option<&mut LayoutCache>,
    timings: bool,
    allow_scripts: bool,
) -> Result<(Vec<PathBuf>, PathBuf, u128, ScriptDigests), String> {
    let t0 = Instant::now();
    let (doc, scripts) = load_document_tracked(input, &PluginRegistry::new().with_script_components(allow_scripts))?;
    validate_output(&doc.blocks, format)?;
    let out_path = output.map(PathBuf::from).unwrap_or_else(|| default_output_path(input, format));
    crate::renderer::check_target(&out_path, &doc.watched_files)?;
    let parse = t0.elapsed();
    let mut layout = Duration::ZERO;
    let mut reuse = None;
    let render_start;
    match format {
        OutputFormat::Pdf | OutputFormat::Png => {
            let font_system = font_system.ok_or("Missing font system")?;
            let start = Instant::now();
            let pages = if let Some(cache) = layout_cache {
                let (pages, stats) = cache.update(&doc, font_system)?;
                reuse = Some(stats);
                Cow::Borrowed(pages)
            } else {
                Cow::Owned(layout_pages(&doc, font_system)?)
            };
            layout = start.elapsed();
            render_start = Instant::now();
            if format == OutputFormat::Pdf {
                PdfRenderer::render(&doc, &pages, &out_path, font_system)?;
            } else {
                let swash_cache = swash_cache.ok_or("Missing raster cache")?;
                PngRenderer::render(&doc, &pages, &out_path, font_system, swash_cache)?;
            }
        }
        OutputFormat::Html => {
            render_start = Instant::now();
            HtmlRenderer::render(&doc, &out_path)?;
        }
        OutputFormat::Epub => {
            render_start = Instant::now();
            EpubRenderer::render(&doc, &out_path)?;
        }
        OutputFormat::Docx => {
            render_start = Instant::now();
            DocxRenderer::render(&doc, &out_path)?;
        }
    }
    let render = render_start.elapsed();
    let total = t0.elapsed();
    if timings {
        let ms = |duration: Duration| duration.as_secs_f64() * 1000.0;
        eprintln!(
            "sifr-timings parse_ms={:.3} layout_ms={:.3} render_ms={:.3} compile_ms={:.3}",
            ms(parse), ms(layout), ms(render), ms(total),
        );
        if let Some(stats) = reuse {
            eprintln!(
                "sifr-layout reused_blocks={} total_blocks={} reused_pages={}",
                stats.reused_blocks, stats.total_blocks, stats.reused_pages,
            );
        }
    }
    Ok((doc.watched_files, out_path, total.as_millis(), scripts))
}

type FileStamp = (Option<(SystemTime, u64)>, Option<u64>);

fn file_stamp(path: &Path) -> FileStamp {
    let observed = (|| {
        let meta = fs::metadata(path).ok()?;
        let mtime = meta.modified().ok()?;
        // Rhai sources are bounded to 64 KiB. Detect same-length/mtime edits.
        let digest = if path.extension().and_then(|s| s.to_str()) == Some("rhai") {
            if !meta.is_file() { return None; }
            let mut bytes = Vec::new();
            fs::File::open(path).ok()?.take(MAX_SCRIPT as u64 + 1).read_to_end(&mut bytes).ok()?;
            Some(script_digest(&bytes))
        } else { None };
        Some((Some((mtime, meta.len())), digest))
    })();
    observed.unwrap_or((None, None))
}

fn dependency_stamp(path: &Path, scripts: &ScriptDigests) -> FileStamp {
    let (metadata, observed) = file_stamp(path);
    // If a script changed or disappeared during rendering, keep the digest of
    // the actual program used. The next poll will detect the discrepancy.
    (metadata, scripts.get(path).copied().or(observed))
}

pub fn run() {
    let startup = Instant::now();
    let cli = Cli::parse();
    let format = match &cli.command {
        Commands::Compile { format, .. } | Commands::Watch { format, .. } | Commands::Check { format, .. } => *format,
        Commands::Preview { .. } | Commands::Templates | Commands::Primitives | Commands::Components { .. } | Commands::New { .. } => OutputFormat::Html,
    };
    let mut font_system = matches!(format, OutputFormat::Pdf | OutputFormat::Png).then(|| {
        let mut fonts = FontSystem::new();
        if Path::new("fonts").exists() {
            fonts.db_mut().load_fonts_dir("fonts");
        }
        fonts
    });
    let mut swash_cache = (format == OutputFormat::Png).then(SwashCache::new);
    if cli.timings {
        eprintln!("sifr-timings startup_ms={:.3}", startup.elapsed().as_secs_f64() * 1000.0);
    }
    
    match cli.command {
        Commands::Templates => {
            match crate::templates::list() {
                Ok(templates) => for template in templates {
                    println!("{} [{}] — {}: {}", template.id, template.formats.join(", "),
                        template.title, template.description);
                },
                Err(error) => { eprintln!("Templates: {error}"); std::process::exit(1); }
            }
        }
        Commands::Primitives => {
            #[derive(serde::Serialize)]
            struct Catalog { primitives: &'static [crate::primitives::Definition] }
            match toml::to_string_pretty(&Catalog { primitives: crate::primitives::CATALOG }) {
                Ok(catalog)=>print!("{catalog}"),
                Err(error)=>{eprintln!("Primitives: {error}");std::process::exit(1);}
            }
        }
        Commands::Components { data_file } => {
            #[derive(serde::Serialize)]
            struct Catalog { components: Vec<crate::parser::ComponentMetadata> }
            let result = crate::parser::inspect_components(&data_file).and_then(|components| {
                toml::to_string_pretty(&Catalog { components }).map_err(|e| e.to_string())
            });
            match result {
                Ok(catalog) => print!("{catalog}"),
                Err(error) => { eprintln!("Components: {error}"); std::process::exit(1); }
            }
        }
        Commands::New { directory, template, template_dir } => {
            let result = match template_dir {
                Some(source) => crate::templates::create_local(&source, &directory),
                None => crate::templates::create_builtin(template.as_deref().unwrap_or("novel"), &directory),
            };
            match result {
                Ok(entry) => println!("Created project: {}", entry.display()),
                Err(error) => { eprintln!("New project: {error}"); std::process::exit(1); }
            }
        }
        Commands::Check { input, format } => {
            let result = (|| {
                let temporary = check::CheckDirectory::new()?;
                let output = default_output_path(&temporary.path().join("document.sifr"), format);
                compile_inner(&input, format, Some(&output), font_system.as_mut(), swash_cache.as_mut(), None, cli.timings, cli.allow_scripts)?;
                Ok::<_, String>(())
            })();
            match result {
                Ok(()) => println!("Check passed: {format:?}"),
                Err(error) => { eprintln!("Check failed: {error}"); std::process::exit(1); }
            }
        }
        Commands::Preview { input, port, format } => {
            if let Err(error) = preview::serve(&input, port, format, cli.allow_scripts) {
                eprintln!("Preview: {error}");
                std::process::exit(1);
            }
        }
        Commands::Compile { input, format, output } => {
            match compile_inner(&input, format, output.as_deref(), font_system.as_mut(), swash_cache.as_mut(), None, cli.timings, cli.allow_scripts) {
                Ok((_, out, ms, _)) => println!("✅ تم البناء خلال {ms}ms -> {}", out.display()),
                Err(e) => {
                    eprintln!("❌ {e}");
                    std::process::exit(1);
                }
            }
        }
        Commands::Watch { input, format, output, full_layout } => {
            let mut layout_cache = (!full_layout && matches!(format, OutputFormat::Pdf | OutputFormat::Png)).then(LayoutCache::default);
            let mut watched = vec![fs::canonicalize(&input).unwrap_or_else(|_| input.clone())];
            let mut scripts = ScriptDigests::new();
            let mut last_error = None;
            let mut retry_at = Instant::now();
            match compile_inner(&input, format, output.as_deref(), font_system.as_mut(), swash_cache.as_mut(), layout_cache.as_mut(), cli.timings, cli.allow_scripts) {
                Ok((files, out, ms, digests)) => {
                    watched = files;
                    scripts = digests;
                    println!("✅ تم البناء الأول خلال {ms}ms -> {}", out.display());
                }
                Err(e) => {
                    eprintln!("⚠️ {e}");
                    last_error = Some(e);
                    retry_at = Instant::now() + Duration::from_millis(750);
                }
            }
            let mut last_stamps: Vec<FileStamp> = watched.iter().map(|p| dependency_stamp(p, &scripts)).collect();
            println!("👀 جاري مراقبة {} ملفاً... Ctrl+C للإيقاف", watched.len());
            
            loop {
                thread::sleep(Duration::from_millis(150));
                let current_stamps: Vec<FileStamp> = watched.iter().map(|p| file_stamp(p)).collect();
                
                if current_stamps != last_stamps || (last_error.is_some() && Instant::now() >= retry_at) {
                    thread::sleep(Duration::from_millis(40));
                    match compile_inner(&input, format, output.as_deref(), font_system.as_mut(), swash_cache.as_mut(), layout_cache.as_mut(), cli.timings, cli.allow_scripts) {
                        Ok((files, out, ms, digests)) => {
                            watched = files;
                            last_stamps = watched.iter().map(|p| dependency_stamp(p, &digests)).collect();
                            last_error = None;
                            println!("🔄 تم التحديث خلال {ms}ms -> {}", out.display());
                        }
                        Err(e) => {
                            last_stamps = current_stamps;
                            if last_error.as_deref() != Some(e.as_str()) { eprintln!("⚠️ {e}"); }
                            last_error = Some(e);
                            retry_at = Instant::now() + Duration::from_millis(750);
                        }
                    }
                }
            }
        }
    }
}

fn validate_output(blocks: &[Block], format: OutputFormat) -> Result<(), String> {
    for block in blocks {
        let unsupported = match block {
            Block::Component { .. } | Block::Callout(_) => Some("unexpanded components"),
            Block::PluginBlock { .. } => Some("custom plugins"),
            _ => None,
        };
        if let Some(feature) = unsupported {
            return Err(format!("{feature} are not supported for {format:?} yet; export stopped to prevent content loss"));
        }
    }
    Ok(())
}


#[cfg(test)]
mod component_dependency_tests {
    use super::*;

    #[test]
    fn stamps_preserve_the_script_bytes_used_for_rendering() {
        let root = std::env::temp_dir().join(format!("sifr-script-stamp-{}-{}",
            std::process::id(), SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).unwrap().as_nanos()));
        fs::create_dir(&root).unwrap();
        let path = root.join("test.rhai");
        fs::write(&path, b"old").unwrap();
        let mut scripts = ScriptDigests::new();
        scripts.insert(path.clone(), script_digest(b"old"));
        assert_eq!(dependency_stamp(&path, &scripts), file_stamp(&path));
        fs::write(&path, b"new").unwrap();
        assert_ne!(dependency_stamp(&path, &scripts), file_stamp(&path));
        fs::remove_file(&path).unwrap();
        assert_ne!(dependency_stamp(&path, &scripts), file_stamp(&path));
        fs::remove_dir(&root).unwrap();
    }
}

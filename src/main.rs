use sifr::{Cli, Commands, OutputFormat, PluginRegistry};
use clap::Parser;
use cosmic_text::{FontSystem, SwashCache};
use std::collections::HashMap;
use std::path::PathBuf;
use sifr::renderer::{PdfRenderer, HtmlRenderer, EpubRenderer, PngRenderer, Renderer};
use sifr::parser::load_document;
use sifr::layout::layout_pages;
use std::time::Instant;

fn main() {
    let cli = Cli::parse();
    let mut font_system = FontSystem::new();
    
    if PathBuf::from("fonts").exists() {
        font_system.db_mut().load_fonts_dir("fonts");
    }
    
    let mut swash_cache = SwashCache::new();
    let mut plugin_registry = PluginRegistry::new();
    
    // TODO: Load plugins here
    // plugin_registry.load_plugin("statblock", StatBlockPlugin::new());
    
    match cli.command {
        Commands::Compile { input, format, output } => {
            compile_once(&input, format, output.as_deref(), &mut font_system, &mut swash_cache, &plugin_registry);
        }
        Commands::Watch { input, format, output } => {
            watch_mode(&input, format, output.as_deref(), &mut font_system, &mut swash_cache, &plugin_registry);
        }
    }
}

fn compile_once(
    input: &PathBuf,
    format: OutputFormat,
    output: Option<&PathBuf>,
    font_system: &mut FontSystem,
    swash_cache: &mut SwashCache,
    plugin_registry: &PluginRegistry,
) {
    let t0 = Instant::now();
    
    match load_document(input, plugin_registry) {
        Ok(doc) => {
            let out_path = output
                .cloned()
                .unwrap_or_else(|| default_output_path(input, format));
            
            let result = match format {
                OutputFormat::Pdf => {
                    let pages = layout_pages(&doc, font_system);
                    PdfRenderer::render(&doc, &pages, &out_path, font_system)
                }
                OutputFormat::Png => {
                    let pages = layout_pages(&doc, font_system);
                    PngRenderer::render(&doc, &pages, &out_path, font_system, swash_cache)
                }
                OutputFormat::Html => HtmlRenderer::render(&doc, &out_path),
                OutputFormat::Epub => EpubRenderer::render(&doc, &out_path),
            };
            
            match result {
                Ok(_) => println!("✅ Built in {}ms -> {}", t0.elapsed().as_millis(), out_path.display()),
                Err(e) => {
                    eprintln!("❌ {}", e);
                    std::process::exit(1);
                }
            }
        }
        Err(e) => {
            eprintln!("❌ {}", e);
            std::process::exit(1);
        }
    }
}

fn watch_mode(
    input: &PathBuf,
    format: OutputFormat,
    output: Option<&PathBuf>,
    font_system: &mut FontSystem,
    swash_cache: &mut SwashCache,
    plugin_registry: &PluginRegistry,
) {
    // TODO: Implement watch mode with notify crate
    println!("👀 Watch mode not yet implemented. Use compile command.");
}

fn default_output_path(input: &PathBuf, format: OutputFormat) -> PathBuf {
    let ext = match format {
        OutputFormat::Pdf => "pdf",
        OutputFormat::Html => "html",
        OutputFormat::Epub => "epub",
        OutputFormat::Png => "png",
    };
    input.with_extension(ext)
}
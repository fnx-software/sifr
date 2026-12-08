mod markdown;
mod commands;

// إعادة تصدير الدوال لتكون عامة على مستوى وحدة parser
pub use markdown::{
    detect_rtl, plain_text, parse_inline_spans, parse_heading,
    parse_ordered_list_item, parse_table_row, is_table_separator,
    parse_blockquote_line, parse_image_line, parse_code_fence,
};

pub use commands::*;

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use crate::theme::Theme;
use crate::plugin::PluginRegistry;

#[derive(Clone, PartialEq, Eq)]
pub struct RichSpan {
    pub text: String,
    pub bold: bool,
    pub italic: bool,
    pub strikethrough: bool,
    pub code: bool,
    pub link: Option<String>,
}

impl RichSpan {
    pub fn plain(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            bold: false,
            italic: false,
            strikethrough: false,
            code: false,
            link: None,
        }
    }
}

#[derive(Clone)]
pub enum Block {
    Heading { level: u8, spans: Vec<RichSpan> },
    Paragraph(Vec<RichSpan>),
    ListItem { ordered: bool, index: usize, spans: Vec<RichSpan> },
    Circle { cx: f32, cy: f32, r: f32, pad: f32 },
    PageBreak,
    Image { path: String, alt: String, width: Option<f32>, caption: Option<String> },
    CodeBlock { lang: String, code: String },
    Table { headers: Vec<Vec<RichSpan>>, rows: Vec<Vec<Vec<RichSpan>>> },
    Blockquote(Vec<Block>),
    HorizontalRule,
    PluginBlock { plugin_name: String, data: HashMap<String, String> },
}

pub struct LoadedDoc {
    pub title: String,
    pub theme: Theme,
    pub blocks: Vec<Block>,
    pub watched_files: Vec<PathBuf>,
}

pub fn load_document(entry_file: &Path, plugin_registry: &PluginRegistry) -> Result<LoadedDoc, String> {
    // (نفس دالة load_document السابقة بدون تغيير)
    let mut visited = HashSet::new();
    let mut watched_files = Vec::new();
    let mut blocks = Vec::new();
    let mut theme_path: Option<PathBuf> = None;
    let mut page_overrides: Vec<(String, String)> = Vec::new();
    let mut doc_title: Option<String> = None;
    
    parse_sifr_recursive(
        entry_file,
        &mut visited,
        &mut watched_files,
        &mut blocks,
        &mut theme_path,
        &mut page_overrides,
        &mut doc_title,
        plugin_registry,
    )?;
    
    let mut theme = if let Some(tp) = theme_path {
        let canon = std::fs::canonicalize(&tp).unwrap_or(tp);
        watched_files.push(canon.clone());
        let raw = std::fs::read_to_string(&canon)
            .map_err(|e| format!("Failed to read theme file {}: {}", canon.display(), e))?;
        toml::from_str(&raw).map_err(|e| format!("Error in theme file {}: {}", canon.display(), e))?
    } else {
        Theme::default()
    };
    
    apply_page_kv(&mut theme, &page_overrides);
    
    let fallback_title = entry_file
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("Sifr Document")
        .to_string();
    
    Ok(LoadedDoc {
        title: doc_title.unwrap_or(fallback_title),
        theme,
        blocks,
        watched_files,
    })
}

fn apply_page_kv(theme: &mut Theme, pairs: &[(String, String)]) {
    for (k, v) in pairs {
        match k.as_str() {
            "size" => theme.page_size = v.clone(),
            "font" | "font_family" => theme.font_family = Some(v.clone()),
            "dir" | "direction" => theme.dir = Some(v.clone()),
            "margin" => { if let Ok(n) = v.parse::<f32>() { theme.margin = n; } }
            "font_size" | "text_size" => { if let Ok(n) = v.parse::<f32>() { theme.font_size = n; } }
            "line_height" => { if let Ok(n) = v.parse::<f32>() { theme.line_height = n; } }
            _ => {}
        }
    }
}
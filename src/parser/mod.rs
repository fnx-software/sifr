mod markdown;
pub(crate) mod highlight;
mod commands;
pub(crate) mod scope;
mod components;
mod programs;
pub(crate) use programs::{script_digest, ScriptDigests, MAX_SCRIPT};
mod schema;
mod design;
pub use design::{ObjectStyle, ObjectAlign, FrameSpec, VectorSpec, VectorPath, PathCommand};
pub(crate) use design::{first_direction, styled_spans};
pub use schema::{ComponentKind, ComponentMetadata, FieldDefinition, FieldKind, Fields};
mod publication;
pub use publication::Publication;
mod layout_directives;
mod interactive;
pub use interactive::{AccordionSpec, BarChart, BarDatum, TabSet};
pub use layout_directives::{FloatShape, FloatSide, FloatSpec, GridSpec, PlaceSpec, SideNoteSpec};
mod references;
mod toc;
mod book;
pub(crate) use toc::has_toc;
pub(crate) use references::{resolve_spans, validate_references};

// إعادة تصدير الدوال لتكون عامة على مستوى وحدة parser
pub use markdown::{
    detect_rtl, first_strong_direction, plain_text, parse_inline_spans, parse_heading,
    parse_ordered_list_item, parse_table_row, is_table_separator,
    parse_blockquote_line, parse_image_line, parse_code_fence,
};

pub(crate) use markdown::resolve_direction;

pub use commands::*;

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use crate::theme::Theme;
use serde::Deserialize;
use crate::plugin::PluginRegistry;

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct RichSpan {
    pub text: String,
    pub bold: bool,
    pub italic: bool,
    pub strikethrough: bool,
    pub code: bool,
    pub link: Option<String>,
    pub foreground: Option<[u8; 3]>,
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
            foreground: None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Monster {
    pub name: String,
    pub kind: String,
    pub ac: u32,
    pub hp: u32,
    pub stats: String,
    pub action: String,
}

#[derive(Deserialize, Default)]
struct MonsterBook {
    #[serde(default)]
    monsters: HashMap<String, Monster>,
    #[serde(default)]
    components: HashMap<String, components::ComponentDefinition>,
    #[serde(default)]
    script_components: HashMap<String, programs::Definition>,
    #[serde(default)]
    object_styles: design::Styles,
    #[serde(default)]
    primitives: crate::primitives::PrimitiveStyles,
    #[serde(default)]
    publication: Option<Publication>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TocEntry {
    pub level: u8,
    pub title: String,
    pub anchor: String,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Block {
    NoteDefinition { id: String, spans: Vec<RichSpan> },
    NotesPlaceholder { title: String },
    Index { title: String, entries: Vec<TocEntry> },
    Accordion(AccordionSpec),
    Tabs(TabSet),
    BarChart(BarChart),
    Component { name: String, params: HashMap<String, String> },
    FullBleed { path: String, alt: String },
    Float(FloatSpec),
    Grid(GridSpec),
    Frame(FrameSpec),
    Vector(VectorSpec),
    Place(PlaceSpec),
    SideNote(SideNoteSpec),
    Toc { title: String, depth: u8, entries: Vec<TocEntry> },
    Heading { level: u8, spans: Vec<RichSpan>, anchor: Option<String> },
    Paragraph(Vec<RichSpan>),
    ListItem { ordered: bool, index: usize, spans: Vec<RichSpan> },
    Circle { cx: f32, cy: f32, r: f32, pad: f32 },
    PageBreak,
    StatBlock { id: String },
    Image { path: String, alt: String, width: Option<f32>, caption: Option<String> },
    CodeBlock { lang: String, code: String },
    Table { headers: Vec<Vec<RichSpan>>, rows: Vec<Vec<Vec<RichSpan>>> },
    Blockquote(Vec<Block>),
    /// Lowered into a styled frame after the complete primitive cascade resolves.
    Callout(Vec<RichSpan>),
    HorizontalRule,
    PluginBlock { plugin_name: String, data: HashMap<String, String> },
}

impl Block {
    pub(crate) fn local_image_path_mut(&mut self) -> Option<&mut String> {
        match self {
            Self::Image { path, .. } | Self::FullBleed { path, .. } => Some(path),
            Self::Float(spec) => spec.image.as_mut(),
            _ => None,
        }
    }
}

pub struct LoadedDoc {
    pub title: String,
    pub publication: Publication,
    pub theme: Theme,
    pub monsters: HashMap<String, Monster>,
    pub blocks: Vec<Block>,
    pub watched_files: Vec<PathBuf>,
}

pub(crate) fn document_is_rtl(doc: &LoadedDoc) -> bool {
    match doc.theme.dir.as_deref() {
        Some(d) if d.eq_ignore_ascii_case("rtl") => return true,
        Some(d) if d.eq_ignore_ascii_case("ltr") => return false,
        _ => {}
    }
    doc.blocks.iter().find_map(|block| match block {
        Block::Heading { spans, .. } | Block::Paragraph(spans) | Block::ListItem { spans, .. } => first_strong_direction(spans),
        Block::StatBlock { id } => doc.monsters.get(id).and_then(|m| first_strong_direction(&[RichSpan::plain(&m.name)])),
        Block::Frame(_) => first_direction(block),
        _ => None,
    }).unwrap_or(false)
}

/// Inspect a local component data file without reading or executing any Rhai
/// source. This is a metadata API, not permission to trust or run a component.
pub fn inspect_components(data_file: &Path) -> Result<Vec<ComponentMetadata>, String> {
    let canonical = std::fs::canonicalize(data_file).map_err(|e| e.to_string())?;
    let raw = std::fs::read_to_string(&canonical).map_err(|e| e.to_string())?;
    inspect_components_text(&canonical, &raw)
}

fn inspect_components_text(canonical: &Path, raw: &str) -> Result<Vec<ComponentMetadata>, String> {
    let book: MonsterBook = toml::from_str(raw).map_err(|e| e.to_string())?;
    let mut catalog = std::collections::BTreeMap::new();
    book.primitives.validate()?;
    for (name, style) in &book.object_styles {
        if !components::valid_name(name) { return Err(format!("Invalid object style name: {name}")); }
        style.validate()?;
    }
    for (name, definition) in book.components {
        definition.validate(&name)?;
        let metadata = definition.metadata(&name)?;
        catalog.insert(name, metadata);
    }
    let root = canonical.parent().ok_or("Missing data directory")?;
    for (name, definition) in book.script_components {
        let metadata = definition.resolve(&name, root)?.metadata;
        if catalog.insert(name.clone(), metadata).is_some() {
            return Err(format!("Duplicate component: {name}"));
        }
    }
    Ok(catalog.into_values().collect())
}

pub fn load_document(entry_file: &Path, plugin_registry: &PluginRegistry) -> Result<LoadedDoc, String> {
    load_document_tracked(entry_file, plugin_registry).map(|(doc, _)| doc)
}

/// Capture the actual script bytes consumed by this load, not a later filesystem
/// observation. CLI live modes use these fingerprints to avoid lost edits.
pub(crate) fn load_document_tracked(entry_file: &Path, plugin_registry: &PluginRegistry)
    -> Result<(LoadedDoc, ScriptDigests), String> {
    load_with_scope(entry_file, plugin_registry, &mut scope::LoadScope::trusted())
}

/// Studio load: same parser and lowering, but scoped inputs and no Rhai execution.
pub(crate) fn load_project_document(entry: &Path, root: &Path) -> Result<LoadedDoc, String> {
    load_with_scope(entry, &PluginRegistry::new(), &mut scope::LoadScope::project(root.to_owned())).map(|(doc,_)| doc)
}

pub(crate) fn load_project_drafts(entry:&Path, root:&Path, drafts:std::collections::BTreeMap<PathBuf,String>) -> Result<LoadedDoc,String> {
    let mut scope=scope::LoadScope::project(root.to_owned()).with_drafts(drafts);
    load_with_scope(entry,&PluginRegistry::new(),&mut scope).map(|(doc,_)|doc)
}

fn load_with_scope(entry_file: &Path, plugin_registry: &PluginRegistry, scope: &mut scope::LoadScope)
    -> Result<(LoadedDoc, ScriptDigests), String> {
    let mut visited = HashSet::new();
    let mut watched_files = Vec::new();
    let mut blocks = Vec::new();
    let mut theme_path: Option<PathBuf> = None;
    let mut page_overrides: Vec<(String, String)> = Vec::new();
    let mut data_paths = Vec::new();
    let mut doc_title: Option<String> = None;
    
    commands::parse_sifr_scoped(
        entry_file,
        &mut visited,
        &mut watched_files,
        &mut blocks,
        &mut theme_path,
        &mut page_overrides,
        &mut data_paths,
        &mut doc_title,
        plugin_registry,
        scope,
    )?;
    
    let mut theme = if let Some(tp) = theme_path {
        let (canon, raw) = scope.text(&tp)?;
        watched_files.push(canon.clone());
        toml::from_str(&raw).map_err(|e| format!("Error in theme file {}: {}", canon.display(), e))?
    } else {
        Theme::default()
    };
    
    apply_page_kv(&mut theme, &page_overrides)?;
    let user_primitive_styles=std::mem::take(&mut theme.primitives);
    user_primitive_styles.validate()?;
    let mut monsters = HashMap::new();
    let mut components = HashMap::new();
    let mut scripts = HashMap::new();
    let mut styles = design::Styles::new();
    let mut publication = None;
    let mut loaded_data = HashSet::new();
    for path in data_paths {
        let canonical = scope.regular(&path)?;
        if !loaded_data.insert(canonical.clone()) { continue; }
        let (_, raw) = scope.text(&canonical)?;
        let book: MonsterBook = toml::from_str(&raw)
            .map_err(|e| format!("Invalid data file {}: {e}", canonical.display()))?;
        theme.primitives.overlay(&book.primitives).map_err(|e|format!("{}: {e}",canonical.display()))?;
        if let Some(metadata) = book.publication {
            metadata.validate()?;
            if publication.replace(metadata).is_some() {
                return Err("Duplicate publication metadata in data files".into());
            }
        }
        for (name, style) in book.object_styles {
            if !components::valid_name(&name) { return Err(format!("Invalid object style name: {name}")); }
            style.validate().map_err(|e| format!("Object style {name}: {e}"))?;
            if styles.insert(name.clone(), style).is_some() { return Err(format!("Duplicate object style: {name}")); }
            if styles.len() > 256 { return Err("Document exceeds 256 object styles".into()); }
        }
        for (name, definition) in book.components {
            definition.validate(&name)?;
            if scripts.contains_key(&name) || components.insert(name.clone(), definition).is_some() {
                return Err(format!("Duplicate component: {name}"));
            }
        }
        for (name, definition) in book.script_components {
            let program = definition.resolve(&name, canonical.parent().ok_or("Missing data directory")?)?;
            if components.contains_key(&name) || scripts.insert(name.clone(), program).is_some() {
                return Err(format!("Duplicate component: {name}"));
            }
        }
        for (id, monster) in book.monsters {
            if monsters.insert(id.clone(), monster).is_some() {
                return Err(format!("Duplicate monster ID: {id}"));
            }
        }
        watched_files.push(canonical);
    }
    theme.primitives.overlay(plugin_registry.primitive_styles())?;
    theme.primitives.overlay(&user_primitive_styles)?;
    theme.validate()?;
    // Callouts reuse the existing validated frame primitive.
    for block in &mut blocks {
        if let Block::Callout(spans)=block {
            let p=theme.primitive("callout");
            let width=p.border_width.unwrap_or(1.0);
            let style=ObjectStyle { fill:Some(p.background.unwrap_or(theme.card_bg)),
                border_color:(width>0.0).then_some(p.border_color.unwrap_or(theme.accent_color)),
                border_width:width,padding:p.padding.unwrap_or(12.0),margin_after:p.space_after.unwrap_or(6.0),
                text_color:p.color,..ObjectStyle::default() };
            let frame=FrameSpec {style,columns:1,children:vec![Block::Paragraph(std::mem::take(spans))]};
            frame.validate(0)?;
            *block=Block::Frame(frame);
        }
    }
    book::expand_notes(&mut blocks)?;
    // Both component kinds lower to existing document blocks before layout.
    // Never let an extension inject new source directives or renderer code.
    let mut expander = programs::Expander::new(&components, &scripts, &styles, plugin_registry, &mut watched_files);
    let mut expanded = Vec::with_capacity(blocks.len());
    for block in blocks { expander.expand(block, &mut expanded)?; }
    let script_digests = expander.into_digests();
    let mut blocks = expanded;
    scope.check_parse(0, blocks.len())?;
    for block in &blocks {
        match block {
            Block::Float(spec) => spec.validate()?,
            Block::Grid(spec) => spec.validate()?,
            Block::Frame(spec) => spec.validate(0)?,
            Block::Vector(spec) => spec.validate()?,
            Block::Place(spec) => spec.validate()?,
            Block::SideNote(spec) => spec.validate()?,
            Block::Accordion(spec) => spec.validate()?,
            Block::Tabs(spec) => spec.validate()?,
            Block::BarChart(chart) => chart.validate()?,
            Block::StatBlock { id } if !monsters.contains_key(id) => {
                return Err(format!("Unknown StatBlock ID: {id}"));
            }
            Block::Circle { cx, cy, r, pad } if !cx.is_finite() || !cy.is_finite()
                || !r.is_finite() || !pad.is_finite() || *r <= 0.0 || *pad < 0.0 =>
            {
                return Err("Invalid circle geometry".to_string());
            }
            _ => {}
        }
    }
    toc::populate_toc(&mut blocks);
    validate_references(&blocks)?;
    watched_files.sort();
    watched_files.dedup();
    
    let fallback_title = entry_file
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("Sifr Document")
        .to_string();
    
    let publication = publication.unwrap_or_default();
    Ok((LoadedDoc {
        title: publication.title.clone().or(doc_title).unwrap_or(fallback_title),
        publication,
        theme,
        monsters,
        blocks,
        watched_files,
    }, script_digests))
}

fn apply_page_kv(theme: &mut Theme, pairs: &[(String, String)]) -> Result<(), String> {
    for (k, v) in pairs {
        match k.as_str() {
            "size" => theme.page_size = v.clone(),
            "page_width" => theme.page_width = Some(v.parse().map_err(|_| format!("Invalid {k}: {v}"))?),
            "page_height" => theme.page_height = Some(v.parse().map_err(|_| format!("Invalid {k}: {v}"))?),
            "bleed" => theme.bleed = v.parse().map_err(|_| format!("Invalid {k}: {v}"))?,
            "crop_marks" => theme.crop_marks = v.parse().map_err(|_| format!("Invalid {k}: {v}"))?,
            "font" | "font_family" => theme.font_family = Some(v.clone()),
            "dir" | "direction" => theme.dir = Some(v.clone()),
            "paragraph_dir" => theme.paragraph_dir = Some(v.clone()),
            "widow_control" => theme.widow_control = v.parse().map_err(|_| format!("Invalid {k}: {v}"))?,
            "margin" => { theme.margin = v.parse::<f32>().map_err(|_| format!("Invalid {k}: {v}"))?; }
            "columns" => { theme.columns = v.parse::<u8>().map_err(|_| format!("Invalid {k}: {v}"))?; }
            "column_gap" => { theme.column_gap = v.parse::<f32>().map_err(|_| format!("Invalid {k}: {v}"))?; }
            "font_size" | "text_size" => { theme.font_size = v.parse::<f32>().map_err(|_| format!("Invalid {k}: {v}"))?; }
            "line_height" => { theme.line_height = v.parse::<f32>().map_err(|_| format!("Invalid {k}: {v}"))?; }
            "page_numbers" => { theme.page_numbers = v.parse::<bool>().map_err(|_| format!("Invalid {k}: {v}"))?; }
            "page_number_start" => { theme.page_number_start = v.parse::<u32>().map_err(|_| format!("Invalid {k}: {v}"))?; }
            "page_number_align" => { theme.page_number_align = v.parse()?; }
            "page_header" => { theme.page_header = Some(v.clone()); }
            "page_footer" => { theme.page_footer = Some(v.clone()); }
            "page_header_align" => { theme.page_header_align = v.parse()?; }
            "page_footer_align" => { theme.page_footer_align = v.parse()?; }
            _ => return Err(format!("Unknown page setting: {k}")),
        }
    }
    Ok(())
}


/// Discover actual @data dependencies via the source parser, without
/// expanding any component or reading its script. Includes use the same scope.
pub(crate) fn inspect_project_components(entry: &Path, root: &Path)
    -> Result<Vec<(PathBuf, ComponentMetadata)>, String> {
    let mut scope = scope::LoadScope::project(root.to_owned());
    let mut data = Vec::new();
    commands::parse_sifr_scoped(entry, &mut HashSet::new(), &mut Vec::new(),
        &mut Vec::new(), &mut None, &mut Vec::new(), &mut data, &mut None,
        &PluginRegistry::new(), &mut scope)?;
    let mut seen_files = HashSet::new();
    let mut catalog = std::collections::BTreeMap::new();
    for path in data {
        let canonical = scope.regular(&path)?;
        if !seen_files.insert(canonical.clone()) { continue; }
        let (_, raw) = scope.text(&canonical)?;
        for meta in inspect_components_text(&canonical, &raw)? {
            let name = meta.name.clone();
            if catalog.insert(name.clone(), (canonical.clone(), meta)).is_some() {
                return Err(format!("Duplicate component: {name}"));
            }
            if catalog.len() > 256 { return Err("Project registry exceeds 256 components".into()); }
        }
    }
    Ok(catalog.into_values().collect())
}

/// Validate against the existing component schema and generate only one
/// literal source directive. The original syntax has no quote escape.
pub(crate) fn component_invocation(meta: &ComponentMetadata, values: &std::collections::BTreeMap<String,String>) -> Result<String,String> {
    if !components::valid_name(&meta.name) { return Err("Invalid component name".into()); }
    schema::validate_fields(&meta.name, &meta.fields)?;
    let params: HashMap<_,_> = values.iter().map(|(k,v)| (k.clone(),v.clone())).collect();
    schema::bind_fields(&meta.name, &meta.fields, &params)?;
    let mut pairs = Vec::new();
    for (key,value) in values {
        if value.is_empty() || value.len() > 2048 || value.contains('"') || value.chars().any(char::is_control) {
            return Err(format!("Field {key} cannot be represented as a literal component argument"));
        }
        pairs.push(format!("{key}=\"{value}\""));
    }
    let invocation = format!("@component[{}]{{{}}}",meta.name,pairs.join(", "));
    match components::parse_invocation(&invocation)? {
        Block::Component { name, params: parsed } if name == meta.name && parsed == params => Ok(invocation),
        _ => Err("Component invocation did not round-trip".into()),
    }
}

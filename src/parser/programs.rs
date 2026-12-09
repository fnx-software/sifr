//! Script component API v1: explicitly enabled local, bounded Rhai programs
//! that produce existing semantic blocks. No host I/O functions, imports,
//! arbitrary markup, native libraries, or access to the layout/renderer.
use std::collections::{BTreeMap, HashMap, HashSet};
use std::hash::{Hash, Hasher};
use std::fs::{self, File};
use std::io::Read;
use std::path::{Path, PathBuf};
use rhai::{Array, AST, Dynamic, Engine, ImmutableString, Map, OptimizationLevel, Scope, INT};
use serde::Deserialize;
use super::{Block, GridSpec, RichSpan, plain_text};
use super::components::{valid_name, ComponentDefinition};
use super::design::{self, FrameSpec, ObjectStyle, PathCommand, Styles, VectorPath, VectorSpec};
use crate::plugin::PluginRegistry;
use super::schema::{self, ComponentKind, ComponentMetadata, Fields, FieldDefinition, InputValue};

pub(crate) const MAX_SCRIPT: usize = 64 * 1024;
pub(crate) type ScriptDigests = BTreeMap<PathBuf, u64>;

pub(crate) fn script_digest(bytes: &[u8]) -> u64 {
    let mut hash = std::collections::hash_map::DefaultHasher::new();
    bytes.hash(&mut hash);
    hash.finish()
}
const MAX_CALLS: usize = 256;
const MAX_CALL_TEXT: usize = 64 * 1024;
const MAX_TOTAL_TEXT: usize = 2 * 1024 * 1024;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Definition {
    api: u32,
    file: String,
    parameters: Option<Vec<String>>,
    fields: Option<Fields>,
    title: Option<String>,
    description: Option<String>,
    version: Option<String>,
}

pub(super) struct Program {
    root: PathBuf,
    file: String,
    pub(super) metadata: ComponentMetadata,
}

impl Definition {
    pub(super) fn resolve(self, name: &str, root: &Path) -> Result<Program, String> {
        if !matches!(self.api, 1 | 2) || !valid_name(name) {
            return Err(format!("Invalid API version/name for script component {name}"));
        }
        let fields = match (self.parameters, self.fields) {
            (Some(parameters), None) => {
                let mut keys = HashSet::new();
                if parameters.len() > schema::MAX_FIELDS
                    || parameters.iter().any(|key| !valid_name(key) || !keys.insert(key.clone())) {
                    return Err(format!("Invalid parameters for script component {name}"));
                }
                parameters.into_iter().map(|key| (key, FieldDefinition::legacy(None))).collect()
            }
            (None, Some(fields)) => fields,
            _ => return Err(format!("Script component {name} must declare exactly one of parameters or fields")),
        };
        schema::validate_fields(name, &fields)?;
        schema::validate_metadata(self.title.as_deref(), self.description.as_deref(), self.version.as_deref())?;
        if self.file.len() > 240 || !self.file.ends_with(".rhai")
            || !self.file.split('/').all(|part| {
                !part.is_empty() && !part.starts_with('.') && !part.ends_with('.')
                    && part.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-'))
            })
        {
            return Err(format!("Script component {name} requires a portable relative .rhai path"));
        }
        Ok(Program {
            root: root.to_owned(), file: self.file,
            metadata: ComponentMetadata {
                name: name.to_owned(), kind: ComponentKind::Programmable, api: self.api,
                title: self.title, description: self.description, version: self.version, fields,
            },
        })
    }
}

fn script_path(program: &Program) -> Result<PathBuf, String> {
    let mut path = program.root.clone();
    for part in program.file.split('/') {
        path.push(part);
        let metadata = fs::symlink_metadata(&path)
            .map_err(|e| format!("Cannot inspect component script {}: {e}", path.display()))?;
        if metadata.file_type().is_symlink() {
            return Err("Component script paths cannot contain symlinks".into());
        }
    }
    let canonical = fs::canonicalize(&path).map_err(|e| e.to_string())?;
    if !canonical.starts_with(&program.root) || !fs::metadata(&canonical).map_err(|e| e.to_string())?.is_file() {
        return Err("Component script must be a regular file within its data directory".into());
    }
    Ok(canonical)
}

fn read_script(path: &Path) -> Result<String, String> {
    let mut bytes = Vec::new();
    File::open(path).map_err(|e| e.to_string())?.take(MAX_SCRIPT as u64 + 1)
        .read_to_end(&mut bytes).map_err(|e| e.to_string())?;
    if bytes.len() > MAX_SCRIPT { return Err("Component script exceeds 64 KiB".into()); }
    String::from_utf8(bytes).map_err(|_| "Component script must be UTF-8".into())
}

pub(super) struct Runtime {
    engine: Engine,
    scripts: HashMap<(PathBuf,u32), AST>,
    sources: HashMap<PathBuf,String>,
    digests: ScriptDigests,
    calls: usize,
    total_text: usize,
}

impl Runtime {
    pub(super) fn new() -> Self {
        let mut engine = Engine::new();
        // Avoid work at optimization time; runtime limits remain active.
        engine.set_optimization_level(OptimizationLevel::None);
        engine.set_max_operations(50_000);
        engine.set_max_call_levels(16);
        engine.set_max_expr_depths(32, 32);
        engine.set_max_variables(128);
        engine.set_max_functions(32);
        engine.set_max_string_size(8192);
        engine.set_max_array_size(128);
        engine.set_max_map_size(64);
        engine.set_max_strings_interned(256);
        // Module loading and timestamps are disabled at compile time.
        // No application, filesystem, process or network APIs are registered.
        for symbol in ["eval", "import", "export", "print", "debug"] {
            engine.disable_symbol(symbol);
        }
        engine.on_print(|_| {});
        engine.on_debug(|_, _, _| {});
        Self { engine, scripts: HashMap::new(), sources: HashMap::new(), digests: ScriptDigests::new(), calls: 0, total_text: 0 }
    }

    pub(super) fn into_digests(self) -> ScriptDigests { self.digests }

    pub(super) fn expand(&mut self, name: &str, program: &Program,
        params: &HashMap<String, String>, watched: &mut Vec<PathBuf>, styles: &Styles) -> Result<Vec<Block>, String> {
        self.calls += 1;
        if self.calls > MAX_CALLS { return Err("Document exceeds 256 script component invocations".into()); }
        let values = schema::bind_fields(name, &program.metadata.fields, params)?;
        let path = script_path(program)?;
        // Rhai counts nested entries cumulatively. API v2 needs a larger but
        // finite aggregate value budget; the decoder still enforces every
        // per-node field/geometry limit and document-wide output budget.
        let api=program.metadata.api;
        self.engine.set_max_map_size(if api==2 { 2048 } else { 64 });
        self.engine.set_max_array_size(if api==2 { 2048 } else { 128 });
        if !self.sources.contains_key(&path) {
            let source=read_script(&path)?;
            self.digests.insert(path.clone(),script_digest(source.as_bytes()));
            self.sources.insert(path.clone(),source);
        }
        let key=(path.clone(),api);
        if !self.scripts.contains_key(&key) {
            let ast=self.engine.compile(&self.sources[&path]).map_err(|e|format!("Script component {name}: {e}"))?;
            self.scripts.insert(key.clone(),ast);
        }
        let mut args = Map::new();
        // No shared scope or host I/O/randomness/time APIs: identical script bytes
        // and bound inputs expand to identical semantic blocks on this engine build.
        for (key, value) in values {
            let value = match value {
                InputValue::String(value) => Dynamic::from(value),
                InputValue::Integer(value) => Dynamic::from(value as INT),
                InputValue::Number(value) => Dynamic::from(value),
                InputValue::Boolean(value) => Dynamic::from(value),
                InputValue::Missing => Dynamic::UNIT,
            };
            args.insert(key.as_str().into(), value);
        }
        let mut scope = Scope::new();
        scope.push_constant("args", args);
        let result: Array = self.engine.eval_ast_with_scope(&mut scope, &self.scripts[&key])
            .map_err(|e| format!("Script component {name}: {e}"))?;
        let mut budget = MAX_CALL_TEXT.min(MAX_TOTAL_TEXT.saturating_sub(self.total_text));
        let initial = budget;
        let blocks = decode_blocks(result, &mut budget, program.metadata.api, styles, 0)
            .map_err(|e| format!("Script component {name}: {e}"))?;
        self.total_text += initial - budget;
        watched.push(path);
        Ok(blocks)
    }
}

fn map(value: Dynamic) -> Result<Map, String> {
    value.try_cast::<Map>().ok_or_else(|| "Expected an object map".into())
}
fn array(value: Dynamic, min: usize, max: usize) -> Result<Array, String> {
    let values = value.try_cast::<Array>().ok_or("Expected an array")?;
    if !(min..=max).contains(&values.len()) {
        return Err(format!("Array requires {min}–{max} items"));
    }
    Ok(values)
}
fn take(object: &mut Map, key: &str) -> Result<Dynamic, String> {
    object.remove(key).ok_or_else(|| format!("Missing field {key}"))
}
fn text(value: Dynamic) -> Result<String, String> {
    value.try_cast::<ImmutableString>().map(|s| s.to_string()).ok_or_else(|| "Expected string".into())
}
fn integer(value: Dynamic, min: INT, max: INT) -> Result<INT, String> {
    let n = value.try_cast::<INT>().ok_or("Expected integer")?;
    if !(min..=max).contains(&n) { return Err(format!("Integer must be in {min}..={max}")); }
    Ok(n)
}
fn flag(object: &mut Map, key: &str) -> Result<bool, String> {
    match object.remove(key) {
        Some(value) => value.try_cast::<bool>().ok_or_else(|| format!("{key} must be boolean")),
        None => Ok(false),
    }
}
fn finish(object: Map) -> Result<(), String> {
    if let Some(key) = object.keys().next() { Err(format!("Unknown output field {key}")) }
    else { Ok(()) }
}

fn spans(value: Dynamic, budget: &mut usize) -> Result<Vec<RichSpan>, String> {
    let mut result = Vec::new();
    for value in array(value, 1, 32)? {
        let span = if value.is::<ImmutableString>() {
            RichSpan::plain(text(value)?)
        } else {
            let mut object = map(value)?;
            let mut span = RichSpan::plain(text(take(&mut object, "text")?)?);
            span.bold = flag(&mut object, "bold")?;
            span.italic = flag(&mut object, "italic")?;
            if let Some(color) = object.remove("color") {
                let rgb = array(color, 3, 3)?;
                let mut channels = [0; 3];
                for (i, channel) in rgb.into_iter().enumerate() {
                    channels[i] = integer(channel, 0, 255)? as u8;
                }
                span.foreground = Some(channels);
            }
            finish(object)?;
            span
        };
        // Output is literal text, not new source or references.
        if span.text.len() > 2048 || span.text.chars().any(char::is_control)
            || span.text.contains(r"\ref{") || span.text.contains("[^")
        {
            return Err("Script text must be single-line literal text (max 2048 bytes per span; no references)".into());
        }
        *budget = budget.checked_sub(span.text.len()).ok_or("Script output text budget exceeded")?;
        result.push(span);
    }
    if plain_text(&result).trim().is_empty() { return Err("Script text cannot be empty".into()); }
    Ok(result)
}

fn cells(value: Dynamic, min: usize, max: usize, budget: &mut usize) -> Result<Vec<Vec<RichSpan>>, String> {
    array(value, min, max)?.into_iter().map(|cell| spans(cell, budget)).collect()
}

fn decode_blocks(values: Array, budget: &mut usize, api: u32, styles: &Styles, depth: usize) -> Result<Vec<Block>, String> {
    if depth >= design::MAX_DEPTH { return Err("Script container nesting exceeds 8".into()); }
    if values.is_empty() || values.len() > 32 { return Err("Script must return 1–32 blocks".into()); }
    let mut blocks = Vec::with_capacity(values.len());
    for value in values {
        let mut object = map(value)?;
        let kind = text(take(&mut object, "kind")?)?;
        let block = match kind.as_str() {
            "paragraph" => Block::Paragraph(spans(take(&mut object, "spans")?, budget)?),
            "heading" => {
                let level = integer(take(&mut object, "level")?, 1, if api==2 {6}else{5})? as u8;
                Block::Heading { level, spans: spans(take(&mut object, "spans")?, budget)?, anchor: None }
            }
            "grid" => {
                let columns = integer(take(&mut object, "columns")?, 1, 4)? as u8;
                let gap = integer(take(&mut object, "gap")?, 0, 72)? as f32;
                let cells = cells(take(&mut object, "cells")?, 1, 64, budget)?;
                let grid = GridSpec { columns, gap, cells };
                grid.validate()?;
                Block::Grid(grid)
            }
            "table" => {
                let headers = cells(take(&mut object, "headers")?, 1, 8, budget)?;
                let mut rows = Vec::new();
                for row in array(take(&mut object, "rows")?, 1, 32)? {
                    rows.push(cells(row, headers.len(), headers.len(), budget)?);
                }
                Block::Table { headers, rows }
            }
            "component" if api == 2 => {
                let name = text(take(&mut object, "name")?)?;
                if !valid_name(&name) { return Err("Invalid nested component name".into()); }
                let args = map(take(&mut object, "args")?)?;
                if args.len() > schema::MAX_FIELDS { return Err("Too many nested arguments".into()); }
                let mut params = HashMap::new();
                for (key, value) in args {
                    let value = literal(value)?;
                    if !valid_name(key.as_str()) || value.is_empty() || value.len()>2048 || value.chars().any(char::is_control) {
                        return Err("Invalid nested component argument".into());
                    }
                    *budget = budget.checked_sub(value.len()).ok_or("Script output text budget exceeded")?;
                    params.insert(key.to_string(), value);
                }
                Block::Component { name, params }
            }
            "container" | "frame" if api == 2 => {
                let style = match object.remove("style") {
                    Some(value) => {
                        let name = text(value)?;
                        styles.get(&name).cloned().ok_or_else(|| format!("Unknown object style: {name}"))?
                    }
                    None => ObjectStyle::default(),
                };
                let columns = match object.remove("columns") { Some(v) => integer(v,1,4)? as u8, None=>1 };
                let children = decode_blocks(array(take(&mut object,"children")?,1,32)?, budget, api, styles, depth+1)?;
                Block::Frame(FrameSpec { style, columns, children })
            }
            "vector" | "svg" if api == 2 => Block::Vector(decode_vector(&mut object, budget)?),
            _ => return Err(format!("Unsupported script output block {kind} for API {api}")),
        };
        finish(object)?;
        blocks.push(block);
    }
    Ok(blocks)
}


fn literal(value: Dynamic) -> Result<String, String> {
    if value.is::<ImmutableString>() { text(value) }
    else if value.is::<INT>() { Ok(value.cast::<INT>().to_string()) }
    else if value.is::<bool>() { Ok(value.cast::<bool>().to_string()) }
    else if value.is::<rhai::FLOAT>() {
        let n = value.cast::<rhai::FLOAT>();
        if !n.is_finite() { return Err("Nonfinite nested argument".into()); }
        Ok(n.to_string())
    } else { Err("Nested argument must be a string, integer, number or boolean".into()) }
}

fn coordinate(value: Dynamic) -> Result<f32, String> {
    let n = if value.is::<INT>() { value.cast::<INT>() as f64 }
        else { value.try_cast::<rhai::FLOAT>().ok_or("Expected numeric coordinate")? };
    if !n.is_finite() || !(-4096.0..=4096.0).contains(&n) { return Err("Vector number is outside bounded range".into()); }
    Ok(n as f32)
}

fn rgb(value: Dynamic) -> Result<[u8;3], String> {
    let mut result = [0;3];
    for (i, v) in array(value,3,3)?.into_iter().enumerate() { result[i] = integer(v,0,255)? as u8; }
    Ok(result)
}

fn decode_vector(object: &mut Map, budget: &mut usize) -> Result<VectorSpec,String> {
    let width = coordinate(take(object,"width")?)?;
    let height = coordinate(take(object,"height")?)?;
    let alt = text(take(object,"alt")?)?;
    *budget = budget.checked_sub(alt.len()).ok_or("Script output text budget exceeded")?;
    if let Some(source)=object.remove("source") {
        let source=text(source)?;
        *budget=budget.checked_sub(source.len()).ok_or("Script output text budget exceeded")?;
        return design::parse_svg_xml(&source,width,height,alt);
    }
    let mut paths = Vec::new();
    for value in array(take(object,"paths")?,1,design::MAX_PATHS)? {
        let mut path = map(value)?;
        let kind = text(take(&mut path,"kind")?)?;
        let fill = path.remove("fill").map(rgb).transpose()?;
        let stroke = path.remove("stroke").map(rgb).transpose()?;
        let stroke_width = path.remove("stroke_width").map(coordinate).transpose()?.unwrap_or(if stroke.is_some(){1.0}else{0.0});
        let opacity = path.remove("opacity").map(coordinate).transpose()?.unwrap_or(1.0);
        let mut n = |key| coordinate(take(&mut path,key)?);
        let commands = match kind.as_str() {
            "rect" => {
                let (x,y,w,h) = (n("x")?,n("y")?,n("width")?,n("height")?);
                if w<=0.0 || h<=0.0 { return Err("Invalid rectangle size".into()); }
                design::rectangle(x,y,w,h)
            }
            "ellipse" | "circle" => {
                let (x,y) = (n("cx")?,n("cy")?);
                let (rx,ry) = if kind=="circle" { let r=n("r")?;(r,r) } else {(n("rx")?,n("ry")?)};
                if rx<=0.0 || ry<=0.0 { return Err("Invalid ellipse radius".into()); }
                design::ellipse(x,y,rx,ry)
            }
            "line" => {
                let (x1,y1,x2,y2)=(n("x1")?,n("y1")?,n("x2")?,n("y2")?);
                if stroke.is_none() || fill.is_some() || (x1==x2 && y1==y2) { return Err("Line requires a stroke and distinct endpoints".into()); }
                vec![PathCommand::Move(x1,y1),PathCommand::Line(x2,y2)]
            }
            "path" => {
                let d=text(take(&mut path,"d")?)?;
                *budget = budget.checked_sub(d.len()).ok_or("Script output text budget exceeded")?;
                design::parse_svg_path(&d)?
            }
            "polygon" => {
                let mut commands=Vec::new();
                for value in array(take(&mut path,"points")?,3,64)? {
                    let point=array(value,2,2)?;
                    let x=coordinate(point[0].clone())?;
                    let y=coordinate(point[1].clone())?;
                    commands.push(if commands.is_empty(){PathCommand::Move(x,y)}else{PathCommand::Line(x,y)});
                }
                commands.push(PathCommand::Close);
                commands
            }
            _ => return Err(format!("Unsupported vector shape: {kind}")),
        };
        finish(path)?;
        paths.push(VectorPath { commands,fill,stroke,stroke_width,opacity });
    }
    let vector=VectorSpec{width,height,alt,paths};
    vector.validate()?;
    Ok(vector)
}

/// All composition is host-side lowering, never interpreter callbacks or code
/// interpolation. Global budgets apply across scripts and nested invocations.
pub(super) struct Expander<'a> {
    components: &'a HashMap<String,ComponentDefinition>,
    scripts: &'a HashMap<String,Program>,
    styles: &'a Styles,
    registry: &'a PluginRegistry,
    watched: &'a mut Vec<PathBuf>,
    runtime: Option<Runtime>,
    stack: Vec<String>,
    nodes: usize,
    calls: usize,
    segments: usize,
    vector_pixels: u64,
    graphics: usize,
}

impl<'a> Expander<'a> {
    pub(super) fn new(components: &'a HashMap<String,ComponentDefinition>, scripts: &'a HashMap<String,Program>,
        styles: &'a Styles, registry: &'a PluginRegistry, watched: &'a mut Vec<PathBuf>) -> Self {
        Self { components,scripts,styles,registry,watched,runtime:None,stack:Vec::new(),nodes:0,calls:0,segments:0,vector_pixels:0,graphics:0 }
    }

    pub(super) fn expand(&mut self, block: Block, output: &mut Vec<Block>) -> Result<(),String> {
        self.lower(block,output,0)
    }

    pub(super) fn into_digests(self) -> ScriptDigests {
        self.runtime.map(Runtime::into_digests).unwrap_or_default()
    }

    fn lower(&mut self, block: Block, output: &mut Vec<Block>, depth: usize) -> Result<(),String> {
        if depth > design::MAX_DEPTH { return Err("Component composition exceeds depth 8".into()); }
        if depth>0 {
            self.nodes+=1;
            if self.nodes>4096 { return Err("Expanded component node budget exceeded".into()); }
        }
        match block {
            Block::Component { name,params } => {
                self.calls+=1;
                if self.calls>1024 { return Err("Component invocation budget exceeded".into()); }
                if self.stack.contains(&name) { return Err(format!("Component cycle: {} -> {name}", self.stack.join(" -> "))); }
                self.stack.push(name.clone());
                let blocks = if let Some(def)=self.components.get(&name) {
                    vec![def.expand(&name,&params,self.styles)?]
                } else if let Some(program)=self.scripts.get(&name) {
                    if !self.registry.allows_script_components() {
                        return Err(format!("Script component {name} requires explicit --allow-scripts (trusted project only)"));
                    }
                    self.runtime.get_or_insert_with(Runtime::new).expand(&name,program,&params,self.watched,self.styles)?
                } else { return Err(format!("Unknown component: {name}")); };
                for child in blocks { self.lower(child,output,depth+1)?; }
                self.stack.pop();
            }
            Block::Frame(mut frame) => {
                let mut children=Vec::new();
                for child in frame.children { self.lower(child,&mut children,depth+1)?; }
                frame.children=children;
                frame.validate(0)?;
                output.push(Block::Frame(frame));
            }
            Block::Vector(vector) => {
                vector.validate()?;
                self.segments+=vector.paths.iter().map(|p|p.commands.len()).sum::<usize>();
                self.graphics+=1;
                self.vector_pixels+=((vector.width*2.0).ceil() as u64)*((vector.height*2.0).ceil() as u64);
                if self.segments>32768 || self.graphics>256 || self.vector_pixels>32_000_000 {
                    return Err("Document vector geometry/raster budget exceeded".into());
                }
                output.push(Block::Vector(vector));
            }
            other=>output.push(other),
        }
        Ok(())
    }
}

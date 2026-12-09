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
use super::components::valid_name;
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
        if self.api != 1 || !valid_name(name) {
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
    scripts: HashMap<PathBuf, AST>,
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
        Self { engine, scripts: HashMap::new(), digests: ScriptDigests::new(), calls: 0, total_text: 0 }
    }

    pub(super) fn into_digests(self) -> ScriptDigests { self.digests }

    pub(super) fn expand(&mut self, name: &str, program: &Program,
        params: &HashMap<String, String>, watched: &mut Vec<PathBuf>) -> Result<Vec<Block>, String> {
        self.calls += 1;
        if self.calls > MAX_CALLS { return Err("Document exceeds 256 script component invocations".into()); }
        let values = schema::bind_fields(name, &program.metadata.fields, params)?;
        let path = script_path(program)?;
        if !self.scripts.contains_key(&path) {
            let source = read_script(&path)?;
            let ast = self.engine.compile(&source).map_err(|e| format!("Script component {name}: {e}"))?;
            self.digests.insert(path.clone(), script_digest(source.as_bytes()));
            self.scripts.insert(path.clone(), ast);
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
        let result: Array = self.engine.eval_ast_with_scope(&mut scope, &self.scripts[&path])
            .map_err(|e| format!("Script component {name}: {e}"))?;
        let mut budget = MAX_CALL_TEXT.min(MAX_TOTAL_TEXT.saturating_sub(self.total_text));
        let initial = budget;
        let blocks = decode_blocks(result, &mut budget)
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

fn decode_blocks(values: Array, budget: &mut usize) -> Result<Vec<Block>, String> {
    if values.is_empty() || values.len() > 32 { return Err("Script must return 1–32 blocks".into()); }
    let mut blocks = Vec::with_capacity(values.len());
    for value in values {
        let mut object = map(value)?;
        let kind = text(take(&mut object, "kind")?)?;
        let block = match kind.as_str() {
            "paragraph" => Block::Paragraph(spans(take(&mut object, "spans")?, budget)?),
            "heading" => {
                let level = integer(take(&mut object, "level")?, 1, 5)? as u8;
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
            _ => return Err(format!("Unsupported script output block {kind}; use paragraph, heading, grid or table")),
        };
        finish(object)?;
        blocks.push(block);
    }
    Ok(blocks)
}

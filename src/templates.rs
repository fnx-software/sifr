//! Starter packs are ordinary source files, not an alternative rendering engine.
//! Local packs are explicitly selected, bounded, and copied without executing
//! code or overwriting an existing destination.
use serde::Deserialize;
use std::collections::{HashMap, HashSet};
use std::fs::{self, File, OpenOptions};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

const MAX_FILES: usize = 128;
const MAX_FILE: usize = 16 * 1024 * 1024;
const MAX_TOTAL: usize = 32 * 1024 * 1024;
const MAX_MANIFEST: usize = 64 * 1024;

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Manifest {
    pub schema: u32,
    pub id: String,
    pub title: String,
    pub description: String,
    pub entry: String,
    pub formats: Vec<String>,
    pub files: Vec<String>,
}

struct Builtin {
    manifest: &'static str,
    files: &'static [(&'static str, &'static [u8])],
}

macro_rules! pack {
    ($id:literal; $($file:literal),+ $(,)?) => {
        Builtin {
            manifest: include_str!(concat!("../templates/", $id, "/template.toml")),
            files: &[$(($file, include_bytes!(concat!("../templates/", $id, "/", $file)).as_slice())),+],
        }
    };
}

const BUILTINS: &[Builtin] = &[
    pack!("novel"; "chapters/01.sifr", "chapters/02.sifr", "data.toml", "main.sifr", "theme.toml"),
    pack!("rpg"; "data.toml", "main.sifr", "theme.toml"),
    pack!("report"; "main.sifr", "theme.toml"),
    pack!("invoice"; "main.sifr", "theme.toml"),
    pack!("interactive-book"; "main.sifr", "theme.toml"),
    pack!("ebook"; "data.toml", "main.sifr", "theme.toml"),
    pack!("static-site"; "main.sifr", "theme.toml"),
    pack!("documentation"; "main.sifr", "theme.toml"),
    pack!("exam"; "main.sifr", "theme.toml"),
    pack!("math"; "main.sifr", "theme.toml"),
    pack!("gamebook"; "main.sifr", "theme.toml"),
];

fn portable_path(path: &str) -> bool {
    if path.is_empty() || path.len() > 240 { return false; }
    path.split('/').all(|part| {
        let stem = part.split('.').next().unwrap_or("").to_ascii_uppercase();
        let device = matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL")
            || (stem.len() == 4 && (stem.starts_with("COM") || stem.starts_with("LPT"))
                && matches!(stem.as_bytes()[3], b'0'..=b'9'));
        !part.is_empty() && part.len() <= 96 && !part.starts_with('.')
            && !part.ends_with('.') && !device
            && part.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-'))
    })
}

impl Manifest {
    fn parse(raw: &str) -> Result<Self, String> {
        if raw.len() > MAX_MANIFEST { return Err("Template manifest exceeds 64 KiB".into()); }
        let manifest: Self = toml::from_str(raw).map_err(|e| format!("Invalid template manifest: {e}"))?;
        manifest.validate()?;
        Ok(manifest)
    }

    fn validate(&self) -> Result<(), String> {
        if self.schema != 1 { return Err("Unsupported template schema; expected 1".into()); }
        if self.id.is_empty() || self.id.len() > 48 || !self.id.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-') {
            return Err("Template ID must contain lowercase letters, digits or hyphens".into());
        }
        for text in [&self.title, &self.description] {
            if text.trim().is_empty() || text.len() > 512 || text.chars().any(char::is_control) {
                return Err("Invalid template title or description".into());
            }
        }
        let mut formats = HashSet::new();
        if self.formats.is_empty() || self.formats.iter().any(|format|
            !matches!(format.as_str(), "pdf" | "png" | "html" | "epub" | "docx") || !formats.insert(format)) {
            return Err("Template formats must be distinct supported export names".into());
        }
        if self.files.is_empty() || self.files.len() > MAX_FILES {
            return Err("Template must list 1–128 source files".into());
        }
        let mut paths = HashSet::new();
        for path in &self.files {
            let extension = Path::new(path).extension().and_then(|s| s.to_str()).unwrap_or("").to_ascii_lowercase();
            if !portable_path(path) || path.eq_ignore_ascii_case("template.toml")
                || !matches!(extension.as_str(), "sifr" | "toml" | "png" | "jpg" | "jpeg" | "md" | "txt" | "rhai")
                || !paths.insert(path.to_ascii_lowercase()) {
                return Err(format!("Unsafe, duplicate or unsupported template file: {path}"));
            }
        }
        // Reject case-folded collisions and file/directory prefix conflicts
        // on all platforms, including Windows and macOS.
        for path in &paths {
            let mut parent = path.as_str();
            while let Some((prefix, _)) = parent.rsplit_once('/') {
                if paths.contains(prefix) { return Err(format!("Template file conflicts with directory: {prefix}")); }
                parent = prefix;
            }
        }
        if !self.entry.ends_with(".sifr") || !self.files.contains(&self.entry) {
            return Err("Template entry must be a listed .sifr file".into());
        }
        Ok(())
    }
}

/// Inspect the embedded starter catalog without loading fonts or documents.
pub fn list() -> Result<Vec<Manifest>, String> {
    BUILTINS.iter().map(|pack| Manifest::parse(pack.manifest)).collect()
}

fn read_regular(root: &Path, relative: &str, maximum: usize) -> Result<Vec<u8>, String> {
    if !portable_path(relative) { return Err(format!("Unsafe template path: {relative}")); }
    let mut path = root.to_path_buf();
    for part in relative.split('/') {
        path.push(part);
        let metadata = fs::symlink_metadata(&path).map_err(|e| format!("Cannot read {}: {e}", path.display()))?;
        if metadata.file_type().is_symlink() {
            return Err(format!("Template symlinks are not supported: {}", path.display()));
        }
    }
    let canonical = fs::canonicalize(&path).map_err(|e| e.to_string())?;
    if !canonical.starts_with(root) || !fs::metadata(&canonical).map_err(|e| e.to_string())?.is_file() {
        return Err(format!("Template source must be a regular file: {}", path.display()));
    }
    let mut data = Vec::new();
    File::open(canonical).map_err(|e| e.to_string())?.take(maximum as u64 + 1)
        .read_to_end(&mut data).map_err(|e| e.to_string())?;
    if data.len() > maximum { return Err(format!("Template source exceeds size limit: {relative}")); }
    Ok(data)
}

fn publish(manifest: &Manifest, raw: &str, files: &HashMap<String, Vec<u8>>, destination: &Path) -> Result<PathBuf, String> {
    if files.len() != manifest.files.len() || manifest.files.iter().any(|path| !files.contains_key(path)) {
        return Err("Template manifest and payload do not match".into());
    }
    let mut total = raw.len();
    for bytes in files.values() {
        if bytes.len() > MAX_FILE { return Err("Template file exceeds 16 MiB".into()); }
        total = total.checked_add(bytes.len()).ok_or("Template size overflow")?;
        if total > MAX_TOTAL { return Err("Template exceeds 32 MiB total".into()); }
    }
    let parent = destination.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or(Path::new("."));
    let name = destination.file_name().ok_or("Destination must name a new project directory")?;
    let root = fs::canonicalize(parent).map_err(|e| format!("Destination parent must exist: {e}"))?.join(name);
    // Exclusive directory creation fails for existing files, directories
    // and symlinks. Never merge into an existing project.
    fs::create_dir(&root).map_err(|e| format!("Cannot create new project {}: {e}", root.display()))?;
    let result = (|| -> Result<PathBuf, String> {
        let write = |path: &Path, bytes: &[u8]| -> Result<(), String> {
            if let Some(parent) = path.parent() { fs::create_dir_all(parent).map_err(|e| e.to_string())?; }
            OpenOptions::new().write(true).create_new(true).open(path)
                .and_then(|mut file| file.write_all(bytes))
                .map_err(|e| format!("Cannot write {}: {e}", path.display()))
        };
        write(&root.join("template.toml"), raw.as_bytes())?;
        for path in &manifest.files { write(&root.join(path), &files[path])?; }
        Ok(root.join(&manifest.entry))
    })();
    if result.is_err() {
        // Only the directory exclusively created by this invocation.
        // Like the CLI's other local operations, this assumes no hostile
        // concurrent modifications of the selected destination parent.
        let _ = fs::remove_dir_all(&root);
    }
    result
}

/// Copy an embedded, versioned starter into an exclusively new directory.
pub fn create_builtin(id: &str, destination: &Path) -> Result<PathBuf, String> {
    for pack in BUILTINS {
        let manifest = Manifest::parse(pack.manifest)?;
        if manifest.id == id {
            let files = pack.files.iter().map(|(name, data)| ((*name).to_owned(), data.to_vec())).collect();
            return publish(&manifest, pack.manifest, &files, destination);
        }
    }
    Err(format!("Unknown template {id:?}; run sifr templates"))
}

/// Copy a user-selected local template. This does not execute, parse, render,
/// or download any source; normal trusted-local compilation happens later.
pub fn create_local(source: &Path, destination: &Path) -> Result<PathBuf, String> {
    let root = fs::canonicalize(source).map_err(|e| format!("Cannot open template directory: {e}"))?;
    if !root.is_dir() { return Err("Template source must be a directory".into()); }
    let raw = String::from_utf8(read_regular(&root, "template.toml", MAX_MANIFEST)?)
        .map_err(|_| "Template manifest must be UTF-8")?;
    let manifest = Manifest::parse(&raw)?;
    let mut files = HashMap::new();
    let mut remaining = MAX_TOTAL - raw.len();
    for path in &manifest.files {
        let bytes = read_regular(&root, path, remaining.min(MAX_FILE))?;
        remaining -= bytes.len();
        files.insert(path.clone(), bytes);
    }
    publish(&manifest, &raw, &files, destination)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn manifest_paths_are_portable_and_bounded() {
        for bad in ["../x.sifr", "/x.sifr", "a//x.sifr", "a/../x.sifr", "a\\x.sifr",
            "C:x.sifr", ".hidden/x.sifr", "NUL.txt", "foo/COM1.toml", "a./x.sifr", "x.sifr "] {
            assert!(!portable_path(bad), "{bad}");
        }
        for good in ["main.sifr", "chapters/01.sifr", "assets/cover-image.png"] {
            assert!(portable_path(good), "{good}");
        }
    }

    #[test]
    fn catalog_ids_and_payloads_are_unique_and_valid() {
        let mut ids = HashSet::new();
        for pack in BUILTINS {
            let manifest = Manifest::parse(pack.manifest).unwrap();
            assert!(ids.insert(manifest.id.clone()));
            assert_eq!(manifest.files.len(), pack.files.len());
            assert!(manifest.files.iter().all(|path| pack.files.iter().any(|(name, _)| *name == path.as_str())));
        }
        assert_eq!(ids.len(), 11);
    }
}

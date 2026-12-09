use crate::parser::scope::{LoadScope, MAX_TEXT};
use serde::Serialize;
use std::{fs, path::{Component, Path, PathBuf}};

const MAX_DIRECTORY_ENTRIES: usize = 2048;
const MAX_EDITABLE_FILES: usize = 256;

#[derive(Clone, Debug, Serialize)]
pub struct ProjectInfo {
    pub name: String,
    pub entry: String,
    pub files: Vec<String>,
}

#[derive(Clone, Debug, Serialize)]
pub struct TextFile {
    pub path: String,
    pub text: String,
}

/// Root is the directory of an explicitly selected .sifr entry.
#[derive(Clone)]
pub struct Project {
    root: PathBuf,
    entry: PathBuf,
}

fn text_extension(path: &Path) -> bool {
    matches!(path.extension().and_then(|s|s.to_str()), Some("sifr" | "toml" | "rhai" | "md" | "txt"))
}

fn relative_name(path: &Path) -> Result<String,String> {
    path.components().map(|part| match part {
        Component::Normal(name) => name.to_str().map(str::to_owned).ok_or("Non-UTF-8 project filename".to_owned()),
        _ => Err("Invalid relative project filename".into()),
    }).collect::<Result<Vec<_>,_>>().map(|parts| parts.join("/"))
}

impl Project {
    pub fn open(entry: &Path) -> Result<Self,String> {
        if entry.extension().and_then(|v|v.to_str()) != Some("sifr") {
            return Err("Choose a .sifr entry file".into());
        }
        let parent = entry.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or(Path::new("."));
        let root = fs::canonicalize(parent).map_err(|e|e.to_string())?;
        let entry = root.join(entry.file_name().ok_or("Missing entry filename")?);
        LoadScope::project(root.clone()).text(&entry)?;
        Ok(Self {root,entry})
    }

    pub(crate) fn root(&self) -> &Path { &self.root }
    pub(crate) fn entry(&self) -> &Path { &self.entry }

    pub(super) fn editable_path(&self, relative: &str) -> Result<PathBuf,String> {
        let path=Path::new(relative);
        if relative.is_empty() || relative.len()>1024 || relative.contains('\\') ||
            relative.split('/').any(|part|part.is_empty() || part.starts_with('.')) ||
            path.components().any(|p|!matches!(p, Component::Normal(_))) || !text_extension(path) {
            return Err("Choose a relative editable project file".into());
        }
        LoadScope::project(self.root.clone()).regular(&self.root.join(path))
    }

    pub fn info(&self) -> Result<ProjectInfo,String> {
        let mut files = Vec::new();
        let mut dirs = vec![(self.root.clone(),0usize)];
        let mut visited=0;
        while let Some((dir,depth))=dirs.pop() {
            for item in fs::read_dir(dir).map_err(|e|e.to_string())? {
                let item=item.map_err(|e|e.to_string())?;
                visited+=1;
                if visited>MAX_DIRECTORY_ENTRIES {return Err("Project file tree exceeds 2048 entries".into());}
                let name=item.file_name();
                let Some(name)=name.to_str() else {continue};
                if name.starts_with('.') || matches!(name,"target"|"node_modules") {continue;}
                let ty=item.file_type().map_err(|e|e.to_string())?;
                if ty.is_symlink() {continue;}
                if ty.is_dir() {
                    if depth>=16 {return Err("Project file tree exceeds 16 nested directories".into());}
                    dirs.push((item.path(),depth+1));
                } else if ty.is_file() && text_extension(&item.path()) {
                    let name=relative_name(item.path().strip_prefix(&self.root).map_err(|_|"File outside project")?)?;
                    if self.editable_path(&name).is_ok() {files.push(name);}
                    if files.len()>MAX_EDITABLE_FILES {return Err("Project exceeds 256 editable files".into());}
                }
            }
        }
        files.sort();
        let entry=relative_name(self.entry.strip_prefix(&self.root).map_err(|_|"Entry outside project")?)?;
        if !files.contains(&entry) {return Err("Entry is not an editable project file".into());}
        Ok(ProjectInfo {
            name:self.root.file_name().and_then(|s|s.to_str()).unwrap_or("Project").to_owned(),
            entry,files,
        })
    }

    pub fn read(&self, relative: &str) -> Result<TextFile,String> {
        let (_,text)=LoadScope::project(self.root.clone()).text(&self.editable_path(relative)?)?;
        Ok(TextFile{path:relative.to_owned(),text})
    }

    /// Compare with the exact last-read bytes, not an mtime. Invalid source
    /// can be saved; a failed preview must not erase the user's work.
    /// This protects ordinary external edits, not concurrent hostile renames.
    pub fn save(&self, relative:&str, expected:&str, text:&str) -> Result<TextFile,String> {
        if text.len()>MAX_TEXT || expected.len()>MAX_TEXT {return Err("Editable file exceeds 1 MiB".into());}
        let path=self.editable_path(relative)?;
        let old=self.read(relative)?;
        if old.text!=expected {return Err("File changed on disk; reload before saving".into());}
        crate::renderer::write_atomic(&path,text.as_bytes(),&[])?;
        Ok(TextFile{path:relative.to_owned(),text:text.to_owned()})
    }
}

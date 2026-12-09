//! Optional project boundary for local Studio sessions. The trusted CLI
//! retains its existing path semantics. This is not an operating-system sandbox.
use std::fs::{self, File};
use std::io::Read;
use std::path::{Component, Path, PathBuf};

pub(crate) const MAX_TEXT: usize = 1024 * 1024;
const MAX_ASSETS: u64 = 32 * 1024 * 1024;
const MAX_ACCESSES: usize = 256;

pub(crate) struct LoadScope {
    root: Option<PathBuf>,
    reads: usize,
    text_bytes: usize,
    asset_bytes: u64,
    lorem_words: usize,
    draft: Option<(PathBuf, String)>,
}

impl LoadScope {
    pub(crate) fn trusted() -> Self {
        Self { root: None, reads: 0, text_bytes: 0, asset_bytes: 0, lorem_words: 0, draft: None }
    }

    pub(crate) fn project(root: PathBuf) -> Self {
        Self { root: Some(root), ..Self::trusted() }
    }

    pub(crate) fn with_draft(mut self, path: PathBuf, text: String) -> Self {
        self.draft = Some((path, text));
        self
    }

    pub(crate) fn bounded(&self) -> bool { self.root.is_some() }

    /// Check every path component before following it. Relative parent
    /// traversal within the selected project is permitted, never outside it.
    /// Reject symlinks and (on Unix) hardlinked files. This assumes a local
    /// filesystem without concurrent hostile renames between check and open.
    pub(crate) fn regular(&self, path: &Path) -> Result<PathBuf, String> {
        let Some(root) = &self.root else {
            return fs::canonicalize(path).map_err(|e| format!("Cannot find file {}: {e}", path.display()));
        };
        let relative = path.strip_prefix(root).map_err(|_| "Path outside selected project")?;
        let mut checked = root.clone();
        for part in relative.components() {
            match part {
                Component::CurDir => {}
                Component::ParentDir => {
                    if checked == *root { return Err("Path outside selected project".into()); }
                    checked.pop();
                }
                Component::Normal(name) => {
                    checked.push(name);
                    let meta = fs::symlink_metadata(&checked)
                        .map_err(|e| format!("Cannot inspect project path {}: {e}", checked.display()))?;
                    if meta.file_type().is_symlink() {
                        return Err("Project paths cannot contain symlinks".into());
                    }
                }
                _ => return Err("Invalid project path".into()),
            }
        }
        let canonical = fs::canonicalize(&checked).map_err(|e| e.to_string())?;
        if !canonical.starts_with(root) || canonical != checked {
            return Err("Project path escapes its canonical scope".into());
        }
        let meta = fs::metadata(&canonical).map_err(|e| e.to_string())?;
        if !meta.is_file() { return Err("Project path must name a regular file".into()); }
        #[cfg(unix)]
        {
            use std::os::unix::fs::MetadataExt;
            if meta.nlink() != 1 { return Err("Hardlinked project files are not allowed".into()); }
        }
        Ok(canonical)
    }

    fn access(&mut self) -> Result<(), String> {
        if self.bounded() {
            self.reads += 1;
            if self.reads > MAX_ACCESSES { return Err("Project exceeds 256 file accesses".into()); }
        }
        Ok(())
    }

    pub(crate) fn text(&mut self, path: &Path) -> Result<(PathBuf, String), String> {
        let path = self.regular(path)?;
        self.access()?;
        let raw = if self.bounded() {
            let remaining = MAX_TEXT.saturating_sub(self.text_bytes);
            let mut bytes = Vec::new();
            if let Some((draft_path, draft)) = &self.draft {
                if draft_path == &path {
                    if draft.len() > remaining { return Err("Project text exceeds the 1 MiB load budget".into()); }
                    bytes.extend_from_slice(draft.as_bytes());
                } else {
                    File::open(&path).map_err(|e| e.to_string())?.take(remaining as u64 + 1)
                        .read_to_end(&mut bytes).map_err(|e| e.to_string())?;
                }
            } else {
                File::open(&path).map_err(|e| e.to_string())?.take(remaining as u64 + 1)
                    .read_to_end(&mut bytes).map_err(|e| e.to_string())?;
            }
            if bytes.len() > remaining { return Err("Project text exceeds the 1 MiB load budget".into()); }
            self.text_bytes += bytes.len();
            String::from_utf8(bytes).map_err(|_| "Project text must be UTF-8")?
        } else {
            fs::read_to_string(&path).map_err(|e| format!("Cannot read {}: {e}", path.display()))?
        };
        Ok((path, raw))
    }

    pub(crate) fn asset(&mut self, path: &Path) -> Result<PathBuf, String> {
        let path = self.regular(path)?;
        self.access()?;
        if self.bounded() {
            self.asset_bytes = self.asset_bytes.saturating_add(fs::metadata(&path).map_err(|e| e.to_string())?.len());
            if self.asset_bytes > MAX_ASSETS { return Err("Project exceeds the 32 MiB image-input budget".into()); }
        }
        Ok(path)
    }

    pub(crate) fn check_parse(&self, depth: usize, blocks: usize) -> Result<(), String> {
        if self.bounded() && (depth > 16 || blocks > 8192) {
            return Err("Studio project exceeds include depth 16 or 8192 source blocks".into());
        }
        Ok(())
    }

    pub(crate) fn lorem(&mut self, words: usize) -> Result<(), String> {
        if self.bounded() {
            self.lorem_words = self.lorem_words.saturating_add(words);
            if self.lorem_words > 10_000 { return Err("Studio project exceeds 10000 generated lorem words".into()); }
        }
        Ok(())
    }
}

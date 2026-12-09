//! Same-directory staging with exclusive creation. No predictable .tmp.pdf
//! names, no writes through symlinks or hard links, and no partial single-file
//! output when generation fails.
use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

static NEXT: AtomicU64 = AtomicU64::new(0);

pub(crate) fn check_target(path: &Path, dependencies: &[PathBuf]) -> Result<(), String> {
    let parent = path.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or(Path::new("."));
    if !parent.is_dir() || path.file_name().is_none() {
        return Err(format!("Output must name a file in an existing directory: {}", path.display()));
    }
    match fs::symlink_metadata(path) {
        Ok(meta) => {
            if !meta.is_file() || meta.file_type().is_symlink() {
                return Err(format!("Output must be a regular file, not a symlink: {}", path.display()));
            }
            let canonical = fs::canonicalize(path).map_err(|e| e.to_string())?;
            for dependency in dependencies {
                if canonical == *dependency {
                    return Err(format!("Output would overwrite source dependency: {}", path.display()));
                }
                #[cfg(unix)]
                {
                    use std::os::unix::fs::MetadataExt;
                    if fs::metadata(dependency).is_ok_and(|source| source.dev() == meta.dev() && source.ino() == meta.ino()) {
                        return Err(format!("Output aliases a source dependency: {}", path.display()));
                    }
                }
            }
            Ok(())
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(format!("Cannot inspect output {}: {e}", path.display())),
    }
}

pub(super) struct StagedOutput {
    target: PathBuf,
    temporary: PathBuf,
    file: Option<File>,
    committed: bool,
}

impl StagedOutput {
    pub(super) fn new(target: &Path, dependencies: &[PathBuf]) -> Result<Self, String> {
        check_target(target, dependencies)?;
        let parent = target.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or(Path::new("."));
        let epoch = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_nanos();
        for _ in 0..64 {
            let temporary = parent.join(format!(".sifr-{}-{epoch}-{}.tmp", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed)));
            // create_new guarantees an existing file/symlink is not opened.
            match OpenOptions::new().read(true).write(true).create_new(true).open(&temporary) {
                Ok(file) => return Ok(Self { target: target.to_owned(), temporary, file: Some(file), committed: false }),
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(e) => return Err(format!("Cannot stage output {}: {e}", target.display())),
            }
        }
        Err("Could not create an exclusive staging file".into())
    }

    pub(super) fn file(&mut self) -> &mut File {
        self.file.as_mut().expect("staged output has not been sealed")
    }

    pub(super) fn seal(&mut self) -> Result<(), String> {
        if let Some(mut file) = self.file.take() {
            file.flush().map_err(|e| format!("Cannot flush staged output: {e}"))?;
            file.sync_all().map_err(|e| format!("Cannot sync staged output: {e}"))?;
        }
        Ok(())
    }

    pub(super) fn commit(mut self, dependencies: &[PathBuf]) -> Result<(), String> {
        self.seal()?;
        check_target(&self.target, dependencies)?;
        fs::rename(&self.temporary, &self.target)
            .map_err(|e| format!("Cannot save {}: {e}", self.target.display()))?;
        self.committed = true;
        Ok(())
    }
}

impl Drop for StagedOutput {
    fn drop(&mut self) {
        self.file.take();
        if !self.committed { let _ = fs::remove_file(&self.temporary); }
    }
}

pub(crate) fn write_atomic(path: &Path, bytes: &[u8], dependencies: &[PathBuf]) -> Result<(), String> {
    let mut output = StagedOutput::new(path, dependencies)?;
    output.file().write_all(bytes).map_err(|e| format!("Cannot write output: {e}"))?;
    output.commit(dependencies)
}

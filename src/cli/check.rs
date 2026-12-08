//! A real rendering check, not merely a syntax check. Exclusive disposable
//! directory prevents a check from publishing to or modifying project files.
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

static NEXT: AtomicU64 = AtomicU64::new(0);

pub(super) struct CheckDirectory(PathBuf);

impl CheckDirectory {
    pub(super) fn new() -> Result<Self, String> {
        let epoch = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_nanos();
        for _ in 0..64 {
            let path = std::env::temp_dir().join(format!("sifr-check-{}-{epoch}-{}", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed)));
            let mut builder = fs::DirBuilder::new();
            #[cfg(unix)]
            {
                use std::os::unix::fs::DirBuilderExt;
                builder.mode(0o700);
            }
            match builder.create(&path) {
                Ok(()) => return Ok(Self(path)),
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(e) => return Err(format!("Cannot create check directory: {e}")),
            }
        }
        Err("Could not allocate check directory".into())
    }

    pub(super) fn path(&self) -> &Path { &self.0 }
}

impl Drop for CheckDirectory {
    fn drop(&mut self) { let _ = fs::remove_dir_all(&self.0); }
}

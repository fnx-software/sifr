use std::fs;
use std::path::PathBuf;
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};
use sifr::{templates, parser::load_document, PluginRegistry};

static NEXT: AtomicU64 = AtomicU64::new(0);
struct Fixture(PathBuf);
impl Fixture {
    fn new() -> Self {
        let root = std::env::temp_dir().join(format!("sifr-template-{}-{}-{}", std::process::id(),
            std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos(),
            NEXT.fetch_add(1, Ordering::Relaxed)));
        fs::create_dir(&root).unwrap();
        Self(root)
    }
}
impl Drop for Fixture { fn drop(&mut self) { let _ = fs::remove_dir_all(&self.0); } }

#[test]
fn every_builtin_compiles_in_its_advertised_formats() {
    let f = Fixture::new();
    for pack in templates::list().unwrap() {
        let directory = f.0.join(&pack.id);
        let entry = templates::create_builtin(&pack.id, &directory).unwrap();
        assert!(load_document(&entry, &PluginRegistry::new()).is_ok(), "{}", pack.id);
        for format in &pack.formats {
            let result = Command::new(env!("CARGO_BIN_EXE_sifr"))
                .arg("check").arg(&entry).args(["-f", format.as_str()]).output().unwrap();
            assert!(result.status.success(), "{} / {format}: {}", pack.id, String::from_utf8_lossy(&result.stderr));
        }
    }
}

#[test]
fn cli_catalog_and_custom_pack_round_trip_without_overwrite() {
    let f = Fixture::new();
    let binary = env!("CARGO_BIN_EXE_sifr");
    let listing = Command::new(binary).arg("templates").output().unwrap();
    assert!(listing.status.success());
    assert!(String::from_utf8_lossy(&listing.stdout).contains("novel [pdf, epub, docx]"));
    let original = f.0.join("original");
    assert!(Command::new(binary).arg("new").arg(&original).args(["--template", "novel"]).status().unwrap().success());
    fs::write(original.join("chapters/01.sifr"), "# My chapter\n\nMy own content.\n").unwrap();
    fs::write(original.join("generated.pdf"), "Not a template source").unwrap();
    let copy = f.0.join("copy");
    assert!(Command::new(binary).arg("new").arg(&copy).arg("--template-dir").arg(&original).status().unwrap().success());
    assert_eq!(fs::read_to_string(copy.join("chapters/01.sifr")).unwrap(), "# My chapter\n\nMy own content.\n");
    assert!(!copy.join("generated.pdf").exists());
    assert!(templates::create_local(&original, &copy).is_err());
    assert_eq!(fs::read_to_string(copy.join("chapters/01.sifr")).unwrap(), "# My chapter\n\nMy own content.\n");
    assert!(templates::create_builtin("unknown", &f.0.join("unknown")).is_err());
    assert!(!f.0.join("unknown").exists());
}

#[test]
fn invalid_local_manifests_do_not_create_output() {
    let f = Fixture::new();
    let source = f.0.join("source");
    fs::create_dir(&source).unwrap();
    fs::write(source.join("main.sifr"), "# Good\n").unwrap();
    let header = "schema=1\nid='local'\ntitle='Local'\ndescription='Example'\nentry='main.sifr'\nformats=['pdf']\n";
    for files in ["['main.sifr','../outside.sifr']", "['main.sifr','MAIN.SIFR']",
        "['main.sifr','main.sifr/child.sifr']", "['main.sifr','missing.png']",
        "['main.sifr','run.exe']", "['main.sifr','template.toml']"] {
        fs::write(source.join("template.toml"), format!("{header}files={files}\n")).unwrap();
        let destination = f.0.join("out");
        assert!(templates::create_local(&source, &destination).is_err(), "{files}");
        assert!(!destination.exists());
    }
}

#[cfg(unix)]
#[test]
fn local_pack_rejects_symlink_assets_and_existing_destination_alias() {
    let f = Fixture::new();
    let source = f.0.join("source");
    templates::create_builtin("novel", &source).unwrap();
    let target = f.0.join("target");
    fs::write(&target, "secret").unwrap();
    fs::remove_file(source.join("main.sifr")).unwrap();
    std::os::unix::fs::symlink(&target, source.join("main.sifr")).unwrap();
    let destination = f.0.join("out");
    assert!(templates::create_local(&source, &destination).is_err());
    assert!(!destination.exists());
    std::os::unix::fs::symlink(&target, &destination).unwrap();
    assert!(templates::create_builtin("novel", &destination).is_err());
    assert_eq!(fs::read_to_string(target).unwrap(), "secret");
}

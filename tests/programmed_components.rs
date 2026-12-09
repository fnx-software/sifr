use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};
use sifr::{templates, parser::{load_document, plain_text, Block}, PluginRegistry};

static NEXT: AtomicU64 = AtomicU64::new(0);
struct Fixture(PathBuf);
impl Fixture {
    fn new() -> Self {
        let path = std::env::temp_dir().join(format!("sifr-program-{}-{}-{}", std::process::id(),
            std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos(),
            NEXT.fetch_add(1, Ordering::Relaxed)));
        fs::create_dir(&path).unwrap();
        Self(path)
    }
    fn sample(&self) -> PathBuf {
        let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("example/component-pack");
        templates::create_local(&source, &self.0.join("book")).unwrap()
    }
}
impl Drop for Fixture { fn drop(&mut self) { let _ = fs::remove_dir_all(&self.0); } }

fn allowed() -> PluginRegistry { PluginRegistry::new().with_script_components(true) }

#[test]
fn programmed_component_is_opt_in_reusable_and_exports_all_formats() {
    let f = Fixture::new();
    let entry = f.sample();
    assert!(load_document(&entry, &PluginRegistry::new()).err().unwrap().contains("--allow-scripts"));
    let doc = load_document(&entry, &allowed()).unwrap();
    let grids: Vec<_> = doc.blocks.iter().filter_map(|b| match b {
        Block::Grid(grid) => Some(grid), _ => None
    }).collect();
    assert_eq!(grids.len(), 2);
    assert_eq!(grids[0].columns, 3);
    assert_eq!(plain_text(&grids[0].cells[0]), "STR  18 (+4)");
    assert_eq!(plain_text(&grids[1].cells[0]), "STR  9 (-1)");
    assert_eq!(grids[1].cells[0][1].foreground, Some([170, 45, 35]));
    assert!(doc.watched_files.iter().any(|p| p.ends_with("character-stats.rhai")));
    for format in ["pdf", "png", "html", "epub", "docx"] {
        let result = Command::new(env!("CARGO_BIN_EXE_sifr")).arg("check").arg(&entry)
            .args(["-f", format, "--allow-scripts"]).output().unwrap();
        assert!(result.status.success(), "{format}: {}", String::from_utf8_lossy(&result.stderr));
    }
    let script = entry.parent().unwrap().join("components/character-stats.rhai");
    fs::write(&script, r#"[#{kind:"paragraph",spans:["Updated component"]}]"#).unwrap();
    let changed = load_document(&entry, &allowed()).unwrap();
    assert!(changed.blocks.iter().any(|b| matches!(b, Block::Paragraph(s) if plain_text(s) == "Updated component")));
}

#[test]
fn scripts_reject_infinite_loops_import_eval_bad_output_and_parameter_mismatch() {
    let f = Fixture::new();
    let entry = f.sample();
    let script = entry.parent().unwrap().join("components/character-stats.rhai");
    for source in [
        "loop {}",
        r#"import "secret.rhai" as secret; []"#,
        r#"eval("40+2"); []"#,
        r#"[#{kind:"raw-html",html:"<script>alert(1)</script>"}]"#,
        r#"[#{kind:"grid",columns:5,gap:12,cells:[["Cell"]]}]"#,
        r#"[#{kind:"paragraph",spans:[#{text:"bad",color:[-1,0,0]}]}]"#,
        r#"[#{kind:"paragraph",spans:[#{text:"bad",raw:true}]}]"#,
    ] {
        fs::write(&script, source).unwrap();
        assert!(load_document(&entry, &allowed()).is_err(), "{source}");
    }
    fs::write(&script, r#"[#{kind:"paragraph",spans:["Literal"]}]"#).unwrap();
    fs::write(&entry, "@data(components.toml)\n@component[character-stats]{name=Hero,str=18}\n").unwrap();
    assert!(load_document(&entry, &allowed()).is_err());
}

#[test]
fn script_declarations_reject_traversal_and_duplicate_component_names() {
    let f = Fixture::new();
    let entry = f.sample();
    let data = entry.parent().unwrap().join("components.toml");
    let original = fs::read_to_string(&data).unwrap();
    fs::write(&data, original.replace("components/character-stats.rhai", "../outside.rhai")).unwrap();
    assert!(load_document(&entry, &allowed()).is_err());
    fs::write(&data, format!("{original}\n[components.character-stats]\ncells=['Hi']\n")).unwrap();
    assert!(load_document(&entry, &allowed()).is_err());
}

#[test]
fn script_literal_text_is_escaped_in_html_and_table_is_supported() {
    let f = Fixture::new();
    let entry = f.sample();
    let script = entry.parent().unwrap().join("components/character-stats.rhai");
    fs::write(&script, r#"[#{kind:"table",headers:[["Stat"],["Value"]],rows:[[[ "Text" ],[ "<script>alert(1)</script>" ]]]}]"#).unwrap();
    let out = f.0.join("out.html");
    let result = Command::new(env!("CARGO_BIN_EXE_sifr")).arg("compile").arg(&entry)
        .args(["-f", "html", "--allow-scripts", "-o"]).arg(&out).output().unwrap();
    assert!(result.status.success(), "{}", String::from_utf8_lossy(&result.stderr));
    let html = fs::read_to_string(out).unwrap();
    assert!(html.contains("&lt;script&gt;alert(1)&lt;/script&gt;"));
    assert!(!html.contains("<script>"));
}

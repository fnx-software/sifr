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
    fs::write(&entry, "@data(components.toml)\n@component[character-stats]{str=18}\n").unwrap();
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

#[test]
fn typed_fields_apply_defaults_validate_inputs_and_inspect_without_execution() {
    let f = Fixture::new();
    let entry = f.sample();
    let root = entry.parent().unwrap();
    let data = root.join("components.toml");
    let script = root.join("components/character-stats.rhai");
    fs::write(&entry, "@data(components.toml)\n@component[character-stats]{name=Hero,str=1}\n").unwrap();
    let doc = load_document(&entry, &allowed()).unwrap();
    let grid = doc.blocks.iter().find_map(|block| match block {
        Block::Grid(grid) => Some(grid), _ => None,
    }).unwrap();
    assert_eq!(plain_text(&grid.cells[0]), "STR  1 (-5)");
    assert_eq!(plain_text(&grid.cells[1]), "DEX  10 (+0)");
    fs::remove_file(&script).unwrap();
    let catalog = sifr::parser::inspect_components(&data).unwrap();
    assert_eq!(catalog[0].title.as_deref(), Some("Character Statistics"));
    assert_eq!(catalog[0].version.as_deref(), Some("1.0.0"));
    assert_eq!(catalog[0].fields["str"].kind, sifr::parser::FieldKind::Integer);
    assert_eq!(catalog[0].fields["str"].default.as_ref().unwrap().as_integer(), Some(10));
    assert!(!catalog[0].fields["str"].is_required());
    assert!(catalog[0].fields["name"].is_required());
    let result = Command::new(env!("CARGO_BIN_EXE_sifr")).arg("components").arg(&data).output().unwrap();
    assert!(result.status.success(), "{}", String::from_utf8_lossy(&result.stderr));
    let metadata: toml::Value = toml::from_str(&String::from_utf8(result.stdout).unwrap()).unwrap();
    assert_eq!(metadata["components"][0]["name"].as_str(), Some("character-stats"));
    fs::write(&script, r#"[#{kind:"paragraph",spans:["Valid"]}]"#).unwrap();
    for invocation in ["name=Hero,str=0", "name=Hero,str=31", "name=Hero,str=1.5",
        "name=Hero,str=invalid", "name=Hero,extra=1", "str=10"] {
        fs::write(&entry, format!("@data(components.toml)\n@component[character-stats]{{{invocation}}}\n")).unwrap();
        assert!(load_document(&entry, &allowed()).is_err(), "{invocation}");
    }
    let original = fs::read_to_string(&data).unwrap();
    for invalid in [
        original.replace("default = 10", "default = 31"),
        original.replace("min = 1", "min = 31"),
        original.replace("default = 10", "default = \"10\""),
        original.replace("version = \"1.0.0\"", "version = \"1.0.0\"\nparameters = ['name']"),
    ] {
        fs::write(&data, invalid).unwrap();
        assert!(sifr::parser::inspect_components(&data).is_err());
    }
}

#[test]
fn typed_and_legacy_components_share_literal_input_contract() {
    let f = Fixture::new();
    let entry = f.0.join("main.sifr");
    fs::write(f.0.join("components.toml"), r#"
[components.card]
cells = ["Count: {{count}}", "Mode: {{mode}}", "Visible: {{visible}}"]
[components.card.fields.count]
type = "integer"
min = 1
default = 2
[components.card.fields.mode]
type = "enum"
choices = ["basic", "advanced"]
default = "basic"
[components.card.fields.visible]
type = "boolean"
default = true

[script_components.typed]
api = 1
file = "typed.rhai"
[script_components.typed.fields.price]
type = "number"
min = 0.0
max = 100.0
default = 2.5
[script_components.typed.fields.visible]
type = "boolean"
default = true
[script_components.typed.fields.note]
type = "string"
required = false

[script_components.legacy]
api = 1
file = "legacy.rhai"
parameters = ["number"]
"#).unwrap();
    fs::write(f.0.join("typed.rhai"), r#"
if args.note != () || !args.visible || args.price * 2.0 != 5.0 { throw "Wrong typed values"; }
[#{kind:"paragraph",spans:["Typed values"]}]
"#).unwrap();
    fs::write(f.0.join("legacy.rhai"), r#"[#{kind:"paragraph",spans:[args.number + "!"]}]"#).unwrap();
    fs::write(&entry, "@data(components.toml)\n@component[card]{}\n@component[typed]{}\n@component[legacy]{number=007}\n").unwrap();
    let doc = load_document(&entry, &allowed()).unwrap();
    assert!(matches!(&doc.blocks[0], Block::Grid(g) if plain_text(&g.cells[0]) == "Count: 2"
        && plain_text(&g.cells[1]) == "Mode: basic" && plain_text(&g.cells[2]) == "Visible: true"));
    assert!(matches!(&doc.blocks[1], Block::Paragraph(s) if plain_text(s) == "Typed values"));
    assert!(matches!(&doc.blocks[2], Block::Paragraph(s) if plain_text(s) == "007!"));
    let catalog = sifr::parser::inspect_components(&f.0.join("components.toml")).unwrap();
    assert_eq!(catalog.iter().map(|m| m.name.as_str()).collect::<Vec<_>>(), ["card", "legacy", "typed"]);
    for invocation in ["@component[card]{mode=unknown}", "@component[card]{visible=yes}",
        "@component[typed]{price=NaN}", "@component[typed]{price=inf}", "@component[typed]{price=101}"] {
        fs::write(&entry, format!("@data(components.toml)\n{invocation}\n")).unwrap();
        assert!(load_document(&entry, &allowed()).is_err(), "{invocation}");
    }
}

#[test]
fn expansion_is_repeatable_across_invocations_loads_and_processes() {
    let f = Fixture::new();
    let entry = f.sample();
    let first = load_document(&entry, &allowed()).unwrap().blocks;
    for _ in 0..5 {
        assert_eq!(first, load_document(&entry, &allowed()).unwrap().blocks);
    }
    let mut previous = None;
    for i in 0..3 {
        let output = f.0.join(format!("repeat-{i}.html"));
        let result = Command::new(env!("CARGO_BIN_EXE_sifr")).arg("compile").arg(&entry)
            .args(["-f", "html", "--allow-scripts", "-o"]).arg(&output).output().unwrap();
        assert!(result.status.success(), "{}", String::from_utf8_lossy(&result.stderr));
        let bytes = fs::read(output).unwrap();
        if let Some(previous) = &previous { assert_eq!(previous, &bytes); }
        previous = Some(bytes);
    }
    let script = entry.parent().unwrap().join("components/character-stats.rhai");
    fs::write(&script, r#"
let count = 0;
count += 1;
[#{kind:"paragraph",spans:[count.to_string()]}]
"#).unwrap();
    let doc = load_document(&entry, &allowed()).unwrap();
    assert_eq!(doc.blocks.iter().filter(|b| matches!(b, Block::Paragraph(s) if plain_text(s) == "1")).count(), 2);
    for source in ["timestamp(); []", "rand(); []"] {
        fs::write(&script, source).unwrap();
        assert!(load_document(&entry, &allowed()).is_err());
    }
}

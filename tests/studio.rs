use std::{collections::BTreeMap,fs,path::{Path,PathBuf},sync::atomic::{AtomicU64,Ordering}};
use sifr::studio::{edit_primitive_style,Project,Registry,StudioSession,PreviewFormat,MAX_PAGES};
use base64::{Engine as _,engine::general_purpose::STANDARD};
static NEXT:AtomicU64=AtomicU64::new(0);
struct Fixture(PathBuf);
impl Fixture{
    fn new()->Self{
        let root=std::env::temp_dir().join(format!("sifr-studio-{}-{}-{}",std::process::id(),
            std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos(),NEXT.fetch_add(1,Ordering::Relaxed)));
        fs::create_dir(&root).unwrap();Self(root)
    }
    fn write(&self,name:&str,text:&str)->PathBuf{
        let file=self.0.join(name);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(&file,text).unwrap();file
    }
}
impl Drop for Fixture{fn drop(&mut self){let _=fs::remove_dir_all(&self.0);}}

#[test]
fn project_edits_preserve_source_and_detect_external_conflicts(){
    let f=Fixture::new();
    let entry=f.write("book/main.sifr","# Hello");
    f.write("book/chapters/a.sifr","Chapter");
    f.write("book/.secret.toml","hidden=1");
    f.write("secret.toml","private=1");
    let p=Project::open(&entry).unwrap();
    let info=p.info().unwrap();
    assert_eq!(info.entry,"main.sifr");
    assert_eq!(info.files,["chapters/a.sifr","main.sifr"]);
    assert!(p.read("../secret.toml").is_err());
    assert!(p.read(".secret.toml").is_err());
    assert_eq!(p.read("main.sifr").unwrap().text,"# Hello");
    assert!(p.save("main.sifr","stale","changed").is_err());
    p.save("main.sifr","# Hello","# Updated\nمرحبا").unwrap();
    assert_eq!(fs::read_to_string(&entry).unwrap(),"# Updated\nمرحبا");
    fs::write(&entry,"external").unwrap();
    assert!(p.save("main.sifr","# Updated\nمرحبا","do not lose external").is_err());
    assert_eq!(fs::read_to_string(entry).unwrap(),"external");
}

#[test]
fn registry_discovers_referenced_components_without_running_or_reading_scripts(){
    let f=Fixture::new();
    let entry=f.write("book/main.sifr","@include(chapters/a.sifr)\n# Demo\n@component[badge]{label=\"Hello\"}\n");
    f.write("book/chapters/a.sifr","@data(../components.toml)\n");
    f.write("book/components.toml",r#"
[script_components.badge]
api = 2
file = "missing.rhai"
title = "Badge"
[script_components.badge.fields.label]
type = "string"
max_length = 20
"#);
    f.write("book/unused.toml","[script_components.invalid]\napi=999");
    let p=Project::open(&entry).unwrap();
    let r=Registry::discover(&p).unwrap();
    assert!(r.primitives.iter().any(|d|d.id=="heading6"));
    assert_eq!(r.components.len(),1);
    assert_eq!(r.components[0].source,"components.toml");
    let args=BTreeMap::from([("label".into(),"Hello, العالم".into())]);
    assert_eq!(r.invocation("badge",&args).unwrap(),"@component[badge]{label=\"Hello, العالم\"}");
    assert!(r.invocation("badge",&BTreeMap::new()).is_err());
    assert!(r.invocation("badge",&BTreeMap::from([("label".into(),"bad\"quote".into())])).is_err());
    assert!(StudioSession::open(&entry).unwrap().preview(0).is_err());
    // Discovery rejects conflicting names across actual data dependencies.
    f.write("book/other.toml",&fs::read_to_string(f.0.join("book/components.toml")).unwrap());
    fs::write(&entry,"@data(components.toml)\n@data(other.toml)\n# Demo").unwrap();
    assert!(Registry::discover(&p).unwrap_err().contains("Duplicate component"));
}

#[test]
fn scoped_parser_rejects_outside_reads_and_limits(){
    let f=Fixture::new();
    let entry=f.write("book/main.sifr","# Demo");
    let secret=f.write("secret.toml","private=1");
    let mut s=StudioSession::open(&entry).unwrap();
    for input in [
        "@include(../secret.toml)".to_owned(),
        "@data(../secret.toml)".to_owned(),
        "@theme(../secret.toml)".to_owned(),
        format!("@include({})",secret.display()),
        "![Secret](../secret.toml)".to_owned(),
        "@float[image=../secret.toml,alt=Secret]".to_owned(),
        "@fullbleed[image=../secret.toml,alt=Secret]".to_owned(),
    ] {
        fs::write(&entry,input).unwrap();
        let err=s.preview(0).unwrap_err();
        assert!(err.contains("outside selected project"),"{err}");
    }
    fs::write(&entry,"@lorem(10001)").unwrap();
    assert!(s.preview(0).unwrap_err().contains("lorem"));
    fs::write(&entry,"@include(main.sifr)").unwrap();
    assert!(s.preview(0).unwrap_err().contains("Circular"));
    fs::write(&entry,"Page content\n\n@pagebreak\n".repeat(MAX_PAGES+1)).unwrap();
    let err=s.preview(0).err().expect("Expected bounded nonempty page layout to fail");
    assert!(err.contains("pages"),"{err}");
    fs::write(&entry,"x".repeat(1024*1024+1)).unwrap();
    assert!(s.preview(0).unwrap_err().contains("budget"));
}

#[cfg(unix)]
#[test]
fn project_scope_refuses_symlinks_and_hardlinks(){
    use std::os::unix::fs::symlink;
    let f=Fixture::new();let entry=f.write("book/main.sifr","# Demo");
    let secret=f.write("secret.sifr","secret");
    symlink(&secret,f.0.join("book/alias.sifr")).unwrap();
    fs::hard_link(&secret,f.0.join("book/hard.sifr")).unwrap();
    let p=Project::open(&entry).unwrap();
    assert!(p.read("alias.sifr").is_err());
    assert!(p.read("hard.sifr").is_err());
    let mut s=StudioSession::open(&entry).unwrap();
    fs::write(&entry,"@include(alias.sifr)").unwrap();
    assert!(s.preview(0).unwrap_err().contains("symlinks"));
    fs::write(&entry,"@include(hard.sifr)").unwrap();
    assert!(s.preview(0).unwrap_err().contains("Hardlinked"));
}

#[test]
fn preview_and_export_use_real_native_rendering_without_saving_drafts(){
    let f=Fixture::new();
    let entry=f.write("main.sifr","# Saved\n\nفقرة عربية.\n@pagebreak\n## Second");
    let mut s=StudioSession::open(&entry).unwrap();
    let original=s.preview(0).unwrap();
    assert_eq!(original.pages,2);
    let png=STANDARD.decode(&original.png_base64).unwrap();
    assert!(png.starts_with(b"\x89PNG\r\n\x1a\n"));
    let second=s.preview(1).unwrap();
    assert_eq!(second.page,1);
    assert_ne!(second.png_base64,original.png_base64);
    let draft=s.preview_draft("main.sifr","# Unsaved".into(),0).unwrap();
    assert_eq!(draft.pages,1);
    assert_ne!(draft.png_base64,original.png_base64);
    assert!(fs::read_to_string(&entry).unwrap().starts_with("# Saved"));
    assert!(s.preview_draft("main.sifr","@include(../escape.sifr)".into(),0).is_err());
    assert_eq!(s.preview(0).unwrap().png_base64,original.png_base64);
    let pdf=f.0.join("export.pdf");
    s.export_new(&pdf,PreviewFormat::Pdf,0).unwrap();
    assert!(fs::read(&pdf).unwrap().starts_with(b"%PDF-"));
    assert!(s.export_new(&pdf,PreviewFormat::Pdf,0).is_err());
    let out=f.0.join("page.png");
    s.export_new(&out,PreviewFormat::Png,1).unwrap();
    assert_eq!(fs::read(out).unwrap(),STANDARD.decode(second.png_base64).unwrap());
}

#[test]
fn primitive_editor_validates_native_schema_and_retains_other_toml_values(){
    let source="font_size=12\n[primitives.heading1]\ncolor=[1,2,3]\n";
    let edited=edit_primitive_style(source,"heading1","font_size",Some("24")).unwrap();
    let v:toml::Value=toml::from_str(&edited).unwrap();
    assert_eq!(v["font_size"].as_integer(),Some(12));
    assert_eq!(v["primitives"]["heading1"]["font_size"].as_float(),Some(24.0));
    assert_eq!(v["primitives"]["heading1"]["color"].as_array().unwrap().len(),3);
    assert!(edit_primitive_style(&edited,"heading1","font_size",Some("NaN")).is_err());
    assert!(edit_primitive_style(&edited,"bold","padding",Some("5")).is_err());
    assert!(edit_primitive_style(&edited,"heading1","color",Some("256,0,0")).is_err());
    let removed=edit_primitive_style(&edited,"heading1","font_size",None).unwrap();
    assert!(toml::from_str::<toml::Value>(&removed).unwrap()["primitives"]["heading1"].get("font_size").is_none());
}

#[test]
fn new_project_reuses_embedded_templates_without_overwrite(){
    let f=Fixture::new();
    let dest=f.0.join("new");
    assert!(!dest.exists());
    let s=StudioSession::new_from_template("novel",&dest).unwrap();
    assert_eq!(s.info().unwrap().entry,"main.sifr");
    assert!(Path::new(&dest).join("template.toml").is_file());
    assert!(StudioSession::new_from_template("novel",&dest).is_err());
}

#[test]
fn independent_scoped_reader_does_not_share_renderer_state(){
    let f=Fixture::new();
    let entry=f.write("book/main.sifr","# Demo");
    f.write("book/chapters/a.sifr","مرحبا");
    f.write("outside.sifr","private");
    let mut session=StudioSession::open(&entry).unwrap();
    let reader=session.project_snapshot();
    let read=std::thread::spawn(move || {
        assert!(reader.read("../outside.sifr").is_err());
        assert_eq!(reader.read("chapters/a.sifr").unwrap().text,"مرحبا");
    });
    assert_eq!(session.preview(0).unwrap().pages,1);
    read.join().unwrap();
}

#[test]
fn multi_draft_preview_is_equivalent_to_saved_files_without_writing(){
    let f=Fixture::new();
    let entry=f.write("book/main.sifr","# Original\n@include(chapter.sifr)");
    let chapter=f.write("book/chapter.sifr","Old chapter");
    let mut s=StudioSession::open(&entry).unwrap();
    let original=s.preview(0).unwrap();
    let drafts=BTreeMap::from([
        ("main.sifr".into(),"# Revised\n@include(chapter.sifr)".into()),
        ("chapter.sifr".into(),"مرحبا — revised chapter".into()),
    ]);
    let preview=s.preview_drafts(drafts.clone(),0).unwrap();
    assert_ne!(preview.png_base64,original.png_base64);
    assert_eq!(fs::read_to_string(&entry).unwrap(),"# Original\n@include(chapter.sifr)");
    assert_eq!(fs::read_to_string(&chapter).unwrap(),"Old chapter");
    assert_eq!(s.preview(0).unwrap().png_base64,original.png_base64);
    for (path,text) in &drafts {fs::write(f.0.join("book").join(path),text).unwrap();}
    assert_eq!(s.preview(0).unwrap().png_base64,preview.png_base64);
    assert!(s.preview_drafts(BTreeMap::from([("../secret.sifr".into(),"outside".into())]),0).is_err());
    assert!(s.preview_drafts(BTreeMap::from([("main.sifr".into(),"x".repeat(600_000)),("chapter.sifr".into(),"y".repeat(600_000))]),0).unwrap_err().contains("Combined drafts"));
    assert!(s.preview_drafts((0..17).map(|i|(format!("{i}.sifr"),String::new())).collect(),0).unwrap_err().contains("16 draft files"));
}

use std::{fs,path::{Path,PathBuf},process::Command,io::Read,sync::atomic::{AtomicU64,Ordering}};
use sifr::{Block,PluginRegistry,templates,parser::{load_document,plain_text},primitives::{PrimitiveStyles,CATALOG},
    layout::{layout_pages,DrawCmd}};
static NEXT:AtomicU64=AtomicU64::new(0);
struct Fixture(PathBuf);
impl Fixture{
    fn new()->Self{
        let root=std::env::temp_dir().join(format!("sifr-primitive-{}-{}-{}",std::process::id(),
            std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos(),NEXT.fetch_add(1,Ordering::Relaxed)));
        fs::create_dir(&root).unwrap();Self(root)
    }
    fn sample(&self)->PathBuf{
        templates::create_local(&Path::new(env!("CARGO_MANIFEST_DIR")).join("example/primitive-pack"),&self.0.join("book")).unwrap()
    }
}
impl Drop for Fixture{fn drop(&mut self){let _=fs::remove_dir_all(&self.0);}}
fn export(entry:&Path,format:&str){
    let r=Command::new(env!("CARGO_BIN_EXE_sifr")).arg("compile").arg(entry).args(["-f",format]).output().unwrap();
    assert!(r.status.success(),"{format}: {}",String::from_utf8_lossy(&r.stderr));
}
fn zip_text(path:&Path,entry:&str)->String{
    let mut zip=zip::ZipArchive::new(fs::File::open(path).unwrap()).unwrap();
    let mut text=String::new();
    zip.by_name(entry).unwrap().read_to_string(&mut text).unwrap();
    text
}

#[test]
fn template_plugin_and_theme_merge_each_property_without_running_scripts(){
    let f=Fixture::new();let entry=f.sample();
    let mut registry=PluginRegistry::new();
    let plugin:PrimitiveStyles=toml::from_str("[heading1]\nfont_size=24\ncolor=[4,5,6]\n[heading3]\nfont_size=18\n").unwrap();
    registry.register_primitive_styles(&plugin).unwrap();
    let doc=load_document(&entry,&registry).unwrap();
    let heading=doc.theme.primitive("heading1");
    assert_eq!(heading.font_size,Some(26.0)); // user theme
    assert_eq!(heading.line_height,Some(35.0)); // user theme
    assert_eq!(heading.color,Some([4,5,6])); // native plugin
    assert_eq!(heading.space_after,Some(8.0)); // template
    assert_eq!(doc.theme.primitive("heading3").font_size,Some(18.0));
    assert!(doc.watched_files.iter().any(|p|p.ends_with("primitives/heading1.toml")));
    let callout=doc.blocks.iter().find_map(|b|if let Block::Frame(f)=b{Some(f)}else{None}).unwrap();
    assert_eq!(callout.style.fill,Some([232,245,232]));
    assert_eq!(callout.style.padding,12.0);
    assert_eq!(callout.style.border_width,1.5);
    assert!(doc.blocks.iter().any(|b|matches!(b,Block::Heading{level:6,..})));
}

#[test]
fn overrides_change_actual_paged_geometry_and_all_exporters(){
    let f=Fixture::new();let entry=f.sample();
    let doc=load_document(&entry,&PluginRegistry::new()).unwrap();
    let mut fonts=cosmic_text::FontSystem::new();
    let pages=layout_pages(&doc,&mut fonts).unwrap();
    let mut heading=false;let mut sixth=false;let mut bold=false;let mut italic=false;
    let mut table=false;let mut callout=false;
    for cmd in pages.iter().flatten(){
        match cmd{
            DrawCmd::RichLine{spans,font_size,line_height,color,..}=>{
                let text=plain_text(spans);
                if text=="Primitive handbook"{
                    heading=true;assert_eq!(*font_size,26.0);assert_eq!(*line_height,35.0);
                    assert_eq!(*color,[21,70,110]);
                    // Automatically bold heading is not an authored **bold** span.
                    assert!(spans.iter().all(|s|s.foreground.unwrap_or(*color)==[21,70,110]));
                }
                if text=="Heading six"{sixth=true;assert_eq!(*font_size,12.0);assert_eq!(*color,[110,73,122]);}
                for span in spans{
                    // The line breaker preserves styled words but may insert a
                    // separate neutral space between adjacent styled tokens.
                    if span.bold && span.text.split_whitespace().any(|w|w=="bold"){
                        bold=true;assert_eq!(span.foreground,Some([150,36,62]));
                    }
                    if span.italic && span.text.split_whitespace().any(|w|w=="italic"){
                        italic=true;assert_eq!(span.foreground,Some([30,105,75]));
                    }
                }
            }
            DrawCmd::Rect{color,..} if *color==[214,230,238]=>table=true,
            DrawCmd::Vector{spec,..} if spec.paths.iter().any(|p|p.fill==Some([232,245,232]))=>callout=true,
            _=>{}
        }
    }
    assert!(heading&&sixth&&bold&&italic&&table&&callout,"h1={heading},h6={sixth},bold={bold},italic={italic},table={table},callout={callout}");
    for format in ["pdf","png","html","epub","docx"]{export(&entry,format);}
    let html=fs::read_to_string(entry.with_extension("html")).unwrap();
    assert!(html.contains("h1{font-size:26pt;line-height:35pt;color:#15466E;"));
    assert!(html.contains("<h6")&&html.contains("<strong>bold text</strong>")&&html.contains("<em>italic text</em>"));
    assert!(html.contains("#96243E")&&html.contains("#1E694B"));
    assert!(html.contains("table.sifr-table th{background:#D6E6EE;}"));
    let epub=entry.with_extension("epub");
    let css=zip_text(&epub,"OEBPS/style.css");
    assert!(css.contains("h6{font-size:12pt;line-height:18pt;color:#6E497A;"));
    let word=entry.with_extension("docx");
    let styles=zip_text(&word,"word/styles.xml");
    assert!(styles.contains("w:styleId=\"Heading6\"")&&styles.contains("w:styleId=\"TableCell\""));
    assert!(styles.contains("w:color w:val=\"15466E\"")&&styles.contains("w:sz w:val=\"52\""));
    let body=zip_text(&word,"word/document.xml");
    assert!(body.contains("w:fill=\"D6E6EE\"")&&body.contains("w:fill=\"E8F5E8\""));
    assert!(body.contains("w:color w:val=\"96243E\"")&&body.contains("w:color w:val=\"1E694B\""));
}

#[test]
fn invalid_overrides_fail_before_export_and_catalog_is_script_free(){
    let f=Fixture::new();let entry=f.sample();let theme=entry.parent().unwrap().join("theme.toml");
    for (raw,expected) in [
        ("[primitives.missing]\ncolor=[1,2,3]\n","Unknown primitive"),
        ("[primitives.bold]\npadding=6\n","does not support"),
        ("[primitives.heading1]\nfont_size=25\nline_height=10\n","line_height"),
        ("[primitives.paragraph]\nfont_size=nan\n","finite"),
        ("[primitives.italic]\nraw_html='unsafe'\n","unknown field"),
    ]{
        fs::write(&theme,raw).unwrap();
        let error=load_document(&entry,&PluginRegistry::new()).err().unwrap();
        assert!(error.contains(expected),"{expected}: {error}");
    }
    let out=Command::new(env!("CARGO_BIN_EXE_sifr")).arg("primitives").output().unwrap();
    assert!(out.status.success());
    let value:toml::Value=toml::from_str(&String::from_utf8(out.stdout).unwrap()).unwrap();
    assert_eq!(value["primitives"].as_array().unwrap().len(),CATALOG.len());
}

#[test]
fn native_heading6_and_callout_preserve_source_semantics(){
    let f=Fixture::new();let entry=f.0.join("main.sifr");
    fs::write(&entry,"@toc[depth=6]\n# Main\n###### Deep heading {#deep}\n@callout[Note with **bold**]\n").unwrap();
    let doc=load_document(&entry,&PluginRegistry::new()).unwrap();
    assert!(doc.blocks.iter().any(|b|matches!(b,Block::Toc{entries,..} if entries.iter().any(|e|e.level==6))));
    assert!(doc.blocks.iter().any(|b|matches!(b,Block::Frame(f) if matches!(&f.children[0],Block::Paragraph(s) if s.iter().any(|sp|sp.bold)))));
    export(&entry,"pdf");
    export(&entry,"html");
}


#[test]
fn table_shared_horizontal_edges_are_not_double_painted() {
    let f = Fixture::new();
    let entry = f.0.join("table.sifr");
    let theme = f.0.join("theme.toml");
    let ink = [7, 83, 147];
    for (count, direction, thickness) in [
        (0, "ltr", 1.5_f32),
        (45, "ltr", 1.5),
        (45, "rtl", 1.5),
        (45, "rtl", 0.0),
    ] {
        fs::write(&theme, format!(
            "[primitives.table]\nborder_color=[7,83,147]\nborder_width={thickness}\n"
        )).unwrap();
        let mut source = format!(
            "@theme(theme.toml)\n@page[size=a5,columns=2,column_gap=20,dir={direction}]\n| Name | Qty |\n| --- | --- |\n"
        );
        for i in 0..count {
            source.push_str(&format!("| Item {i} | 1 |\n"));
        }
        fs::write(&entry, source).unwrap();
        let doc = load_document(&entry, &PluginRegistry::new()).unwrap();
        let pages = layout_pages(&doc, &mut cosmic_text::FontSystem::new()).unwrap();
        let mut segments = 0;
        let mut entries = 0;
        let mut edges = 0;
        for page in &pages {
            let mut horizontal = Vec::new();
            for cmd in page {
                match cmd {
                    DrawCmd::RichLine { spans, .. } => {
                        let text = plain_text(spans);
                        segments += usize::from(text == "Name");
                        entries += usize::from(text.starts_with("Item "));
                    }
                    DrawCmd::Rect { x, y, w, h, color } if *color == ink => {
                        assert!(thickness > 0.0, "Zero-width border painted");
                        if *w > 40.0 {
                            assert!((*h - thickness).abs() < 0.001);
                            horizontal.push((*x, *y, *h));
                        } else {
                            assert!((*w - thickness).abs() < 0.001);
                        }
                    }
                    _ => {}
                }
            }
            horizontal.sort_by(|a,b| a.0.total_cmp(&b.0).then(a.1.total_cmp(&b.1)));
            for pair in horizontal.windows(2) {
                let (x, y, h) = pair[0];
                let (next_x, next_y, _) = pair[1];
                if (x - next_x).abs() < 0.01 {
                    assert!(next_y > y + h + 0.01, "Adjacent/doubled horizontal edges");
                }
            }
            edges += horizontal.len();
        }
        assert_eq!(entries, count);
        assert!(segments >= 1);
        if count > 0 {
            assert!(pages.len() > 1 && segments > pages.len(),
                "Fixture must exercise page and column transitions");
        }
        if thickness > 0.0 {
            // One bottom edge per data/header row and one top edge per segment.
            assert_eq!(edges, count + 2 * segments);
        } else {
            assert_eq!(edges, 0);
        }
    }
}

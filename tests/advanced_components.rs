use std::{fs,path::{Path,PathBuf},process::Command,sync::atomic::{AtomicU64,Ordering}};
use sifr::{Block,PluginRegistry,templates,parser::{load_document,plain_text},layout::{layout_pages,DrawCmd}};
static NEXT:AtomicU64=AtomicU64::new(0);
struct Fixture(PathBuf);
impl Fixture{
    fn new()->Self{
        let root=std::env::temp_dir().join(format!("sifr-design-{}-{}-{}",std::process::id(),
            std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos(),NEXT.fetch_add(1,Ordering::Relaxed)));
        fs::create_dir(&root).unwrap();Self(root)
    }
    fn sample(&self)->PathBuf{
        templates::create_local(&Path::new(env!("CARGO_MANIFEST_DIR")).join("example/advanced-component-pack"),&self.0.join("book")).unwrap()
    }
}
impl Drop for Fixture{fn drop(&mut self){let _=fs::remove_dir_all(&self.0);}}
fn allowed()->PluginRegistry{PluginRegistry::new().with_script_components(true)}
fn check(entry:&Path,format:&str){
    let r=Command::new(env!("CARGO_BIN_EXE_sifr")).arg("check").arg(entry).args(["-f",format,"--allow-scripts"]).output().unwrap();
    assert!(r.status.success(),"{format}: {}",String::from_utf8_lossy(&r.stderr));
}
fn text_blocks(blocks:&[Block],out:&mut Vec<String>){
    for b in blocks{
        match b{
            Block::Paragraph(spans)|Block::Heading{spans,..}=>out.push(plain_text(spans)),
            Block::Frame(f)=>text_blocks(&f.children,out),
            _=>{}
        }
    }
}

#[test]
fn api_v2_nested_styles_and_vectors_export_in_every_format(){
    let f=Fixture::new();let entry=f.sample();
    assert!(load_document(&entry,&PluginRegistry::new()).err().unwrap().contains("--allow-scripts"));
    let doc=load_document(&entry,&allowed()).unwrap();
    assert!(doc.watched_files.iter().any(|p|p.ends_with("ability.rhai")));
    assert!(doc.watched_files.iter().any(|p|p.ends_with("character.rhai")));
    let mut text=Vec::new();text_blocks(&doc.blocks,&mut text);
    for expected in ["Aragon","حارس المكتبة","18 (+4)","9 (-1)","Character profile"]{
        assert!(text.iter().any(|s|s==expected),"{expected}: {text:?}");
    }
    assert_eq!(doc.blocks,load_document(&entry,&allowed()).unwrap().blocks);
    let mut fonts=cosmic_text::FontSystem::new();
    let pages=layout_pages(&doc,&mut fonts).unwrap();
    assert_eq!(pages.len(),2);
    let first=&pages[0];
    let (w,h)=doc.theme.page_dimensions();
    let mut seal=false;
    let mut label_x=std::collections::HashMap::new();
    for cmd in first{
        match cmd{
            DrawCmd::Vector{spec,x,y,scale}=>{
                assert!(*x>=doc.theme.margin-0.01 && *y>=doc.theme.margin-0.01);
                assert!(*x+spec.width*scale<=w-doc.theme.margin+0.01);
                assert!(*y+spec.height*scale<=h-doc.theme.margin+0.01);
                if spec.alt.contains("character seal"){seal=true;assert_eq!(spec.paths.len(),4);}
            }
            DrawCmd::RichLine{spans,x_start,..}=>{
                let text=plain_text(spans);
                if ["STR","DEX","CON"].contains(&text.as_str()){label_x.insert(text,*x_start);}
            }
            _=>{}
        }
    }
    assert!(seal);
    assert!(label_x["STR"]>label_x["DEX"]&&label_x["DEX"]>label_x["CON"],"RTL row order");
    // The page stays RTL, but the neutral score expressions must shape LTR.
    let mut scores = 0;
    for page in &pages {
        for cmd in page {
            if let DrawCmd::RichLine { spans, rtl, .. } = cmd {
                let text = plain_text(spans);
                if text.contains(" (+") || text.contains(" (-") {
                    assert!(!rtl, "Neutral score shaped RTL: {text}");
                    scores += 1;
                }
                if text == "حارس المكتبة" { assert!(*rtl, "Arabic title lost direction"); }
            }
        }
    }
    assert_eq!(scores, 12);
    for format in ["pdf","png","html","epub","docx"]{check(&entry,format);}
}

#[test]
fn nested_components_reject_cycles_unknowns_versions_and_unsafe_vectors(){
    let f=Fixture::new();let entry=f.sample();
    let root=entry.parent().unwrap();
    let script=root.join("components/character.rhai");
    let original=fs::read_to_string(&script).unwrap();
    let data=root.join("components.toml");
    let original_data=fs::read_to_string(&data).unwrap();
    for (source,expected) in [
        (r#"[#{kind:"component",name:"character-card",args:#{name:"Cycle"}}]"#,"cycle"),
        (r#"[#{kind:"component",name:"missing",args:#{}}]"#,"Unknown component"),
        (r#"[#{kind:"container",style:"missing",children:[#{kind:"paragraph",spans:["Text"]}]}]"#,"Unknown object style"),
        (r#"[#{kind:"svg",width:100,height:100,alt:"X",paths:[#{kind:"path",d:"M5 5 L500 50",stroke:[0,0,0]}]}]"#,"viewport"),
        (r#"[#{kind:"vector",width:100,height:100,alt:"X",paths:[#{kind:"path",d:"M1 1 A5 5 0 0 0 8 8",stroke:[0,0,0]}]}]"#,"Unsupported SVG"),
        (r#"[#{kind:"svg",width:100,height:100,alt:"X",paths:[#{kind:"rect",x:1,y:1,width:10,height:10,fill:[0,0,0],href:"https://bad.invalid"}]}]"#,"Unknown output field"),
        (r#"[#{kind:"container",columns:5,children:[#{kind:"paragraph",spans:["Text"]}]}]"#,"Integer"),
        (r#"[#{kind:"container",children:[#{kind:"table",headers:[["H"]],rows:[ [["R"]] ]}]}]"#,"Container children"),
    ]{
        fs::write(&script,source).unwrap();
        let error=load_document(&entry,&allowed()).err().unwrap();
        assert!(error.to_lowercase().contains(&expected.to_lowercase()),"{expected}: {error}");
    }
    fs::write(&script,r#"[#{kind:"container",children:[#{kind:"paragraph",spans:["Text"]}]}]"#).unwrap();
    fs::write(&data,original_data.replace("api = 2","api = 1")).unwrap();
    assert!(load_document(&entry,&allowed()).err().unwrap().contains("API 1"));
    fs::write(&script,&original).unwrap();
    fs::write(&data,original_data.replace("opacity = 1","opacity = 2").replace("padding = 14","padding = -1")).unwrap();
    assert!(load_document(&entry,&allowed()).is_err());
    fs::write(&data,original_data.replace("paragraph_dir = \"ltr\"", "paragraph_dir = \"vertical\"")).unwrap();
    assert!(load_document(&entry,&allowed()).err().unwrap().contains("paragraph_dir"));
    fs::write(&data,&original_data).unwrap();
    // Indirect cycle across two scripts.
    fs::write(root.join("components/ability.rhai"),r#"[#{kind:"component",name:"character-card",args:#{name:"Cycle"}}]"#).unwrap();
    assert!(load_document(&entry,&allowed()).err().unwrap().contains("cycle"));
}

#[test]
fn nested_script_dependencies_and_named_style_changes_are_observed(){
    let f=Fixture::new();let entry=f.sample();let root=entry.parent().unwrap();
    let before=load_document(&entry,&allowed()).unwrap();
    fs::write(root.join("components/ability.rhai"),r#"[#{kind:"paragraph",spans:["Changed nested script"]}]"#).unwrap();
    let changed=load_document(&entry,&allowed()).unwrap();
    let mut text=Vec::new();text_blocks(&changed.blocks,&mut text);
    assert!(text.iter().any(|s|s=="Changed nested script"));
    assert_ne!(before.blocks,changed.blocks);
    let data=root.join("components.toml");
    let original=fs::read_to_string(&data).unwrap();
    fs::write(&data,original.replace("padding = 14","padding = 16")).unwrap();
    let style_changed=load_document(&entry,&allowed()).unwrap();
    assert_ne!(changed.blocks,style_changed.blocks);
}

#[test]
fn declarative_object_style_is_available_without_script_permission(){
    let f=Fixture::new();let entry=f.0.join("main.sifr");
    fs::write(f.0.join("data.toml"),r#"
[object_styles.badge]
fill=[220,230,240]
padding=5
align="center"
[components.badge]
columns=2
cells=["**{{name}}**","Label"]
object_style="badge"
"#).unwrap();
    fs::write(&entry,"@data(data.toml)\n@component[badge]{name=Hero}\n").unwrap();
    let doc=load_document(&entry,&PluginRegistry::new()).unwrap();
    assert!(matches!(&doc.blocks[0],Block::Frame(f) if f.children.len()==2));
}


#[test]
fn object_style_paragraph_direction_preserves_default_and_overrides_only_direct_text() {
    use sifr::parser::{FrameSpec,ObjectStyle,RichSpan};
    let f=Fixture::new();
    let entry=f.0.join("main.sifr");
    fs::write(&entry,"@page[dir=rtl,paragraph_dir=auto]\n# عربي\n").unwrap();
    let mut doc=load_document(&entry,&allowed()).unwrap();
    let neutral=||Block::Paragraph(vec![RichSpan::plain("18 (+4)")]);
    let frame=|direction:Option<&str>,children:Vec<Block>|Block::Frame(FrameSpec {
        style:ObjectStyle { paragraph_dir:direction.map(str::to_owned),..ObjectStyle::default() },
        columns:1,children,
    });
    doc.blocks.push(frame(Some("ltr"),vec![neutral(),frame(None,vec![neutral()]),frame(Some("rtl"),vec![neutral()])]));
    doc.blocks.push(frame(Some("auto"),vec![neutral()]));
    let mut fonts=cosmic_text::FontSystem::new();
    let pages=layout_pages(&doc,&mut fonts).unwrap();
    let directions:Vec<_>=pages.iter().flatten().filter_map(|cmd|match cmd{
        DrawCmd::RichLine{spans,rtl,..} if plain_text(spans)=="18 (+4)" =>Some(*rtl),
        _=>None,
    }).collect();
    assert_eq!(directions,vec![false,true,true,true]);
}

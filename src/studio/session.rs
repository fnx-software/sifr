use super::{Project, ProjectInfo, Registry, TextFile};
use crate::{layout::LayoutCache, parser, renderer};
use base64::{Engine as _, engine::general_purpose::STANDARD};
use cosmic_text::{FontSystem, SwashCache};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap,fs,io::Write,path::Path};

pub const MAX_PAGES:usize=256;
const MAX_DRAFTS:usize=16;
const MAX_OUTPUT:usize=64*1024*1024;

#[derive(Debug,Serialize)]
pub struct Preview {
    pub page:usize,
    pub pages:usize,
    pub png_base64:String,
    pub reused_blocks:usize,
}

#[derive(Clone,Copy,Debug,Deserialize)]
#[serde(rename_all="lowercase")]
pub enum PreviewFormat { Pdf, Png }

pub struct StudioSession {
    project:Project,
    fonts:FontSystem,
    swash:SwashCache,
    layout:LayoutCache,
}

impl StudioSession {
    pub fn open(entry:&Path)->Result<Self,String>{Self::from_project(Project::open(entry)?)}
    pub fn new_from_template(id:&str,destination:&Path)->Result<Self,String>{
        Self::from_project(super::registry::create_from_template(id,destination)?)
    }
    fn from_project(project:Project)->Result<Self,String>{
        project.info()?;
        Ok(Self{project,fonts:FontSystem::new(),swash:SwashCache::new(),layout:LayoutCache::default()})
    }
    pub fn info(&self)->Result<ProjectInfo,String>{self.project.info()}
    /// Scoped read handle; no renderer state is shared.
    pub fn project_snapshot(&self)->Project{self.project.clone()}
    pub fn read(&self,path:&str)->Result<TextFile,String>{self.project.read(path)}
    pub fn save(&self,path:&str,expected:&str,text:&str)->Result<TextFile,String>{self.project.save(path,expected,text)}
    pub fn registry(&self)->Result<Registry,String>{Registry::discover(&self.project)}
    pub fn invocation(&self,name:&str,values:&BTreeMap<String,String>)->Result<String,String>{
        self.registry()?.invocation(name,values)
    }

    /// Layout and paint with the real engine. Only the selected raster page
    /// crosses IPC; authored markup never enters the WebView.
    pub fn preview(&mut self,requested:usize)->Result<Preview,String>{
        let doc=parser::load_project_document(self.project.entry(),self.project.root())?;
        self.paint_preview(doc,requested)
    }

    /// Compatibility helper for a single unsaved editor buffer.
    pub fn preview_draft(&mut self,path:&str,text:String,requested:usize)->Result<Preview,String>{
        self.preview_drafts(BTreeMap::from([(path.to_owned(),text)]),requested)
    }

    /// A bounded snapshot of all unsaved editor buffers. Every supplied path
    /// is validated even if the current document does not reference it.
    /// Never write drafts to disk or allow script execution.
    pub fn preview_drafts(&mut self,drafts:BTreeMap<String,String>,requested:usize)->Result<Preview,String>{
        if drafts.len()>MAX_DRAFTS{return Err("Preview exceeds 16 draft files".into());}
        let mut bytes=0usize;
        let mut validated=BTreeMap::new();
        for (path,text) in drafts {
            bytes=bytes.saturating_add(text.len());
            if bytes>parser::scope::MAX_TEXT{return Err("Combined drafts exceed 1 MiB".into());}
            let path=self.project.editable_path(&path)?;
            if validated.insert(path,text).is_some(){return Err("Duplicate canonical draft path".into());}
        }
        let doc=parser::load_project_drafts(self.project.entry(),self.project.root(),validated)?;
        self.paint_preview(doc,requested)
    }

    fn paint_preview(&mut self,doc:parser::LoadedDoc,requested:usize)->Result<Preview,String>{
        let (pages,reuse)=self.layout.update_bounded(&doc,&mut self.fonts,MAX_PAGES)?;
        let count=pages.len();
        if count==0{return Err("No pages generated".into());}
        let page=requested.min(count-1);
        let png=renderer::render_page_png(&doc,&pages[page],&mut self.fonts,&mut self.swash)?;
        if png.len()>MAX_OUTPUT{return Err("Preview exceeds 64 MiB".into());}
        Ok(Preview{page,pages:count,png_base64:STANDARD.encode(png),reused_blocks:reuse.reused_blocks})
    }

    /// An explicitly selected NEW destination; never replace any existing
    /// file. PDF contains the whole document; PNG is the selected trim page.
    pub fn export_new(&mut self,destination:&Path,format:PreviewFormat,page:usize)->Result<(),String>{
        let ext=match format{PreviewFormat::Pdf=>"pdf",PreviewFormat::Png=>"png"};
        if destination.extension().and_then(|s|s.to_str())!=Some(ext){
            return Err(format!("Choose a new .{ext} destination"));
        }
        // Build first. A rejected source never creates an output.
        let doc=parser::load_project_document(self.project.entry(),self.project.root())?;
        let (pages,_)=self.layout.update_bounded(&doc,&mut self.fonts,MAX_PAGES)?;
        let bytes=match format{
            PreviewFormat::Pdf=>renderer::render_pdf_document(&doc,pages,&mut self.fonts)?,
            PreviewFormat::Png=>renderer::render_page_png(&doc,pages.get(page).ok_or("Invalid page")?,&mut self.fonts,&mut self.swash)?,
        };
        if bytes.len()>MAX_OUTPUT{return Err("Export exceeds 64 MiB".into());}
        // Exclusive create prevents replacing existing source/output or an
        // existing symlink, including a race after the native save dialog.
        let mut file=fs::OpenOptions::new().write(true).create_new(true).open(destination).map_err(|e|format!("Cannot create new export: {e}"))?;
        if let Err(e)=file.write_all(&bytes).and_then(|_|file.sync_all()){
            drop(file);
            let _=fs::remove_file(destination);
            return Err(format!("Cannot write export: {e}"));
        }
        Ok(())
    }
}

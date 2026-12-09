#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
use sifr::studio::{edit_primitive_style, Preview, PreviewFormat, ProjectInfo, Registry, StudioSession, TemplateEntry, TextFile};
use std::{collections::BTreeMap, sync::mpsc, thread};
use tauri::{AppHandle, Emitter, State};
use tauri_plugin_dialog::DialogExt;

// One worker owns FontSystem and the incremental layout cache. No unbounded
// task queue and no engine objects shared across native UI threads.
type Task = Box<dyn FnOnce(&mut Option<StudioSession>) + Send>;
#[derive(Clone)]
struct Worker(mpsc::SyncSender<Task>);
impl Worker {
    fn start() -> Self {
        let (tx, rx) = mpsc::sync_channel::<Task>(1);
        thread::spawn(move || {
            let mut session = None;
            while let Ok(task) = rx.recv() { task(&mut session); }
        });
        Self(tx)
    }
    async fn call<T: Send + 'static>(
        self, f: impl FnOnce(&mut Option<StudioSession>) -> Result<T, String> + Send + 'static,
    ) -> Result<T, String> {
        let (tx, rx) = mpsc::sync_channel(1);
        self.0.try_send(Box::new(move |session| { let _ = tx.send(f(session)); }))
            .map_err(|_| "Studio worker is busy or disconnected".to_owned())?;
        tauri::async_runtime::spawn_blocking(move || rx.recv().map_err(|_| "Studio worker stopped".to_owned())?)
            .await.map_err(|e| e.to_string())?
    }
}

fn session(s: &mut Option<StudioSession>) -> Result<&mut StudioSession, String> {
    s.as_mut().ok_or("Open a project first".into())
}

#[tauri::command]
async fn open_project(app: AppHandle, worker: State<'_, Worker>) -> Result<Option<ProjectInfo>, String> {
    let worker = worker.inner().clone();
    let selected = tauri::async_runtime::spawn_blocking(move ||
        app.dialog().file().add_filter("Sifr document", &["sifr"]).blocking_pick_file()
    ).await.map_err(|e| e.to_string())?;
    let Some(selected) = selected else { return Ok(None); };
    let path = selected.into_path().map_err(|e| e.to_string())?;
    worker.call(move |s| {
        let project = StudioSession::open(&path)?;
        let info = project.info()?;
        *s = Some(project);
        Ok(Some(info))
    }).await
}

#[tauri::command]
fn list_templates() -> Result<Vec<TemplateEntry>, String> { Registry::templates() }

#[tauri::command]
async fn new_project(app: AppHandle, worker: State<'_, Worker>, template: String, name: String)
    -> Result<Option<ProjectInfo>, String> {
    if name.is_empty() || name.len() > 64 || !name.bytes().all(|c| c.is_ascii_alphanumeric() || c==b'-' || c==b'_') {
        return Err("Project name: 1–64 ASCII letters, digits, hyphens or underscores".into());
    }
    let worker=worker.inner().clone();
    let parent=tauri::async_runtime::spawn_blocking(move ||
        app.dialog().file().set_title("Select the parent folder for your new project").blocking_pick_folder()
    ).await.map_err(|e|e.to_string())?;
    let Some(parent)=parent else{return Ok(None)};
    let destination=parent.into_path().map_err(|e|e.to_string())?.join(name);
    worker.call(move |s|{
        let project=StudioSession::new_from_template(&template,&destination)?;
        let info=project.info()?;
        *s=Some(project);
        Ok(Some(info))
    }).await
}

#[tauri::command]
async fn read_file(worker: State<'_, Worker>, path: String) -> Result<TextFile, String> {
    worker.inner().clone().call(move |s|session(s)?.read(&path)).await
}

#[tauri::command]
async fn save_file(worker: State<'_, Worker>, path:String, expected:String, text:String) -> Result<TextFile,String> {
    worker.inner().clone().call(move |s|session(s)?.save(&path,&expected,&text)).await
}

#[tauri::command]
async fn get_registry(worker:State<'_,Worker>)->Result<Registry,String>{
    worker.inner().clone().call(move |s|session(s)?.registry()).await
}

#[tauri::command]
async fn build_invocation(worker:State<'_,Worker>,name:String,values:BTreeMap<String,String>)->Result<String,String>{
    worker.inner().clone().call(move |s|session(s)?.invocation(&name,&values)).await
}

#[tauri::command]
fn patch_style(source:String,id:String,property:String,value:Option<String>)->Result<String,String>{
    edit_primitive_style(&source,&id,&property,value.as_deref())
}

#[tauri::command]
async fn render_preview(worker:State<'_,Worker>,page:usize,path:Option<String>,text:Option<String>)->Result<Preview,String>{
    worker.inner().clone().call(move |s|{
        let s=session(s)?;
        match (path,text) {
            (Some(path),Some(text))=>s.preview_draft(&path,text,page),
            (None,None)=>s.preview(page),
            _=>Err("Incomplete editor draft".into()),
        }
    }).await
}

#[tauri::command]
async fn export_document(app:AppHandle,worker:State<'_,Worker>,format:PreviewFormat,page:usize)->Result<bool,String>{
    let worker=worker.inner().clone();
    let ext=match format {PreviewFormat::Pdf=>"pdf",PreviewFormat::Png=>"png"};
    let selected=tauri::async_runtime::spawn_blocking(move ||
        app.dialog().file().set_title("Export to a new file").set_file_name(format!("document.{ext}"))
            .add_filter(ext,&[ext]).blocking_save_file()
    ).await.map_err(|e|e.to_string())?;
    let Some(selected)=selected else{return Ok(false)};
    let destination=selected.into_path().map_err(|e|e.to_string())?;
    worker.call(move |s|{session(s)?.export_new(&destination,format,page)?;Ok(true)}).await
}

#[tauri::command]
fn close_studio(app:AppHandle) { app.exit(0); }

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(Worker::start())
        .on_window_event(|window,event| {
            if let tauri::WindowEvent::CloseRequested { api, .. }=event {
                api.prevent_close();
                let _=window.emit("studio-close-request",());
            }
        })
        .invoke_handler(tauri::generate_handler![open_project,list_templates,new_project,read_file,save_file,
            get_registry,build_invocation,patch_style,render_preview,export_document,close_studio])
        .run(tauri::generate_context!())
        .expect("Could not run Sifr Studio");
}

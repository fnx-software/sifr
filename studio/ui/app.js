"use strict";
import {createWorkbench} from "./workbench/index.tsx";
import {sourceSnapshot} from "./editor/model.js";
const $ = id => document.getElementById(id);
const invoke = (command,args={}) => {
  if (!window.__TAURI__?.core?.invoke) return Promise.reject(new Error("Run this interface inside Sifr Studio (Tauri)."));
  return window.__TAURI__.core.invoke(command,args);
};
const state={project:null,file:null,saved:"",registry:null,category:"primitives",selection:null,page:0,pages:0,revision:0,busy:false,rendering:false,timer:null,previewValid:false};
let outlineTimer;
const MAX_OPEN_TABS=16;
const tabs=new Map();
// Only modified text is overlaid. The native loader enforces the same
// 16-file / 1 MiB aggregate budget and validates all paths independently.
const drafts=new Map();
const workbench=createWorkbench({openFile:path=>void switchFile(path),closeTab:path=>void closeTab(path)});
const editor=window.SifrEditor.create($("source"),{
  change:()=>{edited();scheduleOutline();},
  position:p=>{
    $("cursor-position").textContent="Ln "+p.line+", Col "+p.column+" · "+p.lines+" lines";
    $("line-ending").textContent=p.ending;
    $("line-ending").title=p.ending==="Mixed EOL"?"Mixed line endings are preserved until edited; edits normalize to LF.":p.ending;
  },
  save:()=>void save(),
  error:message=>status(message,true)
});
function scheduleOutline(){
  clearTimeout(outlineTimer);
  outlineTimer=setTimeout(renderOutline,120);
}
function renderOutline(){
  const outline=$("outline");
  outline.replaceChildren(new Option("Jump to section…",""));
  if(!state.file)return;
  for(const item of editor.outline()){
    const label=(item.level?"· ".repeat(item.level-1):"")+item.label.slice(0,120)+" · L"+item.line;
    outline.add(new Option(label,String(item.offset)));
  }
  outline.disabled=state.busy||outline.options.length<=1;
}
$("outline").addEventListener("change",()=>{
  const value=$("outline").value;
  if(value!==""&&!state.busy)editor.jump(Number(value));
  $("outline").value="";
});
for(const [id,action] of [["undo",()=>editor.undo()],["redo",()=>editor.redo()],["find",()=>editor.find()],["goto-line",()=>editor.goToLine()],["complete",()=>editor.complete()]]){
  $(id).addEventListener("click",()=>{if(!state.busy&&state.file)action();});
}
// The editor owns its completion popup. A mouse press on Suggest must not
// blur the editor: CodeMirror schedules closeCompletion after a blur, which
// can race with the explicit startCompletion (notably on macOS WebKit).
// Keep normal keyboard focus/activation and normal blur elsewhere.
$("complete").addEventListener("mousedown",event=>{
  if(event.button===0&&!$("complete").disabled)event.preventDefault();
});
$("wrap").addEventListener("click",()=>{
  if(state.busy||!state.file)return;
  const wrap=$("wrap").getAttribute("aria-pressed")!=="true";
  $("wrap").setAttribute("aria-pressed",String(wrap));editor.setWrap(wrap);
});
const dirty=()=>drafts.has(state.file);
const anyDirty=()=>drafts.size>0;
function status(message,error=false){$("status").removeAttribute("data-preview-error");$("status").textContent=String(message);$("status").toggleAttribute("data-error",error);}
function label(node,message,error=false){node.textContent=message;node.toggleAttribute("data-error",error);}
function errorText(error){return error instanceof Error?error.message:String(error);}
function controls(){
  editor.setReadOnly(state.busy);
  const nativeBusy=state.busy||state.rendering;
  for(const id of ["undo","redo","find","goto-line","complete","wrap"])$(id).disabled=state.busy||!state.file;
  $("outline").disabled=state.busy||$("outline").options.length<=1;
  $("save").disabled=nativeBusy||!dirty();
  $("save-all").disabled=nativeBusy||!anyDirty();
  $("open").disabled=nativeBusy;$("new").disabled=nativeBusy;
  $("reload-file").disabled=nativeBusy||!state.file;
  $("refresh-registry").disabled=nativeBusy||!state.project;
  $("registry-search").disabled=!state.registry;
  $("registry-kind").disabled=!state.registry;
  for(const el of $("inspector-detail").querySelectorAll("[data-registry-action]"))el.disabled=nativeBusy;
  $("refresh").disabled=nativeBusy||!state.project;
  $("export").disabled=nativeBusy||!state.project||anyDirty()||!state.previewValid;
  $("prev").disabled=nativeBusy||!state.previewValid||state.page===0;
  $("next").disabled=nativeBusy||!state.previewValid||state.page+1>=state.pages;
  $("save-state").textContent=state.file?(dirty()?"Unsaved changes":"Saved"):"No file selected";
  for(const el of $("files").querySelectorAll("button")) el.disabled=state.busy;
  for(const button of $("files").querySelectorAll("button[data-file]")){
    const modified=drafts.has(button.dataset.file);
    button.dataset.dirty=String(modified);
    button.setAttribute("aria-label",button.dataset.file+(modified?" (unsaved)":""));
  }
  workbench.update({files:state.project?.files??[],tabs:[...tabs.keys()],active:state.file,dirtyPaths:[...drafts.keys()],busy:state.busy});
}
// Scoped read_file uses an independent native reader. Mutations remain serialized.
async function run(task,independentRead=false){
  if(state.busy||(!independentRead&&state.rendering))return false;
  state.busy=true;controls();
  try {await task();return true;}
  catch(error){status(errorText(error),true);return false;}
  finally {state.busy=false;controls();}
}
function ask(dialog){
  if(document.querySelector("dialog[open]"))return Promise.resolve("cancel");
  return new Promise(resolve=>{
    dialog.returnValue="cancel";
    dialog.addEventListener("close",()=>resolve(dialog.returnValue),{once:true});
    dialog.showModal();
  });
}
async function canDiscard(paths){
  const modified=paths.filter(path=>drafts.has(path));
  if(!modified.length)return true;
  if(document.querySelector("dialog[open]"))return false;
  $("discard-message").textContent=modified.length===1
    ?"Discard unsaved changes to "+modified[0]+"? Saved files will not be affected."
    :"Discard unsaved changes to "+modified.length+" files? Saved files will not be affected.";
  return await ask($("confirm-dialog"))==="discard";
}
function renderFiles(){
  $("files").replaceChildren();
  for(const path of state.project?.files??[]){
    const b=document.createElement("button");b.type="button";b.textContent=path;b.title=path;b.dataset.file=path;
    b.setAttribute("aria-current",String(path===state.file));b.addEventListener("click",()=>switchFile(path));$("files").append(b);
  }
}
function setFile(file,session=null){
  state.file=file.path;state.saved=file.text;
  if(session)editor.restoreSession(file.path,session);else editor.reset(file.path,file.text);
  tabs.set(file.path,{file,session:null});
  editor.setContext(state.registry,state.project?.files??[]);renderOutline();
  $("direction").value=editor.direction;$("wrap").setAttribute("aria-pressed",String(editor.wrap));
  $("file-name").textContent=file.path;$("file-name").title=file.path;
  $("source-kind").textContent=file.path.split(".").pop().toUpperCase();
  renderFiles();renderDetail();controls();
}
function invalidatePreview(){
  state.revision++;state.previewValid=false;
  label($("preview-state"),"Waiting for layout…");controls();schedulePreview(0);
}
function activateFile(file,session){
  if(state.file)tabs.set(state.file,{file:{path:state.file,text:state.saved},session:editor.captureSession()});
  setFile(file,session);
  // Selection does not change the document-wide draft snapshot.
  status("File opened.");
}
async function switchFile(path){
  if(state.busy||path===state.file||!state.project?.files.includes(path))return false;
  if(!tabs.has(path)&&tabs.size>=MAX_OPEN_TABS){status("Close a tab before opening another (16 open-file limit).",true);return false;}
  if(document.querySelector("dialog[open]"))return false;
  const cached=tabs.get(path);
  if(cached){activateFile(cached.file,cached.session);editor.view.focus();return true;}
  const opened=await run(async()=>{activateFile(await invoke("read_file",{path}),null);},true);
  if(opened)editor.view.focus();
  return opened;
}
async function closeTab(path){
  if(state.busy||!tabs.has(path)||tabs.size===1)return;
  if(!await canDiscard([path])||state.busy)return;
  if(path===state.file){
    const next=[...tabs.keys()].find(key=>key!==path);
    if(!await switchFile(next))return;
  }
  tabs.delete(path);
  if(drafts.delete(path))invalidatePreview();
  else controls();
}
async function setProject(project){
  if(!project)return;
  clearTimeout(state.timer);
  tabs.clear();drafts.clear();
  state.project=project;state.file=null;state.saved="";editor.reset(null,"");renderOutline();
  state.page=0;state.pages=0;state.previewValid=false;state.revision++;state.selection=null;state.registry=null;
  state.category="primitives";
  $("registry-search").value="";
  $("registry-kind").replaceChildren(new Option("All kinds",""));
  label($("registry-state"),"Loading registry…");
  editor.setContext(null,project.files);
  $("page-image").hidden=true;$("page-image").removeAttribute("src");$("preview-empty").hidden=false;
  $("page-count").textContent="— / —";$("project-label").textContent=project.name;
  $("file-name").textContent="Source";renderFiles();renderRegistry();
  setFile(await invoke("read_file",{path:project.entry}));
  await loadRegistry();
  status("Project opened. Scripts are disabled.");
}
async function loadRegistry(){
  try{
    state.registry=await invoke("get_registry");
    editor.setContext(state.registry,state.project?.files??[]);
    label($("registry-state"),state.registry.primitives.length+" native · "+state.registry.components.length+" project");
    if(state.selection&&!currentItems().some(x=>x.id===state.selection))state.selection=null;
    renderRegistry();
  }catch(error){
    label($("registry-state"),state.registry?"Registry error — showing last valid list":"Registry unavailable",true);
    status(errorText(error),true);
  }
}
$("open").addEventListener("click",async()=>{
  if(state.busy||state.rendering||!await canDiscard([...drafts.keys()]))return;
  if(await run(async()=>setProject(await invoke("open_project"))))schedulePreview(0);
});
$("new").addEventListener("click",async()=>{
  if(state.busy||state.rendering||!await canDiscard([...drafts.keys()]))return;
  let templates;
  if(!await run(async()=>{templates=await invoke("list_templates");}))return;
  $("template-select").replaceChildren(...templates.map(t=>new Option(t.title+" — "+t.description,t.id)));
  $("project-name").value="my-book";
  if(await ask($("new-dialog"))!=="create")return;
  if(await run(async()=>setProject(await invoke("new_project",{template:$("template-select").value,name:$("project-name").value}))))schedulePreview(0);
});
async function savePaths(paths){
  const targets=paths.filter(path=>drafts.has(path));
  if(!targets.length)return;
  if(state.busy||state.rendering||document.querySelector("dialog[open]")){
    status("Another native operation is running; your changes remain unsaved.");return;
  }
  await run(async()=>{
    let completed=0;
    let failure=null;
    for(const path of targets){
      const entry=tabs.get(path);
      if(!entry){failure="Missing open file: "+path;break;}
      try{
        const saved=await invoke("save_file",{path,expected:entry.file.text,text:drafts.get(path)});
        // Keep undo history but rebase the byte-exact saved snapshot.
        if(path===state.file){
          state.saved=saved.text;editor.markSaved(saved.text);
        }else if(entry.session){
          entry.session.snapshot=sourceSnapshot(saved.text);
        }
        entry.file=saved;drafts.delete(path);completed++;
      }catch(error){
        failure=path+": "+errorText(error);break;
      }
    }
    if(completed){invalidatePreview();await loadRegistry();}
    if(failure)status("Saved "+completed+" of "+targets.length+" files. "+failure+" — remaining changes kept.",true);
    else status(targets.length===1?"Saved "+targets[0]:"Saved "+completed+" files.");
  });
}
function save(){return savePaths([state.file]);}
function saveAll(){return savePaths([...drafts.keys()]);}
$("save").addEventListener("click",save);
$("save-all").addEventListener("click",saveAll);
$("reload-file").addEventListener("click",async()=>{
  if(state.busy||state.rendering||!state.file||!await canDiscard([state.file]))return;
  await run(async()=>{
    const file=await invoke("read_file",{path:state.file});
    drafts.delete(file.path);setFile(file);invalidatePreview();await loadRegistry();status("Reloaded from disk.");
  });
});
$("refresh-registry").addEventListener("click",()=>run(loadRegistry));
function edited(){
  if(!state.file)return;
  const text=editor.value;
  if(text===state.saved)drafts.delete(state.file);
  else drafts.set(state.file,text);
  state.revision++;state.previewValid=false;
  label($("preview-state"),"Waiting for layout…");controls();schedulePreview(350);
}
$("direction").addEventListener("change",()=>editor.setDirection($("direction").value));
function schedulePreview(delay=350){
  clearTimeout(state.timer);
  if(!state.project)return;
  state.timer=setTimeout(()=>{if(state.busy||state.rendering){schedulePreview(150);return;}void preview(state.page);},delay);
}
async function preview(page){
  if(!state.project||state.busy||state.rendering)return;
  const revision=state.revision,unsaved=anyDirty();
  const snapshot=Object.fromEntries(drafts);
  state.rendering=true;controls();
  label($("preview-state"),"Rendering…");
  try{
      const result=await invoke("render_preview",{page,drafts:snapshot});
      if(revision!==state.revision)return;
      state.page=result.page;state.pages=result.pages;state.previewValid=true;
      $("page-image").src="data:image/png;base64,"+result.png_base64;
      $("page-image").alt="Rendered page "+(state.page+1)+" of "+state.pages;
      $("page-image").hidden=false;$("preview-empty").hidden=true;
      $("page-count").textContent=(state.page+1)+" / "+state.pages;
      label($("preview-state"),unsaved?"Unsaved draft"+(Object.keys(snapshot).length>1?"s ("+Object.keys(snapshot).length+")":"")+" · Native preview":"Up to date");
      $("metrics").textContent=result.reused_blocks+" blocks reused";
      if($("status").hasAttribute("data-preview-error")){
        $("status").removeAttribute("data-preview-error");status("Preview updated.");
      }
  }catch(error){
    if(revision!==state.revision)return;
    state.previewValid=false;label($("preview-state"),"Layout error · last good preview",true);
    status(errorText(error),true);$("status").setAttribute("data-preview-error","");
  }finally{state.rendering=false;controls();}
}
$("refresh").addEventListener("click",()=>preview(state.page));
$("prev").addEventListener("click",()=>preview(Math.max(0,state.page-1)));
$("next").addEventListener("click",()=>preview(state.page+1));
$("zoom").addEventListener("change",()=>{$("preview-scroll").dataset.zoom=$("zoom").value;});
$("export").addEventListener("click",async()=>{
  if(state.busy||state.rendering||anyDirty()||!state.previewValid)return;
  if(await ask($("export-dialog"))!=="export")return;
  await run(async()=>{if(await invoke("export_document",{format:$("export-format").value,page:state.page}))status("Export completed.");});
});
function currentItems(){
  if(!state.registry)return [];
  if(state.category==="primitives")return state.registry.primitives.map(p=>({
    id:p.id,title:p.id.replace(/_/g," "),subtitle:p.kind,kind:p.kind,data:p,
    search:[p.id,p.id.replace(/_/g," "),p.kind,p.customization,...p.properties,...p.formats].join(" ").toLowerCase()
  }));
  return state.registry.components.map(c=>({
    id:c.metadata.name,title:c.metadata.title||c.metadata.name,subtitle:c.metadata.kind+" · "+c.source,
    kind:c.metadata.kind,source:c.source,data:c.metadata,
    search:[c.metadata.name,c.metadata.title,c.metadata.description,c.metadata.kind,c.source,
      ...Object.entries(c.metadata.fields??{}).flatMap(([name,spec])=>[name,spec.label,spec.type])].join(" ").toLowerCase()
  }));
}
function renderRegistryKinds(items){
  const filter=$("registry-kind"),selected=filter.value;
  const kinds=[...new Set(items.map(item=>item.kind))].sort();
  filter.replaceChildren(new Option("All kinds",""),...kinds.map(kind=>new Option(kind,kind)));
  filter.value=kinds.includes(selected)?selected:"";
}
function selectRegistry(id){
  state.selection=id;
  for(const button of $("registry-list").querySelectorAll("button")){
    button.setAttribute("aria-current",String(button.dataset.registryId===id));
  }
  renderDetail();controls();
}
function renderRegistry(){
  $("tab-primitives").setAttribute("aria-pressed",String(state.category==="primitives"));
  $("tab-components").setAttribute("aria-pressed",String(state.category==="components"));
  const all=currentItems();
  renderRegistryKinds(all);
  const kind=$("registry-kind").value;
  const words=$("registry-search").value.trim().toLowerCase().split(/\s+/).filter(Boolean);
  const items=all.filter(item=>(!kind||item.kind===kind)&&words.every(word=>item.search.includes(word)));
  if(state.selection&&!items.some(item=>item.id===state.selection))state.selection=null;
  $("registry-count").textContent=state.registry?items.length+" of "+all.length+" items":"";
  const list=$("registry-list");list.replaceChildren();
  for(const item of items){
    const b=document.createElement("button");b.type="button";b.textContent=item.title;
    b.dataset.registryId=item.id;b.setAttribute("aria-current",String(item.id===state.selection));
    const small=document.createElement("span");small.textContent=item.subtitle;b.append(small);
    b.addEventListener("click",()=>selectRegistry(item.id));list.append(b);
  }
  if(!items.length){
    const p=document.createElement("p");p.className="empty";
    p.textContent=!state.project?"Open a project to inspect components.":!state.registry?"Registry unavailable. Reload to try again.":all.length?"No matching items. Change the search or kind.":"No items in this category.";
    list.append(p);
    if(all.length){
      const clear=el("button","Clear filters");clear.type="button";
      clear.addEventListener("click",()=>{$("registry-search").value="";$("registry-kind").value="";renderRegistry();$("registry-search").focus();});
      list.append(clear);
    }
  }
  renderDetail();controls();
}
function changeRegistryCategory(category){
  if(state.category===category)return;
  state.category=category;state.selection=null;$("registry-kind").value="";renderRegistry();
}
$("tab-primitives").addEventListener("click",()=>changeRegistryCategory("primitives"));
$("tab-components").addEventListener("click",()=>changeRegistryCategory("components"));
$("registry-search").addEventListener("input",renderRegistry);
$("registry-kind").addEventListener("change",renderRegistry);
function el(tag,text){const node=document.createElement(tag);if(text!==undefined)node.textContent=String(text);return node;}
function field(labelText,control){const l=el("label",labelText);l.append(control);return l;}
function renderDetail(){
  const panel=$("inspector-detail");panel.replaceChildren();
  const item=currentItems().find(x=>x.id===state.selection);if(!item)return;
  panel.append(el("h3",item.title));
  if(state.category==="primitives"){
    const d=item.data;panel.append(el("p",d.customization),el("p","Formats: "+d.formats.join(", ")));
    if(!d.properties.length)return;
    if(!state.file?.endsWith(".toml")){panel.append(el("p","Select a theme or data TOML file to edit a native override."));return;}
    const property=el("select");for(const p of d.properties)property.add(new Option(p.replaceAll("_"," "),p));
    const value=el("input");value.type="text";value.maxLength=100;
    const hint=el("p","Lengths are points. RGB values: 21, 70, 110. This action normalizes TOML formatting and comments; review before saving.");
    const apply=el("button","Apply to editor");const remove=el("button","Remove property");
    apply.dataset.registryAction="";remove.dataset.registryAction="";
    const update=async(removeValue)=>{
      if(state.busy)return;
      const revision=state.revision;
      await run(async()=>{
        const text=await invoke("patch_style",{source:editor.value,id:d.id,property:property.value,value:removeValue?null:value.value});
        if(revision!==state.revision){status("Editor changed; apply the style again.",true);return;}
        editor.applyEdit(text);status("Style updated in the unsaved buffer.");
      });
    };
    apply.addEventListener("click",()=>update(false));remove.addEventListener("click",()=>update(true));
    panel.append(field("Property",property),field("Override value",value),hint,apply,remove);
  }else{
    const d=item.data;
    panel.append(el("p",d.name+" · "+d.kind+(d.version?" · v"+d.version:"")+(d.api!=null?" · API "+d.api:"")));
    if(d.description)panel.append(el("p",d.description));
    const declaration=el("p","Declaration: "+item.source);panel.append(declaration);
    if(state.project?.files.includes(item.source)&&state.file!==item.source){
      const open=el("button","Open declaration");open.type="button";open.dataset.registryAction="";
      open.addEventListener("click",()=>switchFile(item.source));panel.append(open);
    }
    const fields=Object.entries(d.fields??{});
    panel.append(el("p",fields.length+" declared "+(fields.length===1?"field":"fields")));
    if(d.kind==="programmable")panel.append(el("p","Programmable · metadata only. Script execution is disabled in this Studio slice."));
    if(!state.file?.endsWith(".sifr")){panel.append(el("p","Select a .sifr source file to insert this component."));return;}
    const form=el("form"),inputs=[];
    for(const [name,spec] of fields){
      let control;
      if(spec.type==="boolean"||spec.type==="enum"){
        control=el("select");control.add(new Option("Use default / omit",""));
        for(const choice of spec.type==="boolean"?["true","false"]:spec.choices??[])control.add(new Option(choice,choice));
      }else{
        control=el("input");control.type=spec.type==="integer"||spec.type==="number"?"number":"text";
        if(control.type==="number"){control.step=spec.type==="integer"?"1":"any";if(spec.min!=null)control.min=spec.min;if(spec.max!=null)control.max=spec.max;}
        else control.maxLength=spec.max_length??2048;
      }
      control.required=spec.required??(spec.default==null);
      if(spec.default!=null)control.value=String(spec.default);
      form.append(field((spec.label||name)+(control.required?" *":""),control));
      const constraints=[spec.type,control.required?"Required":"Optional"];
      if(spec.min!=null)constraints.push("min "+spec.min);
      if(spec.max!=null)constraints.push("max "+spec.max);
      if(spec.min_length!=null)constraints.push("min "+spec.min_length+" bytes");
      if(spec.max_length!=null)constraints.push("max "+spec.max_length+" bytes");
      form.append(el("p",constraints.join(" · ")));
      if(spec.description)form.append(el("p",spec.description));
      inputs.push([name,control]);
    }
    const insert=el("button","Insert component");insert.type="submit";insert.className="primary";insert.dataset.registryAction="";form.append(insert);
    form.addEventListener("submit",async event=>{
      event.preventDefault();if(state.busy)return;
      const rev=state.revision,values=Object.fromEntries(inputs.filter(([,v])=>v.value!=="").map(([k,v])=>[k,v.value]));
      await run(async()=>{
        const directive=await invoke("build_invocation",{name:d.name,values});
        if(rev!==state.revision){status("Editor changed; insert again.",true);return;}
        editor.insert("\n"+directive+"\n");status("Component inserted into source.");
      });
    });
    panel.append(form);
  }
}
document.addEventListener("keydown",event=>{
  if(!(event.metaKey||event.ctrlKey))return;
  if(event.key.toLowerCase()==="s"){event.preventDefault();if(event.shiftKey)void saveAll();else void save();}
  if(event.key.toLowerCase()==="o"){event.preventDefault();$("open").click();}
});
if(window.__TAURI__?.event?.listen){
  window.__TAURI__.event.listen("studio-close-request",async()=>{if(!state.busy&&await canDiscard([...drafts.keys()]))await invoke("close_studio");})
    .catch(error=>status(errorText(error),true));
}else status("Launch using the Tauri desktop binary. Native commands are unavailable in a plain browser.",true);
controls();

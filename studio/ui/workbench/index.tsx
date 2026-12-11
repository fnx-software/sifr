import {useEffect,useLayoutEffect,useRef,useState} from "react";
import {createPortal} from "react-dom";
import {createRoot} from "react-dom/client";

interface Snapshot {
  files: readonly string[];
  tabs: readonly string[];
  active: string|null;
  dirtyPaths: readonly string[];
  busy: boolean;
}
interface Actions {openFile(path:string):void;closeTab(path:string):void}
type Panel="explorer"|"preview"|"registry";
type Mode="files"|"commands";
const labels:Record<Panel,string>={explorer:"Project explorer",preview:"Page preview",registry:"Component registry"};
const selectors:Record<Panel,string>={explorer:".sidebar",preview:".preview",registry:".inspector"};
const keys=Object.keys(labels) as Panel[];
function host(id:string):HTMLElement{
  const node=document.getElementById(id);if(!node)throw Error("Missing workbench host: "+id);return node;
}
function PanelIcon({panel}:{panel:Panel}){
  return <svg width="19" height="19" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.6" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
    {panel==="explorer"?<path d="M4 7V4h7l3 3h6v13H4ZM4 10h16"/>:panel==="preview"?<><rect x="5" y="3" width="14" height="18" rx="1"/><path d="M8 8h8M8 12h8M8 16h5"/></>:<path d="m12 3 9 5-9 5-9-5ZM3 12l9 5 9-5M3 16l9 5 9-5"/>}
  </svg>;
}
function Workbench({snapshot,actions}:{snapshot:Snapshot;actions:Actions}){
  const [panels,setPanels]=useState<Record<Panel,boolean>>({explorer:true,preview:true,registry:true});
  const [mode,setMode]=useState<Mode|null>(null);
  const [query,setQuery]=useState("");
  const [selected,setSelected]=useState(0);
  const dialog=useRef<HTMLDialogElement>(null);
  const input=useRef<HTMLInputElement>(null);
  const toggle=(panel:Panel)=>setPanels(old=>({...old,[panel]:!old[panel]}));
  const show=(next:Mode)=>{setQuery("");setSelected(0);setMode(next);};
  useLayoutEffect(()=>{for(const panel of keys){const el=document.querySelector<HTMLElement>(selectors[panel]);if(el)el.hidden=!panels[panel];}},[panels]);
  useEffect(()=>{
    const onKey=(event:KeyboardEvent)=>{
      if(!(event.metaKey||event.ctrlKey)||event.altKey||event.key.toLowerCase()!=="p")return;
      if(document.querySelector("dialog[open]")&&!dialog.current?.open)return;
      event.preventDefault();show(event.shiftKey?"commands":"files");
    };
    document.addEventListener("keydown",onKey);return()=>document.removeEventListener("keydown",onKey);
  },[]);
  useEffect(()=>{
    const node=dialog.current;if(!node)return;
    if(mode){if(!node.open)node.showModal();input.current?.focus();}
    else if(node.open)node.close();
  },[mode]);
  const words=query.trim().toLowerCase().split(/\s+/).filter(Boolean);
  const entries=mode==="commands"?keys.map(panel=>({id:panel,title:(panels[panel]?"Hide ":"Show ")+labels[panel],detail:"Workspace command",run:()=>toggle(panel)})):snapshot.files.map(path=>({id:path,title:path.split("/").at(-1)??path,detail:path,run:()=>actions.openFile(path)}));
  const results=entries.filter(item=>words.every(word=>(item.title+" "+item.detail).toLowerCase().includes(word))).slice(0,100);
  const active=Math.min(selected,Math.max(0,results.length-1));
  function activate(item:typeof results[number]|undefined){
    if(!item||(mode==="files"&&snapshot.busy))return;
    dialog.current?.close();setMode(null);item.run();
  }
  return <>
    {createPortal(keys.map(panel=><button key={panel} type="button" className="activity-button" aria-label={labels[panel]} title={labels[panel]} aria-pressed={panels[panel]} onClick={()=>toggle(panel)}><PanelIcon panel={panel}/></button>),host("activity-host"))}
    {createPortal(<button type="button" className="quick-open-button" aria-label="Quick open files" onClick={()=>show("files")}>Quick open <kbd>⌘/Ctrl P</kbd></button>,host("quick-open-host"))}
    {createPortal(snapshot.tabs.length?snapshot.tabs.map(path=><div className="editor-tab" key={path} data-active={snapshot.active===path}>
      <button type="button" className="editor-tab-label" title={path} aria-label={"Switch to "+path} aria-current={snapshot.active===path?"page":undefined} disabled={snapshot.busy} onClick={()=>actions.openFile(path)}>{path.split("/").at(-1)}{snapshot.dirtyPaths.includes(path)?<span className="tab-dirty" aria-label="Unsaved changes">●</span>:null}</button>
      <button type="button" className="editor-tab-close" aria-label={"Close tab "+path} title={"Close "+path} disabled={snapshot.busy||snapshot.tabs.length===1} onClick={()=>actions.closeTab(path)}>×</button>
    </div>):<span className="empty-tab">No open files</span>,host("editor-tabs"))}
    <dialog ref={dialog} className="workbench-palette" aria-label={mode==="commands"?"Command palette":"Quick open"} onClose={()=>setMode(null)}>
      <div className="palette-heading"><h2>{mode==="commands"?"Command palette":"Quick open"}</h2><button type="button" aria-label="Close palette" onClick={()=>setMode(null)}>×</button></div>
      <input ref={input} aria-label={mode==="commands"?"Search commands":"Search project files"} placeholder={mode==="commands"?"Type a command…":"Search by file name or path…"} value={query} onChange={event=>{setQuery(event.target.value);setSelected(0);}} onKeyDown={event=>{
        if(event.key==="ArrowDown"||event.key==="ArrowUp"){event.preventDefault();setSelected(i=>Math.max(0,Math.min(results.length-1,i+(event.key==="ArrowDown"?1:-1))));}
        if(event.key==="Enter"){event.preventDefault();activate(results[active]);}
      }}/>
      <div className="palette-results" aria-label="Matches">{results.map((item,i)=><button key={item.id} type="button" className="palette-result" aria-current={i===active?"true":undefined} disabled={mode==="files"&&snapshot.busy} onClick={()=>activate(item)}><strong>{item.title}</strong><span>{item.detail}</span></button>)}
        {!results.length&&<p className="empty">{!snapshot.files.length&&mode==="files"?"Open a project first.":"No matches."}</p>}
      </div><p className="palette-hint">↑ ↓ to navigate · Enter to open · Esc to close</p>
    </dialog>
  </>;
}
export function createWorkbench(actions:Actions){
  const root=createRoot(host("workbench-host"));let previous="";
  return {update(snapshot:Snapshot){const key=JSON.stringify(snapshot);if(key===previous)return;previous=key;root.render(<Workbench snapshot={snapshot} actions={actions}/>);}};
}

import test from "node:test";
import assert from "node:assert/strict";
import { chromium, webkit } from "playwright";
import { createServer } from "node:http";
import { readFile, mkdir } from "node:fs/promises";
import { fileURLToPath } from "node:url";
import { join } from "node:path";

const root=fileURLToPath(new URL("../dist/",import.meta.url));
const screenshots=fileURLToPath(new URL("../test-results/",import.meta.url));
const types={"index.html":"text/html","app.js":"text/javascript","editor.bundle.js":"text/javascript","style.css":"text/css"};
const nonce="c2lmci10ZXN0LW9ubHk=";
const server=createServer(async(req,res)=>{
  const file=req.url==="/"?"index.html":req.url?.slice(1);
  if(!Object.hasOwn(types,file)){res.writeHead(404);res.end();return;}
  try{
    let body=await readFile(join(root,file),"utf8");
    if(file==="index.html")body=body.replace('id="editor-style-nonce"','id="editor-style-nonce" nonce="'+nonce+'"');
    res.writeHead(200,{"Content-Type":types[file],"Content-Security-Policy":"default-src 'self'; script-src 'self'; style-src 'self' 'nonce-"+nonce+"'; img-src 'self' data:; object-src 'none'; frame-src 'none'; base-uri 'none'; form-action 'none'"});
    res.end(body);
  }catch(e){res.writeHead(500);res.end(String(e));}
});
await new Promise(resolve=>server.listen(0,"127.0.0.1",resolve));
const url="http://127.0.0.1:"+server.address().port;
test.after(()=>new Promise(resolve=>server.close(resolve)));
const png="iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mP8/x8AAwMCAO+ZK0sAAAAASUVORK5CYII=";

for(const [name,engine] of [["chromium",chromium],["webkit",webkit]]){
  test(name+" — real editor, mocked native IPC, strict CSP", {timeout:90000},async()=>{
    const browser=await engine.launch();
    try{
      const page=await browser.newPage({viewport:{width:1440,height:900},colorScheme:"dark"});
      const errors=[];page.on("pageerror",e=>errors.push(e.message));
      await page.addInitScript(({png})=>{
        window.violations=[];
        document.addEventListener("securitypolicyviolation",e=>window.violations.push(e.violatedDirective));
        window.calls=[];
        const disk={"main.sifr":"# Title\r\n\r\nمرحبا\r\n\r\n## Section\r\n","theme.toml":"[primitives.heading1]\ncolor=[1,2,3]\n","script.rhai":"fn render() { let score = 18; }","data.toml":"[components.badge]\n"};
        window.externalWrite=(path,text)=>{disk[path]=text;};
        window.__TAURI__={core:{invoke:async(command,args)=>{
          window.calls.push({command,args});
          switch(command){
            case "open_project":return {name:"demo",entry:"main.sifr",files:Object.keys(disk)};
            case "read_file":return {path:args.path,text:disk[args.path]};
            case "get_registry":return {primitives:[{id:"heading1",kind:"block",properties:["color","font_size"],formats:["pdf"],customization:"Heading"}],components:[{source:"data.toml",metadata:{name:"badge",title:"Badge card",description:"A reusable label",kind:"declarative",version:"1.0",api:1,fields:{label:{type:"string",required:true}}}}]};
            case "render_preview":
              if(window.holdPreview)await new Promise(resolve=>{window.releasePreview=resolve;});
              if(Object.values(args.drafts).some(text=>text.includes("INVALID")))throw new Error("Invalid source fixture");
              return {page:0,pages:1,png_base64:png,reused_blocks:0};
            case "save_file":
              if(args.expected!==disk[args.path])throw new Error("File changed on disk");
              disk[args.path]=args.text;return {path:args.path,text:args.text};
            case "patch_style":return args.source+"\nfont_size = 25\n";
            case "build_invocation":return '@component[badge]{label="hello"}';
            default:throw new Error("Unexpected command "+command);
          }
        }},event:{listen:async()=>()=>{}}};
      },{png});
      await page.goto(url);
      await page.getByRole("button",{name:"Open…",exact:true}).click();
      await page.waitForFunction(()=>document.querySelector("#preview-state").textContent==="Up to date");
      const search=page.getByRole("searchbox",{name:"Search component registry"});
      await search.fill("font_size heading");
      assert.equal(await page.locator("#registry-count").textContent(),"1 of 1 items");
      await page.locator("#registry-kind").selectOption("block");
      await search.fill("no-matching-component");
      assert.equal(await page.locator("#registry-count").textContent(),"0 of 1 items");
      await page.getByRole("button",{name:"Clear filters"}).click();
      assert.equal(await search.inputValue(),"");
      await page.getByRole("button",{name:"Components",exact:true}).click();
      await search.fill("reusable label");
      assert.equal(await page.locator("#registry-count").textContent(),"1 of 1 items");
      await page.getByRole("button",{name:"Badge card declarative · data.toml",exact:true}).click();
      assert.ok((await page.locator("#inspector-detail").textContent()).includes("API 1"));
      assert.ok((await page.locator("#inspector-detail").textContent()).includes("1 declared field"));
      await page.getByRole("button",{name:"Open declaration",exact:true}).click();
      await page.waitForFunction(()=>document.querySelector("#file-name").textContent==="data.toml"&&document.querySelector("#preview-state").textContent==="Up to date");
      await page.getByRole("button",{name:"main.sifr",exact:true}).click();
      await page.waitForFunction(()=>document.querySelector("#file-name").textContent==="main.sifr"&&document.querySelector("#preview-state").textContent==="Up to date");
      await search.fill("");
      await page.getByRole("button",{name:"Primitives",exact:true}).click();
      // File switching is independent of a deliberately slow preview.
      const before=await page.evaluate(()=>window.calls.filter(c=>c.command==="render_preview").length);
      await page.getByRole("button",{name:"Switch to data.toml",exact:true}).click();
      await page.waitForFunction(()=>document.querySelector("#file-name").textContent==="data.toml");
      await page.getByRole("button",{name:"Switch to main.sifr",exact:true}).click();
      assert.equal(await page.locator("#file-name").textContent(),"main.sifr");
      assert.equal(await page.evaluate(()=>window.calls.filter(c=>c.command==="render_preview").length),before);
      await page.evaluate(()=>{window.holdPreview=true;});
      await page.locator("#refresh").click();
      await page.waitForFunction(()=>document.querySelector("#preview-state").textContent==="Rendering…"&&typeof window.releasePreview==="function");
      await page.getByRole("button",{name:"script.rhai",exact:true}).click();
      await page.waitForFunction(()=>document.querySelector("#file-name").textContent==="script.rhai");
      assert.equal(await page.locator("#preview-state").textContent(),"Rendering…");
      await page.getByRole("button",{name:"Quick open files",exact:true}).click();
      await page.getByRole("textbox",{name:"Search project files"}).fill("main.sifr");
      await page.getByRole("textbox",{name:"Search project files"}).press("Enter");
      await page.waitForFunction(()=>document.querySelector("#file-name").textContent==="main.sifr");
      assert.equal(await page.locator("#preview-state").textContent(),"Rendering…");
      await page.evaluate(()=>{window.holdPreview=false;window.releasePreview();});
      await page.waitForFunction(()=>document.querySelector("#preview-state").textContent==="Up to date");
      await page.getByRole("button",{name:"Close tab script.rhai",exact:true}).click();
      await page.getByRole("button",{name:"Switch to script.rhai",exact:true}).waitFor({state:"detached"});
      const editor=page.locator(".cm-content");
      await editor.click();
      await page.waitForFunction(()=>document.querySelector("#line-ending").textContent==="CRLF");
      assert.equal(await page.locator("#save-state").textContent(),"Saved");
      assert.ok(await page.locator(".cm-lineNumbers .cm-gutterElement").count()>1);
      assert.ok(await page.locator(".tok-keyword").count()>0);
      await page.locator("#outline").selectOption({label:"· Section · L5"});
      await page.waitForFunction(()=>document.querySelector("#cursor-position").textContent.startsWith("Ln 5"));
      await editor.press("End");
      await page.keyboard.insertText(" edited");
      await page.waitForFunction(()=>document.querySelector("#preview-state").textContent.includes("Unsaved draft"));
      assert.ok(await page.evaluate(()=>window.calls.some(c=>c.command==="render_preview"&&c.args.drafts?.["main.sifr"]?.includes("Section edited\r\n"))));
      await page.locator("#undo").click();
      await page.waitForFunction(()=>document.querySelector("#preview-state").textContent==="Up to date");
      assert.equal(await page.locator("#save-state").textContent(),"Saved");
      await page.locator("#redo").click();
      await page.waitForFunction(()=>document.querySelector("#preview-state").textContent.includes("Unsaved draft"));
      await page.locator("#save").click();
      await page.waitForFunction(()=>document.querySelector("#preview-state").textContent==="Up to date");
      assert.ok(await page.evaluate(()=>window.calls.some(c=>c.command==="save_file"&&c.args.expected==="# Title\r\n\r\nمرحبا\r\n\r\n## Section\r\n"&&c.args.text.includes("Section edited\r\n"))));
      // The saved buffer retains independent undo history across tabs.
      await page.getByRole("button",{name:"Switch to data.toml",exact:true}).click();
      await page.getByRole("button",{name:"Switch to main.sifr",exact:true}).click();
      await page.locator("#undo").click();
      await page.waitForFunction(()=>document.querySelector("#preview-state").textContent.includes("Unsaved draft"));
      assert.ok(!(await editor.textContent()).includes("Section edited"));
      await page.locator("#redo").click();
      await page.waitForFunction(()=>document.querySelector("#preview-state").textContent==="Up to date");
      assert.equal(await page.locator("#save-state").textContent(),"Saved");
      await page.locator("#find").click();
      await page.locator(".cm-search").waitFor();
      await page.locator(".cm-search input[name=search]").fill("مرحبا");
      await page.locator(".cm-search input[name=search]").press("Enter");
      await page.keyboard.press("Escape");
      await page.locator(".cm-search").waitFor({state:"hidden"});
      await page.locator("#direction").selectOption("rtl");
      assert.equal(await editor.getAttribute("dir"),"rtl");
      await page.locator("#direction").selectOption("auto");
      assert.ok(await page.locator('.cm-line[dir="auto"]').count()>0);
      await page.locator("#outline").selectOption({label:"· Section edited · L5"});
      await editor.press("End");
      await page.keyboard.insertText("\n@pa");
      await page.waitForFunction(()=>document.querySelector("#save-state").textContent==="Unsaved changes");
      await page.waitForFunction(()=>document.querySelector("#preview-state").textContent.includes("Unsaved draft"));
      // Exercise the actual auto-open -> toolbar -> explicit-open sequence.
      // Waiting for the expected option in one predicate avoids a separate
      // visibility/read race when the menu is being recalculated.
      const suggestionVisible=()=>page.waitForFunction(()=>{
        const menu=document.querySelector(".cm-tooltip-autocomplete");
        return menu?.getClientRects().length>0&&menu.textContent.includes("@pagebreak");
      });
      await suggestionVisible();
      assert.equal(await editor.evaluate(el=>document.activeElement===el),true);
      await page.locator("#complete").click();
      await suggestionVisible();
      // CodeMirror's delayed blur handler must not close the menu after the
      // pointer activates Suggest. Also assert the editor retained focus.
      await page.evaluate(()=>new Promise(resolve=>requestAnimationFrame(()=>requestAnimationFrame(()=>setTimeout(resolve,30)))));
      assert.equal(await editor.evaluate(el=>document.activeElement===el),true);
      assert.ok((await page.locator(".cm-tooltip-autocomplete").textContent({timeout:3000})).includes("@pagebreak"));
      await editor.press("Escape");
      await page.locator(".cm-tooltip-autocomplete").waitFor({state:"hidden"});
      // Explicit completion must also work when no popup is already open,
      // including keyboard activation of the toolbar button.
      await page.locator("#complete").focus();
      await page.keyboard.press("Enter");
      await suggestionVisible();
      assert.equal(await editor.evaluate(el=>document.activeElement===el),true);
      await editor.press("Escape");
      await page.locator(".cm-tooltip-autocomplete").waitFor({state:"hidden"});
      await page.keyboard.insertText(" INVALID");
      await page.waitForFunction(()=>document.querySelector("#preview-state").textContent.includes("Layout error"));
      assert.equal(await page.locator("#page-image").isVisible(),true);
      await page.locator("#undo").click();
      // CodeMirror may group adjacent typing into one history event.
      // Recovery must be valid regardless of whether that event returns to
      // the saved document or an earlier unsaved draft.
      await page.waitForFunction(()=>{
        const status=document.querySelector("#preview-state").textContent;
        return status==="Up to date"||status.includes("Unsaved draft");
      });
      assert.ok(!(await editor.textContent()).includes("INVALID"));
      assert.equal(await page.locator("#page-image").isVisible(),true);
      // Force an unsaved edit separately so the discard test is independent
      // of the history library's natural grouping policy.
      if(await page.locator("#save-state").textContent()==="Saved"){
        await editor.press("End");
        await page.keyboard.insertText(" discard-me");
        await page.waitForFunction(()=>document.querySelector("#preview-state").textContent.includes("Unsaved draft"));
      }
      const originalDraft=await editor.textContent();
      await page.getByRole("button",{name:"theme.toml",exact:true}).click();
      await page.waitForFunction(()=>document.querySelector("#file-name").textContent==="theme.toml");
      assert.equal(await page.locator("#save-state").textContent(),"Saved");
      assert.equal(await page.locator("#confirm-dialog").isVisible(),false);
      assert.equal(await page.locator("#export").isDisabled(),true,"inactive dirty tab blocks export");
      assert.equal(await page.locator("#editor-tabs .tab-dirty").count(),1);
      await page.locator("#undo").click();
      assert.equal(await page.locator("#save-state").textContent(),"Saved","undo cannot cross file boundaries");
      await page.getByRole("button",{name:"heading1 block",exact:true}).click();
      await page.locator("#inspector-detail select").selectOption("font_size");
      await page.locator("#inspector-detail input").fill("25");
      await page.getByRole("button",{name:"Apply to editor"}).click();
      await page.waitForFunction(()=>document.querySelector("#preview-state").textContent.includes("Unsaved draft"));
      assert.ok((await editor.textContent()).includes("font_size = 25"));
      await page.waitForFunction(()=>window.calls.some(c=>c.command==="render_preview"&&c.args.drafts?.["main.sifr"]&&c.args.drafts?.["theme.toml"]?.includes("font_size = 25")));
      assert.equal(await page.locator("#editor-tabs .tab-dirty").count(),2);
      await page.getByRole("button",{name:"Switch to main.sifr",exact:true}).click();
      assert.equal(await editor.textContent(),originalDraft);
      assert.equal(await page.locator("#save-state").textContent(),"Unsaved changes");
      // Dirty inactive tab close is cancellable and does not lose either draft.
      await page.getByRole("button",{name:"Close tab theme.toml",exact:true}).click();
      await page.getByRole("button",{name:"Cancel",exact:true}).click();
      assert.equal(await page.locator("#editor-tabs .tab-dirty").count(),2);
      // Save all persists both files; previously saved bytes are compare-checked.
      await page.locator("#save-all").click();
      await page.waitForFunction(()=>document.querySelector("#preview-state").textContent==="Up to date"&&document.querySelector("#save-all").disabled);
      assert.equal(await page.locator("#editor-tabs .tab-dirty").count(),0);
      assert.equal(await page.evaluate(()=>window.calls.some(c=>c.command==="save_file"&&c.args.path==="theme.toml"&&c.args.text.includes("font_size = 25"))),true);
      // Reopen a saved inactive buffer and verify its undo history was retained.
      await page.getByRole("button",{name:"Switch to theme.toml",exact:true}).click();
      assert.equal(await page.locator("#save-state").textContent(),"Saved");
      await page.locator("#undo").click();
      await page.waitForFunction(()=>document.querySelector("#preview-state").textContent.includes("Unsaved draft"));
      assert.ok(!(await editor.textContent()).includes("font_size = 25"));
      await page.getByRole("button",{name:"Close tab theme.toml",exact:true}).click();
      await page.getByRole("button",{name:"Discard",exact:true}).click();
      await page.waitForFunction(()=>document.querySelector("#preview-state").textContent==="Up to date");
      assert.equal(await page.locator("#editor-tabs .tab-dirty").count(),0);
      assert.equal(await page.locator("#export").isDisabled(),false);
      // Save all must never silently lose a later file on a partial conflict.
      await page.waitForFunction(()=>document.querySelector("#file-name").textContent==="main.sifr");
      await editor.press("End");
      await page.keyboard.insertText(" conflict-main");
      await page.getByRole("button",{name:"Switch to data.toml",exact:true}).click();
      await editor.press("End");
      await page.keyboard.insertText(" conflict-data");
      await page.waitForFunction(()=>document.querySelector("#preview-state").textContent.includes("Unsaved drafts (2)"));
      await page.evaluate(()=>window.externalWrite("data.toml","# External edit\n"));
      await page.locator("#save-all").click();
      await page.waitForFunction(()=>document.querySelector("#status").textContent.includes("Saved 1 of 2 files. data.toml: File changed on disk"));
      await page.waitForFunction(()=>document.querySelector("#preview-state").textContent.includes("Unsaved draft")&&!document.querySelector("#reload-file").disabled);
      assert.equal(await page.locator("#editor-tabs .tab-dirty").count(),1);
      assert.ok((await editor.textContent()).includes("conflict-data"));
      assert.equal(await page.locator("#export").isDisabled(),true);
      await page.locator("#reload-file").click();
      await page.getByRole("button",{name:"Discard",exact:true}).click();
      await page.waitForFunction(()=>document.querySelector("#preview-state").textContent==="Up to date");
      assert.ok((await editor.textContent()).includes("External edit"));
      assert.equal(await page.locator("#editor-tabs .tab-dirty").count(),0);
      await page.getByRole("button",{name:"Switch to main.sifr",exact:true}).click();
      assert.ok((await editor.textContent()).includes("conflict-main"));
      // Complete the actual application checks before any screenshots.
      // Playwright's WebKit screenshotter temporarily inserts an unnonced
      // <style>body {}</style> to synchronize animations (v1.65.2).
      // That automation-only stylesheet is correctly blocked by strict CSP.
      // Do not weaken the policy or filter any application violation.
      await page.emulateMedia({colorScheme:"light"});
      await page.setViewportSize({width:1024,height:768});
      await page.waitForFunction(()=>matchMedia("(prefers-color-scheme: light)").matches&&innerWidth===1024);
      assert.equal(await editor.isVisible(),true);
      assert.equal(await page.locator("#page-image").isVisible(),true);
      await page.emulateMedia({colorScheme:"dark"});
      await page.setViewportSize({width:1440,height:900});
      await page.waitForFunction(()=>matchMedia("(prefers-color-scheme: dark)").matches&&innerWidth===1440);
      // Allow queued style/resize work and CSP events to settle.
      await page.evaluate(()=>new Promise(resolve=>requestAnimationFrame(()=>requestAnimationFrame(()=>setTimeout(resolve,0)))));
      assert.deepEqual(errors,[]);
      assert.deepEqual(await page.evaluate(()=>window.violations),[]);
      // Artifact collection is diagnostic, not part of the CSP gate.
      // The application remains under the same restrictive CSP throughout.
      await mkdir(screenshots,{recursive:true});
      await page.screenshot({path:join(screenshots,name+"-dark.png"),caret:"initial"});
      await page.emulateMedia({colorScheme:"light"});
      await page.setViewportSize({width:1024,height:768});
      await page.screenshot({path:join(screenshots,name+"-compact-light.png"),caret:"initial"});
      assert.deepEqual(errors,[]);
    }catch(error){
      await mkdir(screenshots,{recursive:true});
      for(const page of browser.contexts().flatMap(c=>c.pages())){
        // Snapshot diagnostics before screenshot automation can inject CSS
        // and generate its own CSP violation in WebKit.
        console.log("Failure UI state",await page.evaluate(()=>({
          file:document.querySelector("#file-name")?.textContent,
          saved:document.querySelector("#save-state")?.textContent,
          preview:document.querySelector("#preview-state")?.textContent,
          status:document.querySelector("#status")?.textContent,
          cursor:document.querySelector("#cursor-position")?.textContent,
          focused:document.activeElement?.className||document.activeElement?.id,
          completion:document.querySelector(".cm-tooltip-autocomplete")?.textContent,
          sourceTail:document.querySelector(".cm-content")?.innerText?.slice(-200),
          violations:window.violations
        })).catch(()=>null));
        await page.screenshot({path:join(screenshots,name+"-failure.png"),caret:"initial"}).catch(()=>{});
      }
      throw error;
    }finally{await browser.close();}
  });
}

import test from "node:test";
import assert from "node:assert/strict";
import { completionAt, outline, relativeFile, serializeSource, sourceSnapshot, utf8Bytes } from "../ui/editor/model.js";

const registry = {
  primitives: [{ id:"heading1", kind:"block", properties:["font_size","color"] },{id:"bold",kind:"inline",properties:["color"]}],
  components: [{metadata:{name:"badge",kind:"declarative",fields:{label:{type:"string",required:true},score:{type:"integer"}}}}],
};
const complete=(text,path="main.sifr",files=[],explicit=false,position=text.length)=>completionAt(text,position,path,registry,files,explicit);

test("source bytes and line endings survive untouched state and Unicode edits",()=>{
  for(const raw of ["# عنوان\r\nA\r\n","\ufeff# Title\nمرحبا\n","a\rb","a\r\nb\nc"]){
    const snap=sourceSnapshot(raw);
    assert.equal(serializeSource(snap,snap.normalized),raw);
  }
  const snap=sourceSnapshot("a\r\nb\r\n");
  assert.equal(serializeSource(snap,"a\nمرحبا\n"),"a\r\nمرحبا\r\n");
  assert.equal(serializeSource(sourceSnapshot("a\r\nb\n"),"a\nc\n"),"a\nc\n");
  assert.equal(utf8Bytes("س"),2);
  assert.equal(utf8Bytes("😀"),4);
});
test("outline tracks heading levels, include paths, UTF-16 offsets and fenced code",()=>{
  const text="# Title\nمرحبا 😀\n###### Six {#six}\n@include(chapters/a.sifr)\n\u0060\u0060\u0060rust\n# not a heading\n\u0060\u0060\u0060\n## End";
  const nodes=outline(text,"sifr");
  assert.deepEqual(nodes.map(n=>[n.line,n.level,n.label]),[[1,1,"Title"],[3,6,"Six"],[4,0,"Include: chapters/a.sifr"],[8,2,"End"]]);
  for(const n of nodes)assert.equal(text.slice(n.offset).split("\n")[0],text.split("\n")[n.line-1]);
  assert.equal(outline("[primitives.heading1]\ncolor=[1,2,3]","toml")[0].label,"primitives.heading1");
  assert.equal(outline("fn render(ctx) {","rhai")[0].label,"render()");
});
test("directive suggestions preserve exact command case and block syntax",()=>{
  const c=complete("@pa");
  assert.equal(c.from,0);
  assert.ok(c.options.some(x=>x.label==="@pagebreak"));
  assert.ok(c.options.some(x=>x.label==="@StatBlock"));
  assert.equal(complete("// @pa"),null);
  assert.equal(complete("\u0060\u0060\u0060rust\n@pa"),null);
  assert.equal(complete("ordinary prose @pa"),null);
});
test("project paths resolve relative to edited include and never suggest self",()=>{
  assert.equal(relativeFile("chapters/one.sifr","theme.toml"),"../theme.toml");
  const c=complete("@include(","chapters/one.sifr",["chapters/one.sifr","chapters/two.sifr","main.sifr","theme.toml","bad).sifr"]);
  assert.deepEqual(c.options.map(x=>x.label),["two.sifr","../main.sifr"]);
  assert.equal(c.options[0].apply,"two.sifr)");
  const p=complete("@theme(the)","main.sifr",["theme.toml"],false,10);
  assert.equal(p.options[0].apply,"theme.toml");
});
test("completion uses actual metadata and skips filled or quoted fields",()=>{
  assert.deepEqual(complete("@component[ba").options.map(x=>x.label),["badge"]);
  const c=complete('@component[badge]{label="hello", ');
  assert.deepEqual(c.options.map(x=>x.label),["score"]);
  assert.equal(complete('@component[badge]{label="abc'),null);
  assert.deepEqual(complete("[primitives.he","theme.toml").options.map(x=>x.label),["heading1","bold"]);
  assert.deepEqual(complete("[primitives.bold]\nco","theme.toml").options.map(x=>x.label),["color"]);
  assert.equal(complete("[unrelated]\nco","theme.toml"),null);
});


test("completion at the start of an empty first line",()=>{
  const c=complete("\n# Heading","main.sifr",[],true,0);
  assert.ok(c.options.some(x=>x.label==="@pagebreak"));
  assert.equal(c.from,0);
  assert.equal(c.to,0);
});

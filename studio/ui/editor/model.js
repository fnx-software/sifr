// The editor is a source assistant, not another Sifr parser.
// Native Rust remains responsible for document validity and output.
export const MAX_BYTES = 1024 * 1024;
export const utf8Bytes = text => new TextEncoder().encode(text).length;
export const normalize = text => text.replace(/\r\n|\r/g, "\n");

export function sourceSnapshot(text) {
  const kinds = new Set(text.match(/\r\n|\r|\n/g) ?? []);
  const eol = kinds.size === 1 ? [...kinds][0] : "\n";
  return { raw: text, normalized: normalize(text), eol, mixed: kinds.size > 1 };
}

export function serializeSource(snapshot, text) {
  // Preserve untouched files byte-for-byte, even when line endings are mixed.
  return text === snapshot.normalized ? snapshot.raw : text.replace(/\n/g, snapshot.eol);
}

export const languageFor = path => {
  const ext = path?.split(".").pop()?.toLowerCase();
  return ["sifr", "toml", "rhai"].includes(ext) ? ext : "text";
};

export const DIRECTIVES = [
  ["@theme", "Load theme TOML", "@theme(theme.toml)"],
  ["@data", "Load component or data declarations", "@data(data.toml)"],
  ["@include", "Include another Sifr source", "@include(chapters/01.sifr)"],
  ["@page", "Page layout settings", "@page[dir=rtl,paragraph_dir=auto]"],
  ["@pagebreak", "Start a new page", "@pagebreak"],
  ["@toc", "Table of contents", "@toc[title=Contents,depth=3]"],
  ["@callout", "Atomic styled note", "@callout[**Notice:** Text]"],
  ["@component", "Invoke a registered component", "@component["],
  ["@lorem", "Sample text", "@lorem(100, en)"],
  ["@circle", "Circle obstacle", "@circle(cx=155,cy=200,r=90,pad=14)"],
  ["@StatBlock", "Built-in creature card", '@StatBlock(id="red_dragon")'],
  ["@float", "Column-local decorative float", "@float[shape=rect,side=start,width=100,height=120,pad=12]"],
  ["@grid", "Grid with cells", "@grid[columns=2,gap=12]\n@cell First\n@cell Second\n@endgrid"],
  ["@cell", "Grid cell", "@cell Text"],
  ["@endgrid", "Close grid", "@endgrid"],
  ["@place", "Positioned text", "@place[x=160,y=280,width=280,height=140,text=Caption]"],
  ["@sidenote", "Margin note", "@sidenote[side=start,text=Note]"],
  ["@fullbleed", "Full-bleed artwork", "@fullbleed["],
  ["@accordion", "Disclosure / static fallback", "@accordion[title=Details,text=Content,open=true]"],
  ["@chart", "Bar chart", "@chart[title=Attributes,unit=points]\n@bar[label=Strength,value=18]\n@endchart"],
  ["@bar", "Chart row", "@bar[label=Strength,value=18]"],
  ["@endchart", "Close chart", "@endchart"],
  ["@tabs", "Tabbed content", "@tabs[title=Details,selected=1]\n@tab[label=First,text=Content]\n@tab[label=Second,text=Content]\n@endtabs"],
  ["@tab", "Tab panel", "@tab[label=Panel,text=Content]"],
  ["@endtabs", "Close tabs", "@endtabs"],
  ["@notes", "Endnotes section", "@notes[title=Notes]"],
  ["@index", "Subject index", "@index[title=Index]\n@index-entry[term=Topic,anchor=heading-id]\n@endindex"],
  ["@index-entry", "Index target", "@index-entry[term=Topic,anchor=heading-id]"],
  ["@endindex", "Close index", "@endindex"],
];

export function outline(text, language) {
  const result = [];
  let fenced = false, offset = 0;
  const lines = text.split("\n");
  for (let i = 0; i < lines.length && result.length < 512; i++) {
    const raw = lines[i], line = raw.trim();
    if (language === "sifr" && line.startsWith("\u0060\u0060\u0060")) {
      if (!fenced) fenced = true;
      else if (line === "\u0060\u0060\u0060") fenced = false;
    } else if (language === "sifr" && !fenced) {
      const heading = /^(#{1,6})\s+(.+)$/.exec(line);
      const include = /^@include\(([^)]+)\)$/.exec(line);
      if (heading) result.push({ line: i + 1, offset, level: heading[1].length, label: heading[2].replace(/\s+\{#[^}]+\}$/, "") });
      else if (include) result.push({ line: i + 1, offset, level: 0, label: "Include: " + include[1] });
    } else if (language === "toml") {
      const table = /^\[\[?([^\]]+)\]\]?\s*(?:#.*)?$/.exec(line);
      if (table) result.push({ line: i + 1, offset, level: 0, label: table[1] });
    } else if (language === "rhai") {
      const fn = /^(?:private\s+)?fn\s+([\p{L}_][\p{L}\p{N}_]*)\s*\(/u.exec(line);
      if (fn) result.push({ line: i + 1, offset, level: 0, label: fn[1] + "()" });
    }
    offset += raw.length + 1;
  }
  return result;
}

// Actual registry data is supplied by the scoped Rust session. No duplicated
// primitive allowlist or component schema in the frontend.
const idPattern = /^[A-Za-z0-9_-]+$/;
const safeId = id => typeof id === "string" && idPattern.test(id);
const componentMeta = registry => (registry?.components ?? []).map(c => c.metadata).filter(c => c && safeId(c.name));
const primitiveMeta = registry => (registry?.primitives ?? []).filter(p => p && safeId(p.id));
const option = (label, detail, apply = label, type = "property") => ({ label, detail, apply, type });

export function relativeFile(from, to) {
  const a = from.split("/").slice(0, -1), b = to.split("/");
  while (a.length && b.length && a[0] === b[0]) { a.shift(); b.shift(); }
  return "../".repeat(a.length) + b.join("/");
}

function insideFence(before) {
  let fenced = false;
  for (const raw of before.split("\n")) {
    const line = raw.trim();
    if (line.startsWith("\u0060\u0060\u0060")) {
      if (!fenced) fenced = true;
      else if (line === "\u0060\u0060\u0060") fenced = false;
    }
  }
  return fenced;
}

export function completionAt(text, position, path, registry, files = [], explicit = false) {
  const language = languageFor(path);
  const lineStart = position === 0 ? 0 : text.lastIndexOf("\n", position - 1) + 1;
  const lineEnd = text.indexOf("\n", position);
  const line = text.slice(lineStart, position);
  const suffix = text.slice(position, lineEnd < 0 ? text.length : lineEnd);
  let m;
  if (language === "sifr") {
    if (/^\s*\/\//.test(line) || insideFence(text.slice(0, lineStart)) || /^\s*\u0060\u0060\u0060/.test(line)) return null;
    if ((m = /^\s*@(include|theme|data)\(([^()]*)$/.exec(line))) {
      const extension = m[1] === "include" ? ".sifr" : ".toml";
      const paths = files.filter(f => typeof f === "string" && f !== path && f.endsWith(extension) && !/[()\r\n\u0000-\u001f]/.test(f));
      return { from: position - m[2].length, to: position + (suffix.match(/^[^()\r\n]*/)?.[0].length ?? 0),
        options: paths.map(f => relativeFile(path, f)).map(f => option(f, "Project file", f + (suffix.includes(")") ? "" : ")"), "file")) };
    }
    if ((m = /^\s*@component\[([A-Za-z0-9_-]*)$/.exec(line))) {
      return { from: position - m[1].length, to: position + (suffix.match(/^[A-Za-z0-9_-]*/)?.[0].length ?? 0),
        options: componentMeta(registry).map(c => option(c.name, c.kind, c.name + (suffix.includes("]") ? "" : "]{}"), "class")) };
    }
    if ((m = /^\s*@component\[([A-Za-z0-9_-]+)\]\{([^}]*)$/.exec(line))) {
      // Do not suggest inside quoted values. Existing arguments remain untouched.
      const args = m[2];
      if ((args.match(/"/g) ?? []).length % 2 !== 0) return null;
      const field = /(?:^|,)\s*([A-Za-z0-9_-]*)$/.exec(args);
      const meta = componentMeta(registry).find(c => c.name === m[1]);
      if (!field || !meta) return null;
      const used = new Set([...args.matchAll(/(?:^|,)\s*([A-Za-z0-9_-]+)\s*=/g)].map(x => x[1]));
      return { from: position - field[1].length, to: position + (suffix.match(/^[A-Za-z0-9_-]*/)?.[0].length ?? 0),
        options: Object.entries(meta.fields ?? {}).filter(([k]) => safeId(k) && !used.has(k))
          .map(([k,v]) => option(k, v.type + (v.required ? " · required" : ""), k + '=""')) };
    }
    if ((m = /^\s*(@[A-Za-z-]*)$/.exec(line)) || (explicit && /^\s*$/.test(line))) {
      const prefix = m?.[1] ?? "";
      return { from: position - prefix.length, to: position + (suffix.match(/^[A-Za-z-]*/)?.[0].length ?? 0),
        options: DIRECTIVES.map(([name, detail, snippet]) => option(name, detail, snippet, "keyword")) };
    }
  }
  if (language === "toml") {
    if (/^\s*#/.test(line)) return null;
    if ((m = /^\s*\[primitives\.([A-Za-z0-9_-]*)$/.exec(line))) {
      return { from: position - m[1].length, to: position + (suffix.match(/^[A-Za-z0-9_-]*/)?.[0].length ?? 0),
        options: primitiveMeta(registry).map(p => option(p.id, p.kind, p.id + (suffix.includes("]") ? "" : "]"), "class")) };
    }
    if ((m = /^\s*([A-Za-z_][A-Za-z0-9_]*|)$/.exec(line)) && (explicit || m[1])) {
      const headers = [...text.slice(0,lineStart).matchAll(/^\s*\[([^\]\n]+)\]\s*(?:#.*)?$/gm)];
      const id = headers.at(-1)?.[1]?.match(/^primitives\.([A-Za-z0-9_-]+)$/)?.[1];
      const primitive = primitiveMeta(registry).find(p => p.id === id);
      if (!primitive) return null;
      const options = (primitive.properties ?? []).filter(safeId).map(key => option(key, "Native override", key + " = "));
      return { from: position - m[1].length, to: position + (suffix.match(/^[A-Za-z0-9_]*/)?.[0].length ?? 0), options };
    }
  }
  return null;
}

import { EditorState, Compartment, Prec, Transaction } from "@codemirror/state";
import { EditorView, ViewPlugin, Decoration, keymap, lineNumbers, highlightActiveLine,
  highlightActiveLineGutter, highlightSpecialChars, drawSelection, placeholder } from "@codemirror/view";
import { defaultKeymap, history, historyKeymap, undo, redo } from "@codemirror/commands";
import { HighlightStyle, syntaxHighlighting, bracketMatching } from "@codemirror/language";
import { tags } from "@lezer/highlight";
import { searchKeymap, highlightSelectionMatches, openSearchPanel, gotoLine } from "@codemirror/search";
import { autocompletion, completionKeymap, startCompletion, closeCompletion, closeBrackets, closeBracketsKeymap } from "@codemirror/autocomplete";
import { completionAt, languageFor, outline, serializeSource, sourceSnapshot, utf8Bytes, MAX_BYTES } from "./model.js";
import { sourceLanguage } from "./languages.js";

const autoDirection = ViewPlugin.fromClass(class {
  constructor(view) { this.updateLines(view); }
  update(update) {
    if (update.docChanged || update.viewportChanged) this.updateLines(update.view);
  }
  updateLines(view) {
    const ranges = [];
    let last = -1;
    for (const { from, to } of view.visibleRanges) {
      let line = view.state.doc.lineAt(from);
      while (line.from <= to) {
        if (line.from !== last) {
          ranges.push(Decoration.line({ attributes: { dir: "auto" } }).range(line.from));
          last = line.from;
        }
        if (line.number === view.state.doc.lines) break;
        line = view.state.doc.line(line.number + 1);
      }
    }
    this.decorations = Decoration.set(ranges, true);
  }
}, { decorations: v => v.decorations });

const highlight = HighlightStyle.define([
  { tag: [tags.keyword, tags.heading], class: "tok-keyword" },
  { tag: [tags.string, tags.link], class: "tok-string" },
  { tag: [tags.comment], class: "tok-comment" },
  { tag: [tags.number, tags.bool], class: "tok-number" },
  { tag: [tags.propertyName, tags.labelName], class: "tok-property" },
  { tag: tags.strong, class: "tok-strong" },
  { tag: tags.emphasis, class: "tok-emphasis" },
  { tag: tags.strikethrough, class: "tok-strike" },
  { tag: [tags.punctuation, tags.operator], class: "tok-punctuation" },
]);

const theme = EditorView.theme({
  "&": { height: "100%", backgroundColor: "var(--surface)", color: "var(--ink)", fontSize: "13px" },
  "&.cm-focused": { outline: "none" },
  ".cm-scroller": { overflow: "auto", fontFamily: 'ui-monospace,SFMono-Regular,Consolas,"Noto Sans Arabic",monospace', lineHeight: "1.65" },
  ".cm-content": { padding: "12px 0", caretColor: "var(--ink)", minHeight: "100%" },
  ".cm-line": { padding: "0 10px" },
  ".cm-gutters": { backgroundColor: "var(--panel)", color: "var(--muted)", border: "none", borderInlineEnd: "1px solid var(--line)" },
  ".cm-activeLine, .cm-activeLineGutter": { backgroundColor: "var(--selected)" },
  ".cm-cursor, .cm-dropCursor": { borderLeftColor: "var(--ink)" },
  "&.cm-focused .cm-selectionBackground, .cm-selectionBackground, ::selection": { background: "var(--editor-selection)" },
  ".cm-panels, .cm-tooltip": { backgroundColor: "var(--panel)", color: "var(--ink)", borderColor: "var(--line)" },
  ".cm-tooltip-autocomplete ul li[aria-selected]": { backgroundColor: "var(--selected)", color: "var(--ink)" },
  ".cm-searchMatch": { backgroundColor: "var(--editor-match)", color: "var(--editor-match-ink)" },
  ".cm-searchMatch-selected": { outline: "2px solid var(--focus)" },
  ".cm-textfield, .cm-button": { background: "var(--surface)", color: "var(--ink)", borderColor: "var(--line)" },
});

class SourceEditor {
  constructor(parent, callbacks) {
    this.callbacks = callbacks;
    this.path = null;
    this.snapshot = sourceSnapshot("");
    this.context = { registry: null, files: [] };
    this.direction = "auto";
    this.enabled = false;
    this.blocked = false;
    this.wrap = true;
    this.access = new Compartment();
    this.dir = new Compartment();
    this.wrapping = new Compartment();
    this.nonce = document.getElementById("editor-style-nonce")?.nonce || "";
    this.view = new EditorView({ parent, state: this.makeState("") });
  }
  get value() { return serializeSource(this.snapshot, this.view.state.doc.toString()); }
  get isEditable() { return this.enabled && !this.blocked; }
  accessExtension() {
    return [EditorState.readOnly.of(!this.isEditable), EditorView.editable.of(this.enabled)];
  }
  directionExtension() {
    return [
      EditorView.contentAttributes.of({ dir: this.direction, "aria-label": "Source editor", "aria-describedby": "editor-help", spellcheck: "false", autocapitalize: "off" }),
      EditorView.perLineTextDirection.of(this.direction === "auto"),
      this.direction === "auto" ? autoDirection : [],
    ];
  }
  makeState(doc) {
    return EditorState.create({
      doc,
      extensions: [
        this.nonce ? EditorView.cspNonce.of(this.nonce) : [],
        EditorState.tabSize.of(4),
        this.access.of(this.accessExtension()),
        this.dir.of(this.directionExtension()),
        this.wrapping.of(this.wrap ? EditorView.lineWrapping : []),
        sourceLanguage(languageFor(this.path)), syntaxHighlighting(highlight),
        theme, lineNumbers(), highlightActiveLineGutter(), highlightActiveLine(),
        highlightSpecialChars(), drawSelection(), history(), bracketMatching(),
        closeBrackets(), highlightSelectionMatches(),
        placeholder("Open a project to begin editing…"),
        autocompletion({ activateOnTyping: true, override: [ctx => {
          if (!this.isEditable) return null;
          const result = completionAt(ctx.state.doc.toString(), ctx.pos, this.path, this.context.registry, this.context.files, ctx.explicit);
          return result?.options.length ? result : null;
        }] }),
        keymap.of([...closeBracketsKeymap, ...completionKeymap, ...searchKeymap, ...historyKeymap, ...defaultKeymap]),
        Prec.highest(keymap.of([{ key: "Mod-s", run: () => { this.callbacks.save(); return true; } }])),
        EditorState.transactionFilter.of(tr => {
          if (!tr.docChanged) return tr;
          if (!this.isEditable) return [];
          const text = serializeSource(this.snapshot, tr.newDoc.toString());
          if (utf8Bytes(text) <= MAX_BYTES) return tr;
          this.callbacks.error("Source exceeds the 1 MiB UTF-8 limit; edit not applied.");
          return [];
        }),
        EditorView.updateListener.of(update => {
          if (update.docChanged) this.callbacks.change();
          if (update.docChanged || update.selectionSet) this.position();
        }),
      ],
    });
  }
  reset(path, text) {
    this.path = path;
    this.snapshot = sourceSnapshot(text);
    this.enabled = !!path;
    // A fresh state prevents undo from crossing a file/project boundary.
    this.view.setState(this.makeState(this.snapshot.normalized));
    this.position();
  }
  captureSession() {
    closeCompletion(this.view);
    return {state:this.view.state,snapshot:this.snapshot,direction:this.direction,wrap:this.wrap,top:this.view.scrollDOM.scrollTop,left:this.view.scrollDOM.scrollLeft};
  }
  restoreSession(path,session) {
    this.path=path;this.snapshot=session.snapshot;this.enabled=true;
    this.direction=session.direction;this.wrap=session.wrap;
    this.view.setState(session.state);
    this.view.dispatch({effects:this.access.reconfigure(this.accessExtension())});
    const restore=this.view.state;
    this.view.scrollDOM.scrollTop=session.top;this.view.scrollDOM.scrollLeft=session.left;
    this.view.requestMeasure({read:()=>null,write:()=>{
      if(this.view.state===restore){this.view.scrollDOM.scrollTop=session.top;this.view.scrollDOM.scrollLeft=session.left;}
    }});
    this.position();
  }
  setReadOnly(blocked) {
    if (this.blocked === blocked) return;
    this.blocked = blocked;
    this.view.dispatch({ effects: this.access.reconfigure(this.accessExtension()) });
  }
  setDirection(dir) {
    if (!["auto", "ltr", "rtl"].includes(dir)) return;
    this.direction = dir;
    this.view.dispatch({ effects: this.dir.reconfigure(this.directionExtension()) });
  }
  setWrap(wrap) {
    this.wrap = wrap;
    this.view.dispatch({ effects: this.wrapping.reconfigure(wrap ? EditorView.lineWrapping : []) });
  }
  setContext(registry, files) { this.context = { registry, files }; }
  markSaved(text) { this.snapshot = sourceSnapshot(text); this.position(); }
  // The inspector runs while the app is in a serialized operation. Its
  // validated edit deliberately bypasses only the transient read-only facet.
  applyEdit(text) {
    const insert = sourceSnapshot(text).normalized;
    if (!this.enabled || utf8Bytes(serializeSource(this.snapshot, insert)) > MAX_BYTES) throw new Error("Invalid editor edit");
    if (insert === this.view.state.doc.toString()) return;
    this.view.dispatch({ changes: { from: 0, to: this.view.state.doc.length, insert }, filter: false, annotations: Transaction.userEvent.of("input") });
  }
  insert(text) {
    if (!this.enabled) return;
    const { from, to } = this.view.state.selection.main;
    const before = this.view.state.doc;
    const insert = sourceSnapshot(text).normalized;
    const next = before.sliceString(0, from) + insert + before.sliceString(to);
    if (utf8Bytes(serializeSource(this.snapshot,next)) > MAX_BYTES) throw new Error("Source exceeds 1 MiB");
    this.view.dispatch({ changes: { from, to, insert }, selection: { anchor: from + insert.length },
      scrollIntoView: true, filter: false, annotations: Transaction.userEvent.of("input") });
    this.view.focus();
  }
  position() {
    const s = this.view.state, at = s.selection.main.head;
    const line = s.doc.lineAt(at);
    this.callbacks.position({ line: line.number, column: [...s.doc.sliceString(line.from, at)].length + 1,
      lines: s.doc.lines, ending: this.snapshot.mixed ? "Mixed EOL" : this.snapshot.eol === "\r\n" ? "CRLF" : this.snapshot.eol === "\r" ? "CR" : "LF" });
  }
  outline() { return outline(this.view.state.doc.toString(), languageFor(this.path)); }
  jump(offset) {
    if (!this.enabled || offset < 0 || offset > this.view.state.doc.length) return;
    this.view.dispatch({ selection: { anchor: offset }, scrollIntoView: true });
    this.view.focus();
  }
  find() { if (this.enabled) { openSearchPanel(this.view); } }
  goToLine() { if (this.enabled) gotoLine(this.view); }
  complete() { if (this.isEditable) { this.view.focus(); startCompletion(this.view); } }
  undo() { if (this.isEditable) { undo(this.view); this.view.focus(); } }
  redo() { if (this.isEditable) { redo(this.view); this.view.focus(); } }
}
window.SifrEditor = Object.freeze({ create: (parent, callbacks) => new SourceEditor(parent, callbacks) });

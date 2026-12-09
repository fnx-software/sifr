import { StreamLanguage } from "@codemirror/language";
import { toml } from "@codemirror/legacy-modes/mode/toml";

// Sifr is NOT CommonMark: single * is legacy bold, single _ is italic.
// These incremental lexical modes color source; they never execute or validate it.
const sifr = StreamLanguage.define({
  name: "sifr",
  startState: () => ({ fenced: false }),
  token(stream, state) {
    if (stream.sol()) {
      const line = stream.string.trim();
      if (line.startsWith("\u0060\u0060\u0060")) {
        if (!state.fenced) state.fenced = true;
        else if (line === "\u0060\u0060\u0060") state.fenced = false;
        stream.skipToEnd(); return "keyword";
      }
      if (state.fenced) { stream.skipToEnd(); return "string"; }
    }
    if (stream.eatSpace()) return null;
    const leading = stream.string.slice(0, stream.pos).trim() === "";
    if (leading && stream.match(/\/\/.*/)) return "comment";
    if (leading && stream.match(/#{1,6}(?=\s)/)) return "heading";
    if (leading && stream.match(/@[A-Za-z][A-Za-z-]*/)) return "keyword";
    if (leading && stream.match(/(?:>|\d+\.|-)(?=\s)/)) return "punctuation";
    if (stream.match(/\{#[^}\n]+\}/) || stream.match(/\\ref\{[^}\n]+\}/) || stream.match(/\[\^[^\]\n]+\]/)) return "labelName";
    if (stream.match(/!?\[[^\]\n]*\]\([^)\n]*\)/)) return "link";
    if (stream.match(/\*\*\*[^*\n]+\*\*\*|___[^_\n]+___|_\*[^*\n]+\*_| \*_([^_\n]+)_\*/)) return "strong";
    if (stream.match(/\*\*[^*\n]+\*\*|__[^_\n]+__|\*[^*\s][^*\n]*\*/)) return "strong";
    if (stream.match(/_[^_\s][^_\n]*_/)) return "emphasis";
    if (stream.match(/~~[^~\n]+~~/)) return "strikethrough";
    if (stream.match(/\u0060[^\u0060\n]+\u0060/)) return "string";
    if (stream.match(/"(?:\\.|[^"\\\n])*"/)) return "string";
    if (stream.match(/[A-Za-z_][A-Za-z0-9_-]*(?=\s*=)/)) return "propertyName";
    if (stream.match(/[|{}\[\]()=,]/)) return "punctuation";
    stream.next();
    stream.eatWhile(/[^\s@#*_\u0060~!["\\|{}\]()=,]/);
    return null;
  },
  languageData: { commentTokens: { line: "//" } },
});

const rhai = StreamLanguage.define({
  name: "rhai",
  startState: () => ({ blockDepth: 0, quote: null }),
  token(stream, state) {
    if (state.blockDepth) {
      while (!stream.eol()) {
        if (stream.match("/*")) state.blockDepth++;
        else if (stream.match("*/")) { if (--state.blockDepth === 0) break; }
        else stream.next();
      }
      return "comment";
    }
    if (state.quote) {
      while (!stream.eol()) {
        const ch = stream.next();
        if (ch === "\\") stream.next();
        else if (ch === state.quote) { state.quote = null; break; }
      }
      return "string";
    }
    if (stream.eatSpace()) return null;
    if (stream.match(/\/\/.*/)) return "comment";
    if (stream.match("/*")) { state.blockDepth = 1; return "comment"; }
    const quote = stream.peek();
    if (quote === '"' || quote === "'" || quote === "\u0060") { stream.next(); state.quote = quote; return "string"; }
    if (stream.match(/\b(?:let|const|fn|private|if|else|switch|for|in|while|loop|break|continue|return|throw|try|catch|import|export|as|do|until)\b/)) return "keyword";
    if (stream.match(/\b(?:true|false)\b/)) return "bool";
    if (stream.match(/(?:0[xob][0-9a-fA-F_]+|\d[\d_]*(?:\.\d[\d_]*)?(?:[eE][+-]?\d+)?)/)) return "number";
    if (stream.match(/[\p{L}_][\p{L}\p{N}_]*/u)) return "variableName";
    if (stream.match(/[+\-*\/%=!<>|&^?:]+/)) return "operator";
    stream.next(); return "punctuation";
  },
  languageData: { commentTokens: { line: "//", block: { open: "/*", close: "*/" } } },
});

export function sourceLanguage(kind) {
  if (kind === "sifr") return sifr;
  if (kind === "toml") return StreamLanguage.define(toml);
  if (kind === "rhai") return rhai;
  return [];
}

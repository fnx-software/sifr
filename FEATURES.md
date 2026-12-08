# Sifr — Feature Tracking

> Candidate: 1.0.0-rc.1 | 2026-12-08. The historical checklists below record implementation milestones and may contain superseded pending statuses. The current candidate matrix and release gates take precedence.

## Current candidate feature matrix

| Area | Status |
|---|---|
| PDF / PNG / HTML / EPUB | Implemented; representative CI passed before RC |
| Editable DOCX | 87 Rust tests and independent LibreOffice smoke passed at 049fa21 |
| Components, columns, grids, floats, marginalia | Bounded supported subset; advanced layouts remain |
| Page numbers, TOC, references, outlines, linked endnotes, subject index | Implemented; page-bottom footnotes absent |
| Print geometry, trim/bleed, crop marks, raster artwork | Implemented; ordinary RGB PDF only |
| HTML/PDF local preview | Both integration tests passed at ef302b6 |
| Native disclosure, bar charts, tab groups | Implemented; latest tab CI pending |
| Exclusive staged output, source protection | Verified at 970c6ac |
| RC check command and cross-platform packaging | Added; latest CI pending |
| PDF/X, CMYK, ICC, advanced typography, full grid and column balancing | Not implemented / incomplete |
| LaTeX, slides, Tauri Studio, arbitrary runtime | Deferred |

See docs/release.md for explicit stable release gates. No stable version/tag has been published.

## P0 stabilization (regression CI passes)

- CLI delegates to the shared library parser, layout and renderers.
- Unicode first-strong direction replaces script-range heuristics.
- Regression tests cover mixed direction, includes, data, legacy formatting and four exports.
- Unsupported paged blocks fail explicitly rather than being silently omitted. Local PNG/JPEG images are now packaged in EPUB.
- Build and visual verification are required before marking this phase complete.

## 🟢 تم إنجازه (v0.3)

### البنية الأساسية
- [x] CLI: `compile` و `watch`
- [x] دعم 4 صيغ إخراج: PDF / HTML / EPUB / PNG
- [x] فصل البيانات (TOML) عن الشكل (Theme) عن المحتوى (Sifr)
- [x] نظام `@include` مع كشف التضمين الدائري
- [x] نظام `@theme` و `@data` و `@page`
- [x] Watch mode مع dependency tracking

### Markdown (أساسي)
- [x] Headings (H1–H5)
- [x] Paragraphs
- [x] Ordered & Unordered lists
- [x] Bold (`*text*`)
- [x] Italic (`_text_`)
- [x] Bold+Italic (`_*text*_`)
- [x] Page breaks (`@pagebreak`)
- [x] Comments (`//`)

### التصميم
- [x] RTL auto-detection (عربي/لاتيني)
- [x] Theme system (TOML)
- [x] Page sizes: A4, A5, B5, Letter
- [x] Custom fonts
- [x] Stat Blocks (D&D monsters)
- [x] Circle Obstacles مع التفاف النص
- [x] Lorem generator (عربي/لاتيني)

---

## 🟡 قيد التنفيذ (v0.4)

### Markdown (توسعة)
- [x] Local PNG/JPEG, width, caption, all four formats (Linux regression CI passes for v0.4)
- [x] External HTTP/HTTPS/mailto PDF annotations and HTML/EPUB links (Linux regression CI passes for v0.4)
- [x] Inline code (monospace paged and semantic; CI pending): `` `code` ``
- [x] Code blocks: basic lexical highlighting for common languages, preserved indentation (basic highlighting tested in Linux CI; full grammar deferred)
- [x] Tables: equal-width paged columns, wrapped cells, atomic rows, repeated headers, RTL order (Linux regression CI passes for v0.4)
- [x] Blockquotes: `> quote` (paged and semantic; CI pending)
- [x] Horizontal rules: `---` (paged and semantic; CI pending)
- [x] Strikethrough: semantic/paged glyph-range decoration (Linux regression CI passes for v0.4)

### التوثيق
- [x] `FEATURES.md` — هذا الملف
- [x] `README.md`
- [x] `docs/syntax.md` — مرجع صيغة Sifr
- [x] `docs/theme.md` — مرجع الثيم
- [x] `docs/components.md` — دليل المكونات (قريباً)

---

## 🔵 مخطط له (v0.5)

### Components System
- [x] TOML declarative grid components (CI pending)
- [x] `@component[name]{...}` syntax (CI pending)
- [x] Validated component parameters + defaults (CI pending)
- [~] Bounded `{{parameter}}` interpolation into inline Markdown; full Handlebars/file templates pending

### Layout Engine
- [~] Grid: bounded equal-width rich-text card grids with wrapped cells and atomic rows; spans/nested blocks pending
- [x] Multi-column text: 1–4 equal-width columns, reading order, repeated table headers and checkpoints (57 Rust tests pass on macOS/Linux)
- [~] General floats: column-local start/end rectangle, circle and local raster image floats; arbitrary contours pending
- [~] Side notes / marginalia: logical side, stacking, bounded text (CI pending)
- [~] Absolute positioning: rich-text page overlay with strict bounds (CI pending)

### Typography
- [ ] OpenType features (liga, kern, calt)
- [ ] Arabic hyphenation
- [ ] Kerning tables
- [ ] Font fallback chains

### References
- [x] Table of Contents: actual paged references, semantic heading links (Linux regression CI passes for v0.4)
- [x] Basic automatic PDF/PNG page numbering (34 Rust tests pass on macOS and Linux)
- [x] Basic named heading anchors and numeric page references (PDF/PNG; verification pending)
- [ ] Footnotes
- [ ] Index

---

## 🟣 مخطط بعيد (v0.6+)

### Interactive (HTML فقط)
- [ ] Custom elements (`<sifr-chart>`)
- [ ] Runtime JS (`sifr-runtime.js`)
- [ ] Animations
- [ ] Accordions / Tabs

### تصدير إضافي
- [ ] DOCX (عبر `docx` crate)
- [ ] LaTeX (عكسي)
- [ ] Reveal.js slides

### واجهة رسومية
- [ ] Tauri Studio (theme editor بالماوس)
- [ ] Live preview
- [ ] Drag & drop images

---

## 🔴 مؤجل / مرفوض

- [~] نظام scripting كامل (مثل Typst) — **مرفوض فلسفياً**
- [~] Math/LaTeX equations — **مؤجل** (يمكن عبر component خارجي)
- [~] Forms في PDF — **مرفوض** (قيود الـ format)

## Stabilization follow-ups

- [x] Add MIT license file as declared in README.
- [x] Align documented release status with Cargo 0.3.0; 0.4.0 remains in development.
- [x] Replace fixed EPUB identifier and modification date with generated metadata and `SOURCE_DATE_EPOCH` support (pending CI).
- [ ] Explicit publisher identifier, language metadata, and EPUBCheck conformance.
- [ ] General declarative components and full advanced paged layout (unchanged roadmap).


## P0 performance / code health

- [x] Separate page flow, text shaping and float geometry modules.
- [x] Reuse shaping buffers, bounded exact width cache, no duplicate renderer measurement.
- [x] Lazy font setup for HTML/EPUB and opt-in fast Cargo profile.
- [x] Guard source overwrite; reject unbreakable line overflow; wrap StatBlock rows.
- [x] Regression tests and baseline/candidate benchmark workflow.
- [x] Commit e430bd0: 17 Rust tests pass on macOS and Linux CI; release builds pass.
- [x] Benchmark harness now rejects identical binaries and isolates baseline and candidate target directories.
- [x] Add opt-in startup, parse, layout and render timing diagnostics.
- [x] Corrected benchmark: distinct binaries, 18 Rust tests and 2 harness tests pass (bb6a46a).
- [x] On macOS, measured 2.63x repeated PDF, 1.43x varied PDF, 3.62–4.04x HTML and 3.50–3.70x EPUB; Linux CI independently confirms speedups.
- [x] Adaptive prefix fitting with exact candidate measurements and differential regression tests.
- [x] Adaptive fitting (621fd0c): 22 Rust tests pass, varied PDF 1.72x faster on macOS and 1.75x faster on Linux versus bb6a46a.
- [x] Conservative PDF glyph batching and automated Poppler parity gate.
- [x] Glyph batching (3394627): 25 Rust tests pass, representative PDF parity passes; no material speedup (1.00x).
- [ ] Full visual RTL and print conformance validation.
- [ ] Compare cold and warm Cargo build profiles under equivalent conditions.

## Incremental layout (live preview foundation)

- [x] Add exact structural prefix comparison and safe block checkpoints.
- [x] Reuse PDF/PNG watch layout; invalidate on theme and data changes.
- [x] Preserve last valid layout on errors; allow `watch --full-layout`.
- [x] Add differential full-vs-incremental layout tests and warm benchmark.
- [x] Incremental layout (1d37e02): 30 Rust tests pass on macOS and Linux; warm tail-edit benchmark 73.42x and 253.04x respectively; 239/240 blocks and 43 pages reused. PDF parity passed in CI.
- [ ] Incremental parsing, suffix convergence, and incremental rendering.
- [ ] Live preview interface and full visual/print conformance.
- [x] Correct quickstart/example to avoid unimplemented cross-reference syntax, include sample data, and add all-format example regression test (Linux regression CI passes for v0.4).

## Page numbering

- [x] Opt-in numbered footers, configurable start and physical alignment.
- [x] Theme and @page overrides; minimum margin validation.
- [x] Full/incremental layout parity tests and multi-page geometry tests.
- [x] Verify CI and macOS tests (34 passed); real numbered PDF generation succeeded.
- [x] External PDF link annotations, TOC and custom running decorations.
- [~] Clickable internal PDF references, TOC links and heading outlines implemented; CI pending. Additional numbering styles pending.

## Named anchors and page references

- [x] Heading IDs, duplicate/missing reference validation, and cross-include resolution.
- [x] Bounded multi-pass pagination and actual heading first-line page numbers.
- [x] Preserve semantic heading IDs in HTML/EPUB; reject fixed page references there.
- [x] Conservative full-layout fallback for references in watch mode.
- [x] 41 Rust tests passed on macOS and Linux at 2cd88f9; actual PDF reference export succeeded.

## v0.4 document blocks

- [x] Paged table, quote, rule and code rendering; strict table/fence validation; cross-format example tests.
- [x] Paged Markdown and local raster assets, links, decorations and code highlighting pass Linux Rust CI at ed3e55f.
- [ ] Visual QA, JPEG-specific cross-format test and final release gates.
- [x] Local raster assets, external PDF links, strike decorations and lexical highlighting implemented; Linux regression CI passes, visual QA pending.
- [x] Automatic TOC, generated IDs, actual page convergence and semantic links; Linux regression CI passes.
- [x] Running header/footer templates with title/page placeholders and alignment, tested for cache invalidation (Linux regression CI passes for v0.4).

## v0.5 layout development

- [x] Column-aware paged flow, explicit page breaks, page-wide decorations, RTL/LTR order and safe incremental checkpoints (CI pending).
- [ ] Column balancing, spanning blocks, column-aware floats, grid, marginalia, absolute positioning, declarative components, typography controls, footnotes and index.
- [ ] Cross-format visual regression and final release gate.

- [x] v0.5 columns: 57 Rust tests passed on macOS and Linux CI, benchmark and representative PDF parity passed at ecdb67e.
- [~] New column-local floats, rich-text card grids and mixed-language TOC alignment; 62 tests pass on macOS/Linux; benchmark passed.
- [~] Independent paragraph direction and opt-in widow control; page-coordinate text overlays and stacked marginal notes. CI and visual verification pending.
- [x] a4dc99c: 66 Rust tests pass in Linux CI, including independent paragraph direction, widow control, positioned boxes and marginal notes; new visual QA pending.
- [~] Reusable TOML grid components with checked parameters/defaults and literal interpolation; CI pending.

## v0.6 publishing foundations

- [~] Custom trim geometry and symmetric bleed, PDF TrimBox/BleedBox, background extension and shifted PDF annotations (CI pending).
- [~] Publication metadata for PDF/HTML/EPUB with explicit language and identifier (CI pending).
- [~] Independent Poppler geometry/font preflight and EPUBCheck workflow (verification pending).
- [ ] PDF/X, ICC output intent, CMYK conversion, printer marks and full-bleed artwork.
- [ ] Full visual regression and release conformance gates.
- [x] e85cf37: 72 Rust tests passed on macOS/Linux, representative PDF parity and physical PDF preflight passed; EPUBCheck rejected three CSS direction declarations.
- [~] Correct EPUB CSS direction and add actual PDF outlines/internal destinations; CI pending.
- [~] Crop marks, distinct media/bleed/trim boxes and external geometry verification for proof PDFs; CI pending.
- [~] Full-bleed local raster artwork, cover-fit crop, clipping and trim PNG parity; four-format regression added, CI pending.

## v0.7 interactive documents

- [~] Native HTML accordion/disclosure with expanded PDF/PNG/EPUB fallback; test added, CI pending.
- [~] Bounded declarative bar charts, visual PDF/PNG/HTML output and EPUB data tables; CI pending.
- [ ] Tabs, richer charts, animations, runtime, additional exporters and GUI.
- [~] Local-only live HTML preview with dependency refresh, last-good document retention, fixed routes and host validation; CLI integration test added, CI pending.

## v0.8 stabilization

- [x] v0.7 at 962d930: 79 Rust tests on macOS/Linux, actual loopback preview integration, representative PDF parity and five EPUBCheck samples passed. User PDF confirms crop marks, actual internal destination, and readable chart/accordion.
- [~] Exclusive staged output, dependency and symlink checks at renderer boundary, all-page PNG staging and failure regressions (CI pending).
- [~] Numbered linked endnotes with strict definitions and first-use order; subject index with actual heading page targets and EPUB chapter links (CI pending). True page-bottom footnotes and locale-aware collation remain pending.
- [x] 970c6ac: 83 Rust tests and HTML live-preview integration pass on Linux.
- [~] Actual paginated PDF preview with warm layout state and in-memory PDF bytes; HTML/PDF HTTP integration test (CI pending).

## v0.9 editable exports

- [~] Native editable DOCX subset: bilingual text, headings, tables, local raster images, internal/external links, notes and subject index, metadata and reflow fallbacks. Rust/package/LibreOffice verification pending. Word visual QA required.
- [x] ef302b6: 85 Rust tests, HTML/PDF preview integration and six EPUBCheck fixtures passed on Linux.
- [x] 049fa21: 87 Rust tests pass, including DOCX editable content, embedded images and failure preservation. Independent Word rendering pending.
- [~] Native CSS/radio tab groups with complete static fallbacks, no author runtime; CI pending.

- [~] RC RTL correction: neutral paragraphs inherit document direction; chart bars follow label direction; regression across paged/HTML/EPUB/DOCX (CI pending).

- [~] Reproducible release archives for identical inputs, excluding generated example artifacts; stdlib ZIP/tar regression pending.

- [~] PDF mixed-direction text extraction: conservative restoration of embedded simple LTR word order, independent Poppler raw-text smoke (CI pending). General cluster mapping remains a separate gate.

- [~] DOCX logical alignment and independent table direction; reproduced left-aligned Arabic in supplied DOCX, locally confirmed `start` correction, independent LibreOffice geometry regression added (CI pending).


## Next document-design increment

- [~] Theme-driven soft text and box shadows, shared paged mask renderer and native HTML CSS. EPUB/DOCX intentionally omit decorative shadows. CI pending.
- [ ] Reusable paragraph/character/object styles and frame geometry improvements before new effects.
- [ ] Rust + Tauri Studio: open/save, editor, inspector, exact paged preview, export. Separate app, no new engine.
- [ ] Inner shadows, glows, gradients and additional effects only after real publication validation.

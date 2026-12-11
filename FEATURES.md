# Sifr — Current feature and release status

Version: **1.0.0-rc.1** (candidate, not stable). The accepted base at `74b5143` has 92 Rust regression tests passing on the user's macOS machine; Linux Rust CI, publishing checks and LibreOffice checks passed. Cross-platform release candidate jobs must be checked on the exact release commit. Document effects at `2b67bed` passed 96 Rust tests, independent shadow verification, publishing/benchmark/Word CI, and the user's macOS visual and text checks. The eleven template starters at 5b653d4 passed Rust, publishing, Word and benchmark CI. The initial programmable-component commit a4d01e0 passed the user's macOS tests and Rust, publishing, editable and benchmark CI. Component SDK P0 at 979a598 passed 110 Rust tests, the macOS release build, four live-preview/watch checks and all ordinary PR workflows. This P1 branch adds bounded API v2 advanced component design; verify the exact new commit before acceptance. Historical implementation details and benchmark results remain in [CHANGELOG](CHANGELOG.md), commit history and Actions. This matrix replaces the superseded historical checklists.

## Engine capability matrix

| Area | Supported subset | Limits |
|---|---|---|
| Source | .sifr, TOML theme/data, includes, @page, validated declarative components | No arbitrary host code, full Handlebars or general CSS cascade |
| Text | H1–H5, paragraphs, lists, emphasis, links, code, strikethrough, RTL/LTR and auto direction, custom fonts | Arabic cluster extraction, advanced line breaking, OpenType controls and font fallback chains need work |
| Paged layout | PDF/PNG, 1–4 columns, basic widow/orphan control, tables with repeated headers, circles and local floats, grids, positioned text and marginalia | No balancing, arbitrary contours, nested/spanning grid or master pages yet |
| Book apparatus | Page numbers, running headers/footers, heading anchors, page references, automatic TOC, clickable PDF outline/links, linked endnotes and curated subject index | Endnotes are not foot-of-page footnotes; no locale-specific collation or automatic indexing |
| Images | Local PNG/JPEG, caption/width, image floats and full-bleed cover-fit artwork | No arbitrary SVG file import, general image editing, effective DPI checks or advanced clipping |
| Print | Custom trim dimensions, bleed, crop marks, embedded fonts, independent geometry checks | Ordinary RGB proof PDF only; no PDF/X, CMYK or ICC output intent |
| Metadata | Title, language, authors, publisher/identifier where supported, description | Format-specific limitations documented |
| HTML | Semantic content, CSS, native disclosures, bar charts and keyboard-selectable tabs | No general JS runtime, nested interactive widgets or animations |
| EPUB | Reflowable chapter package, embedded images, metadata, navigation and static interactive fallbacks | Numeric page references rejected; decorative shadows omitted; independent EPUBCheck fixtures |
| DOCX | Editable bilingual text, styles, tables, images, bookmarks and links, basic columns; static fallbacks | Not fixed-layout parity; literal list markers, no native endnote fields or print effects |
| Preview | Local HTML/PDF preview, dependency refresh, last-good state, incremental layout where safe | Trusted local source only; not a public server or privileged document editor |
| Safety and performance | Exclusive staged outputs, dependency collision checks, bounded measurement cache, adaptive line fitting, glyph batching, warm layout checkpoints, timing and benchmarks | Multi-file PNG publication is not a transaction; incremental parsing/rendering and broad visual/performance QA remain |
| Release tooling | Real-export check, deterministic packaging for identical inputs, checksums, independent validators | Stable version/tag and full cross-platform gate not approved |
| Effects | Optional soft text/card shadows in PDF/PNG/HTML, shared paint mask, no new Cargo dependencies | Verified at 2b67bed; one global shadow of each kind, no spread, inner shadow or per-object style |
| Starter templates | Eleven embedded project starters and local manifest packs; no new runtime | Real advertised export checks passed; limited to existing engine capabilities |
| Programmable components (development) | Opt-in local Rhai programs, shared typed input schemas and metadata, typed heading/paragraph/grid/table output, same component syntax | API v1 remains supported; no native ABI, sandbox guarantee or marketplace |
| Advanced component design (P1 development) | API v2 named object styles with independent paragraph direction, bounded nested components, atomic multi-column frames, native path geometry, restricted inline SVG XML and generated SVG | Exact-head verification pending; no arbitrary SVG file import, arbitrary layout, splitting frames, or DOCX fixed-layout parity |
| Studio (decision only) | Rust + Tauri desktop, same Rust engine | Not built; no Flutter, second rendering engine or cloud platform |

## Priorities

| Priority | Work |
|---|---|
| P0 | Complete exact-commit release CI, Arabic Unicode/diacritic extraction, and visual acceptance on real Arabic/English publications |
| P1 | Reusable paragraph, character and object styles; frame padding/borders/fill, opacity, text alignment and spacing, image fit/crop |
| P1 | Facing pages, master pages, columns and balancing, foot-of-page footnotes |
| P1 | ICC color management, CMYK, effective resolution and independently validated PDF/X |
| P2 | Tauri Studio: open/save, edit source/theme, inspector, exact paged preview, export |
| P2 | Additional effects only when publication fixtures require them |
| Deferred | LaTeX and slides exports, math, IDML import, extensive animation, arbitrary scripting and full SVG import |

See [architecture and simplicity rules](docs/architecture.md), [effects](docs/effects.md), [Studio](docs/studio.md) and [release gates](docs/release.md). A feature is not complete until its bounds, fallback, regression tests and representative visual output are verified.

| Native primitive architecture (pre-Studio) | Independent native definitions, separated paged block implementations, typed theme/template/native-host plugin overrides, H1–H6, callouts, catalog CLI | Development branch; exact-head verification required. No arbitrary behavioral replacement or full style/CSS parity. |

| Studio / Component Registry P2 initial slice | Scoped local session, passive registry, typed source/style editing, paged PNG draft preview, new project from embedded templates, PDF/PNG export, Tauri desktop source | Development: exact-head core CI and native desktop build/visual verification required; no script execution, full theme UI or bundled release yet. |

| Studio P2.1 | CodeMirror source editor, Sifr/TOML/Rhai lexical highlighting, metadata completion, outline, undo/redo, search/replace, line navigation, EOL-preserving source | Development; browser and native desktop checks required. No language server or script execution. |

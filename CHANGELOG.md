# Changelog

## 1.0.0-rc.1 — candidate, not stable release

- P0: unified engine, Unicode first-strong direction, bounded shaping/width cache, adaptive line fitting, representative PDF parity and incremental layout.
- v0.4: Markdown extensions, local raster assets, tables, quotes, lexical code highlighting, links, page numbering, TOC and page references.
- v0.5: columns, bounded local floats, rich-text grid, marginalia, positioned text, paragraph direction, basic widow control, declarative TOML components.
- v0.6: publication metadata, custom trim/bleed, crop marks, full-bleed artwork, PDF outlines/internal links, independent PDF/EPUB checks.
- v0.7: disclosures, bar charts, local live HTML preview.
- v0.8: exclusive staged outputs and dependency protection, linked endnotes, manually curated subject index, live PDF preview.
- v0.9: editable native OOXML DOCX and keyboard-operable CSS/radio tab groups.
- RC: format-specific real-export check, consistent package version, cross-platform release-candidate build and checksum workflow.

This candidate retains the existing declarative syntax. It is not a promise of complete Markdown, CSS, typography, PDF/X or desktop-publishing parity. See docs/release.md for remaining gates and explicit format limitations.

- RC follow-up: direction inheritance for neutral text and consistent chart bar/label direction across paged and semantic exports.

- Normalize release archive metadata and use an explicit distributable source manifest; add deterministic ZIP/tar regression tests.

- Preserve logical order of simple ASCII words embedded in RTL PDF text while retaining shaped positions; add independent raw-text regression.

- Correct Word-compatible logical paragraph alignment and table direction; independently verify rendered Arabic/English alignment.

- Development follow-up: optional shared soft text/card shadows; adopt Rust + Tauri for Studio, retain one Rust document engine.

- Consolidate the feature status matrix; retain historical milestones in Git/Actions instead of conflicting checklists. Reuse shaped PNG text for both shadow and foreground, and independently test each shadow type.

- Add eleven embedded starter templates, a bounded local pack format, `templates` and `new` commands, and advertised-format regression checks. No new rendering dependencies or domain-specific engines.

- Add versioned local programmable component expansion with opt-in bounded Rhai execution and typed paragraph/heading/grid/table outputs; example character-stat pack and five-format regression tests. No native dynamic loader or renderer-specific extensions.

- Component P0 follow-up: shared typed input schemas with defaults/range validation, additive metadata and script-free inspection, ordered deterministic binding and expansion regression checks, content-sensitive Rhai reload and watch error recovery. Existing string parameters and declarative defaults remain supported. No added dependencies or Studio UI.

- Component SDK P1 development: API v2 named object styles, bounded host-side component composition and cycles/budgets, atomic nested multi-column frames, shared vector paths with safe SVG generation and native PDF/PNG painting, editable DOCX table/image fallback. Bilingual advanced template, five-format regression and independent publishing/Word checks. No new Cargo dependencies.

- API v2 follows aggregate Rhai map/array budgets with API v1 bounds unchanged; add strict inline SVG XML ingestion via the already locked roxmltree crate (no new package versions), with unsafe markup rejection and actual shared path lowering.

- P1 visual QA: independent object-style paragraph direction prevents neutral numeric expressions from reversing in RTL frames without changing grid order; regressions check shared layout and actual Poppler word coordinates, EPUB paragraph direction and Word bidi properties.

- Pre-Studio primitive architecture: 39 independent native definitions, extracted paged layout implementations, typed property-level data/template/native-host plugin/user-theme override cascade, script-free primitive catalog, Heading 6 and native callouts. Apply supported style overrides to the native paged and semantic output paths, preserve authored inline semantics, and invalidate cached layout after style changes. Add a bilingual file-per-style template and validation/export regressions. No new dependencies or dynamic plugin loading.

- Pre-Studio visual QA: draw each horizontal table seam once in paged exports; preserve the requested border width across row, column and page transitions, including repeated headers and zero-width borders.

- Start P2: GUI-independent project session, bounded scoped parser reads, metadata-only component discovery, literal invocation generation, typed primitive style editing, atomic conflict-aware source save, one-buffer draft preview through native PNG rendering, bounded incremental layout and exclusive new PDF/PNG export. Separate initial Tauri 2 desktop workspace and CI; no change to standalone core dependency graph. Script trust and full Studio acceptance remain open.

- P2.1: replace the Studio textarea with a locally bundled CodeMirror 6 source editor, Sifr/TOML/Rhai lexical highlighting, native-registry and file-path completions, undo/redo, search/replace, current-file outline, line navigation, cursor/EOL status, wrapping and per-line bidi direction. Preserve existing Rust preview/save/IPC boundaries. Add pure-model and strict-CSP Chromium/WebKit integration tests; no core dependency changes.

- P2.1 follow-up: commit the CI-resolved npm lockfile, use npm ci, validate serialized UTF-8 limits for inspector edits, fix position-zero completion and combined-emphasis highlighting, and verify preview recovery independently of natural Undo grouping in both browser engines.

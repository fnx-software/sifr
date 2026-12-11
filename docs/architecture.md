# Sifr engine architecture and simplicity rules

Decision: keep a single Rust library and thin CLI; Studio will be a separate Rust + Tauri application using that library. Do not add Tauri, npm packages or a second layout engine to the CLI crate. Do not split the library into many crates until a real build or dependency boundary requires it.

## Existing boundaries

| Module | Responsibility |
|---|---|
| parser | Read source/data/includes, validate and lower declarative blocks |
| theme | Typed visual configuration and bounded validation |
| layout | Shaping, flow, pagination, geometry and incremental checkpoints |
| renderer | Translate existing drawing commands or semantic blocks to output formats |
| cli | Compile, check, watch and local preview orchestration |
| future Studio | Edit project source and theme, call Rust engine, present outputs |

Keep one authoritative layout and one source model. Paged PDF/PNG share geometry; semantic exporters preserve content with documented fallbacks. Effects are paint-only and must not change pagination. Reuse current dependencies before adding a new one. Keep the zero-effect path unchanged. Never interpret author values as arbitrary code.

## Avoid complexity creep

Do not attempt full Adobe InDesign parity as the first stable release. Prioritize a real Arabic/English book, magazine, and RPG page as acceptance fixtures. Next style increment: paragraph, character and object style definitions; inheritance must be bounded and acyclic if introduced. Do not add a full CSS cascade, a new scripting language, separate AST per exporter, microservices, a database for local files, a plugin marketplace, or a second GUI toolkit. Extract shared functions when actual duplication emerges rather than adding hypothetical interfaces. Freeze a narrow stable syntax, keep optional features opt-in, and maintain the capability matrix and regression tests. A new feature must specify validation, fallback, visual fixture, resource bounds and unchanged baseline performance. Retain Cargo dependencies and release-candidate checks.

## Publication priority

1. Robust Arabic/Unicode search/copy, font fallback and predictable pagination.
2. Named paragraph/character/object styles, text-frame padding, border/fill, opacity, alignment and spacing; then images with reusable cropping/fitting.
3. Facing pages, inner/outer margins, master pages, running elements, column balancing and page-bottom footnotes.
4. Printer-specific ICC, CMYK, effective image DPI and independent PDF/X validation.
5. Additional drop/inner shadows, glows, gradients and decorative effects only with actual demand.

These are priorities, not implemented claims. Do not build IDML import, complete desktop-publishing parity, or arbitrary effects until core use cases prove the need.


## Templates

Templates are data packs, not engine plugins. The Rust `templates` module only lists, validates and copies explicit source files. Compilation is unchanged. Studio must reuse the public list/create functions. One schema, no per-domain parser or renderer, no remote execution or automatic dependency installation. Domain-specific calculation, assessment and game runtime remain outside this copy layer. See [templates](templates.md).


## Programmable components

A local component program is a narrow pre-layout expansion step, not a new renderer. Use the bounded Rhai interpreter with an explicitly enabled, versioned block contract. No renderer callbacks, raw markup, external modules or native dynamic libraries. Only a few existing blocks are returned. Keep declarative components as the default. The core library and future Studio share the same expansion and validation rules; native extension ABI, marketplace and arbitrary graphics remain out of scope.

API v2 adds bounded host-side composition, resolved object styles, atomic frames measured with the same text shaper, and typed vector paths consumed by native PDF/PNG painting and generated SVG. Word uses an editable table plus a bounded image fallback. Restricted inline SVG XML is parsed into typed paths with the already locked roxmltree crate; raw XML is never exported. No arbitrary resource loading. See [advanced-components](advanced-components.md). The broader publication-style, image-fit, master-page and print-production priorities remain separate.

## Native primitive architecture (pre-Studio)

`src/primitives` provides independent native definitions and a typed, script-free catalog. `src/layout/primitives` contains specialized paged implementations. The shared flow, text shaper and output adapters remain authoritative. Style layers resolve by property: native/global defaults, template @data patches, explicit trusted native-host plugin registration, then user @theme overrides. The resolved style is part of Theme equality and cache invalidation. No arbitrary renderer override, second layout engine, dynamic plugin loader or CSS injection. See [primitives](primitives.md).

## P2 Studio boundary

The GUI-independent `studio` module shares the parser, primitive schema, template catalog, incremental layout and PNG/PDF rendering. Its scoped input policy is opt-in; trusted CLI behavior stays separate. The Tauri desktop crate is outside the CLI dependency graph. Its worker serializes native engine sessions and uses a bounded queue; the UI uses typed IPC, no raw author HTML and no generic filesystem access. See [Studio](studio.md) and the [desktop README](../studio/README.md).

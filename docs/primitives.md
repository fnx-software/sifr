# Native primitive components (pre-Studio foundation)

The native primitive catalog is independent of the user-defined component SDK. Every known primitive ID has its own Rust definition file in src/primitives; Heading 1 through Heading 6 are independent definitions. Specialized paged implementations live in src/layout/primitives. Heading layout, line breaking, shaping, bidi, painting and pagination are shared infrastructure rather than copied six times. The HTML and DOCX adapters still share semantic traversal and common formatting helpers.

## Inspect the catalog

    sifr primitives

The public Rust API is sifr::primitives::CATALOG and definition(id). The CLI prints a deterministic, script-free TOML catalog of primitive IDs, kinds, supported properties and output formats. It does not need a document, fonts, a plugin process, or a graphical editor. This can drive the future Studio inspector without duplicating the list of editable properties.

## Style resolution

A named primitive override is a typed property patch, not replacement executable code. Precedence, from lowest to highest:

1. Native defaults and the existing global theme tokens.
2. Template and local data-pack files referenced by @data, in source/include order.
3. Explicitly registered trusted native-host plugin style patches, in registration order.
4. The user's @theme file (primitives table).

Later layers replace only properties they explicitly declare. Invalid individual or merged layers are rejected; there is no arbitrary CSS cascade, inheritance cycle, or "last invalid value wins". Existing source parameters (for example an explicit image width) still take precedence over primitive defaults. Named ObjectStyles continue to define explicit component frames. The @theme file retains its existing global page/font tokens and @page overrides.

## File-per-primitive template

A template author can put each override in a different local TOML file; use ordinary @data declarations, and include those files in template.toml. No new package loader is required.

    project/
      main.sifr
      theme.toml
      template.toml
      primitives/
        heading1.toml
        heading2.toml
        paragraph.toml
        bold.toml
        table.toml
        callout.toml

In main.sifr:

    @theme(theme.toml)
    @data(primitives/heading1.toml)
    @data(primitives/table.toml)
    @data(primitives/callout.toml)

In primitives/heading1.toml:

    [primitives.heading1]
    font_size = 22
    line_height = 33
    color = [21, 70, 110]
    space_after = 8

In theme.toml, change only the final heading size:

    [primitives.heading1]
    font_size = 26
    line_height = 35

The resolved heading keeps the data-pack ink and spacing. All included data and theme files are normal document dependencies, so ordinary file edits cause live reload. The resolved theme participates in incremental layout equality; a style change conservatively invalidates layout checkpoints. As with other TOML data, the current watcher uses filesystem metadata for non-script files.

## Public override contract

Use sifr primitives to inspect the exact property allowlist. All numeric lengths are in points and must be finite. Colors are RGB byte triples.

| Primitive | Properties |
|---|---|
| heading1–heading6, paragraph | font_size, line_height, color, space_after |
| bold, italic, strikethrough, inline_code, link | color |
| quotation | text properties, space_after, padding, border_color, border_width |
| table | text properties, header background, border_color, border_width, padding |
| callout | color, background, border_color, border_width, padding, space_after |
| list | text properties, space_after, padding (indent) |
| horizontal_rule | border_color, border_width |
| code_block | text properties, background, padding |
| grid | color, background, border_color, border_width, padding |
| image | width (default only; explicit source width wins) |
| caption | color |
| circle, float | background for decorative geometry (PDF/PNG/HTML/EPUB; DOCX retains its existing explicit rejection of decorative floats) |
| stat_block, positioned, side_note | color |

Text properties mean font_size, line_height, color. Table background applies to header cells, grid background to cards. Stroke widths and padding are bounded; the paged engine keeps text clear of borders and rejects geometry with insufficient room. Text sizes are 3–144pt, line heights 3–216pt, borders 0–12pt, padding 0–72pt, trailing spacing 0–144pt, image widths 1–1440pt. List indent must fit the marker. Explicit line heights must not be smaller than resolved font sizes. A font-size-only override grows the line height if necessary in the paged engine.

Inline primitives retain semantic emphasis/code/link flags. The existing Sifr syntax is **bold** (or legacy *bold*) and _italic_; this release does not reinterpret legacy single-asterisk bold as italic. Override ink changes their appearance, not their meaning. Explicit span paint and resolved named frame text ink win over inline defaults; when multiple inline marks supply ink, link > inline_code > strikethrough > bold > italic. Automatically generated heading/table/list emphasis does not become an authored bold override. Inline weight, font families and arbitrary CSS are not exposed by this initial contract.

Frames and vectors already support custom geometry via P1 ObjectStyle and VectorSpec. Accordion, tabs, chart, index, TOC, notes and user-defined components are compositions; their child text primitives and their existing typed parameters are the customization mechanism. Page breaks, source notes and legacy plugin blocks are structural controls, not replaceable visual components. Unknown primitive IDs or unsupported properties fail explicitly; they are not ignored. The catalog distinguishes these cases.

## Callouts and heading levels

    # Heading one
    ## Heading two
    ### Heading three
    #### Heading four
    ##### Heading five
    ###### Heading six

    @callout[**Notice:** Keep this card with its content.]

Callout accepts bounded, nonempty, single-line rich text and lowers to a validated P1 frame after style resolution. It supports the same atomic frame behavior, named primitive paint and editable Word representation. Notes/page references inside it retain the restrictions of component frames. Heading 6 participates in anchors and TOC depth 6. API v2 programmable headings accept level 6; API v1 keeps its original 1–5 contract.

## Native plugins

A trusted Rust host can explicitly register a style patch before loading a document:

    use sifr::{PluginRegistry, primitives::PrimitiveStyles};

    let styles: PrimitiveStyles = toml::from_str(
        "[heading1]\ncolor=[35,70,120]\n"
    )?;
    let mut registry = PluginRegistry::new();
    registry.register_primitive_styles(&styles)?;

    // parser::load_document(path, &registry) resolves the plugin and user layers.

Registration is transactional, and no script trust flag is necessary for passive TOML styles. This does not automatically load dynamic libraries, discover arbitrary scripts, or replace the legacy Plugin trait's block behavior. CLI template/plugin data packs use the @data mechanism above. Do not allow a plugin to inject HTML/CSS, skip schema validation, replace pagination, or execute code without trust. Full behavioral replacement is a separate SDK design decision, not part of this style layer.

## Export and compatibility

PDF and PNG consume the same measured native drawing commands. HTML and EPUB generate known CSS rules and preserve semantic HTML; DOCX maps the style layer to native paragraph styles, editable tables, runs and borders. Reflowable formats use their own layout engine; sizes/spacing and borders are not a promise of pixel-identical page layout. The P1 frame/vector fallbacks still apply. Legacy documents without overrides keep their existing default styles; adding Heading 6 is additive.

## Run the example

    sifr new primitive-demo --template-dir example/primitive-pack
    sifr primitives
    sifr compile primitive-demo/main.sifr -f pdf
    sifr preview primitive-demo/main.sifr -f pdf

The example runs without --allow-scripts, has six heading levels, English and Arabic paragraphs, bold/italic, quotation, callout, list and table. The local template manifest includes each individual style file. Regression tests exercise the cascade, geometry, all five outputs, validation and incremental invalidation. Independent publishing and editable-document checks additionally inspect emitted PDF paint, EPUBCheck and Word output.

Paged table border widths apply to a single shared horizontal edge, including repeated-header segments at page/column transitions; zero-width borders do not emit strokes.

# Advanced component design (API v2, P1 development)

This is an additive component contract on top of API v1. The writer still invokes the same directive; developers opt in to api = 2 for new output kinds. The existing locked XML-parser crate is now a direct dependency for strict SVG ingestion. No new package versions, native ABI, browser runtime, CSS cascade or second layout engine. All script execution is still explicitly enabled for trusted projects.

## Run the bilingual sample

    sifr new advanced-cards --template-dir example/advanced-component-pack
    sifr components advanced-cards/components.toml
    sifr compile advanced-cards/main.sifr -f pdf --allow-scripts
    sifr preview advanced-cards/main.sifr -f pdf --allow-scripts

The fixture contains original seal artwork, six nested ability components, a declarative badge, and two bilingual character cards. The Arabic-first document uses RTL column order; each text block uses the existing independent paragraph direction rules.

## Object styles

Declare a reusable named object style in any loaded @data TOML file. All style names share a document namespace. Duplicate names and unknown style references fail; definitions are resolved before layout. No style inheritance or cascading in this contract.

    [object_styles.card]
    fill = [248, 239, 218]
    border_color = [125, 41, 27]
    border_width = 1.5
    padding = 14
    gap = 8
    margin_before = 0
    margin_after = 8
    opacity = 0.95
    align = "start"
    text_color = [68, 38, 30]
    paragraph_dir = "auto"

- RGB colors use three integers 0–255. Fill and border are optional. Border width 0–12pt must be positive exactly when border_color is specified.
- Padding, gap and margins are finite 0–72pt. Opacity is 0–1 and affects box fill/stroke, not the legibility of text.
- align is start, center or end; start/end are logical relative to text direction, not hard-coded left/right.
- text_color supplies the default for direct text children; explicit span colors and links take precedence. A nested frame has its own style.
- `paragraph_dir` optionally sets `ltr`, `rtl`, or `auto` for direct paragraph/heading children. Omission retains document paragraph direction; auto neutral text retains document reading order. The frame's column order and the direction of independently styled nested frames are unchanged. Set `paragraph_dir = "ltr"` on numeric ability cards to preserve `18 (+4)` and `9 (-1)` in an RTL handbook. PDF/PNG use the same shaping direction; HTML/EPUB emit per-paragraph `dir`; DOCX emits per-paragraph `w:bidi`.
- Declarative components can add object_style = "card" to style each existing grid cell. Without this property they keep the API v1 grid behavior.

## Nested components and containers

A script component with api = 2 may return:

    [
      #{kind:"container",style:"card",columns:1,children:[
        #{kind:"heading",level:3,spans:[args.name]},
        #{kind:"component",name:"ability",args:#{label:"STR",score:args.str}}
      ]}
    ]

A nested invocation uses the same field validation/default rules as a top-level invocation. Strings, integers, finite numbers and booleans are supported as arguments; no source text interpolation, callbacks or dynamic imports. A nested invocation can target declarative or programmable definitions. A v1 component may be called by a v2 parent, but cannot itself emit v2 output.

A container (also spelled frame) has optional named style, optional columns (1–4; default 1) and 1–32 returned child blocks before expansion. Expanded containers accept paragraph, unanchored heading, grid, vector, or another container. Heading children are local headings, not entries in the document TOC. Tables, page breaks, positioned elements, references and notes inside a container fail explicitly. Top-level API v1 table blocks are unchanged. Each child occupies one equal-width cell; rows use the tallest child; sibling frames have equal row height. A container is atomic in PDF/PNG and moves to the next column/page if needed. An oversized or unbreakable container fails rather than clipping content. There is no arbitrary coordinate text layout, row/column spanning, or splitting a container over pages.

## Vector drawing and custom SVG geometry

The vector and svg output kinds accept width, height (points; 1–1024), required literal alt text, and paths (1–32). A path accepts optional fill and stroke RGB colors, stroke_width (0–24pt; default 1 with stroke), and opacity (0–1); at least one paint is required. Stroke uses round caps and joins. Shape kinds:

| kind | Geometry fields |
|---|---|
| rect | x, y, width, height |
| circle | cx, cy, r |
| ellipse | cx, cy, rx, ry |
| line | x1, y1, x2, y2 (stroke only) |
| polygon | points (3–64 arrays of x,y) |
| path | d (SVG path data) |

    #{kind:"svg",width:120,height:64,alt:"Original seal",paths:[
        #{kind:"rect",x:2,y:2,width:116,height:60,fill:[125,41,27]},
        #{kind:"path",d:"M60 14 L78 32 L60 50 L42 32 Z",
          fill:[252,244,218],stroke:[68,38,30],stroke_width:1}
    ]}

The bounded SVG path-data parser accepts absolute M L H V Q C Z, repeated numeric groups, compact numbers, exponents and commas. Relative commands, arcs, shorthand curves, arbitrary SVG file import, external resources, links, text, filters, gradients, scripts, transforms and CSS are deliberately not supported. A bounded inline SVG XML alternative is also available through `source` instead of `paths`:

    #{kind:"svg",width:48,height:48,alt:"Seal",source:"<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 48 48'><circle cx='24' cy='24' r='20' fill='#7D291B'/></svg>"}

The parser accepts only a namespaced svg root with viewBox, bounded groups, rect/circle/ellipse/line/polygon/polyline/path, literal RGB hex (plus black/white/none), numeric geometry, inherited fill/stroke and per-shape opacity. DTDs, processing instructions, arbitrary attributes, transforms, CSS, URLs, external entities, event handlers, foreign namespaces and active elements are rejected. Explicit block dimensions override root dimensions; the viewBox is uniformly scaled and centered. No source XML is embedded in any export. The engine rebuilds SVG from validated paths. All points/control points and the stroke must fit the viewport. Use the shared geometry rather than separate assets per exporter. Vectors shrink proportionally to the available column/cell width.

## Export behavior

| Format | Container | Vector |
|---|---|---|
| PDF | measured atomic frame, native searchable text | native filled/stroked Bézier paths |
| PNG | same paginated frame geometry | same path geometry rasterized by tiny-skia |
| HTML | responsive semantic grid, styled text | generated inline SVG with title/alt |
| EPUB | reflowable styled grid, semantic text | generated SVG, declared in chapter manifest |
| DOCX | editable native nested tables/paragraphs; approximate spacing/opacity | embedded 2x PNG with alt text |

DOCX is not fixed layout; Word controls reflow, table heights and font metrics. Opacity is approximated against the page background. EPUB reading systems may vary in CSS grid support. Unsupported constructs are rejected rather than silently dropping text. This is not full SVG import, InDesign parity, PDF/X, or a visual GUI.

## Bounds and verification

The existing 256 script-call limit and interpreter/text budgets remain. API v1 retains 64 map entries and 128 array entries. API v2 allows 2048 aggregate map/array entries per value (Rhai counts nested values); the host independently validates nodes, geometry and document-wide output. The same script bytes are cached per path and ASTs per (path, API version). The host also limits component invocations to 1024, expanded component nodes to 4096, composition/container depth to 8, named object styles to 256, expanded children per container to 64, paths per graphic to 32 and segments per path to 128. The document is limited to 256 graphics, 32768 vector segments and 32 million fallback raster pixels. Cycles fail with the component chain. Nested script dependencies use the P0 actual-source fingerprints; changing a style changes the expanded semantic block and invalidates the corresponding incremental layout.

Run:
    cargo test --locked --all-targets
    cargo build --locked --release
    python3 scripts/verify_preview.py target/release/sifr
    python3 scripts/verify_advanced_components.py target/release/sifr publishing
    python3 scripts/verify_advanced_components.py target/release/sifr docx

The last two independent checks require Poppler/EPUBCheck and LibreOffice respectively. Visual human acceptance of the sample remains a separate gate.

## Native primitive overrides

API v2 accepts Heading 6; user-defined components share the primitive style layer. Named ObjectStyles remain explicit frame styles. See [primitive components](primitives.md) for the independent native catalog, typed overrides and precedence.

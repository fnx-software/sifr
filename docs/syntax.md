# Sifr syntax reference — development v0.4

## Documents and dependencies

A `.sifr` file is UTF-8. Blank lines separate paragraphs. `@include(path.sifr)` expands another source; `@theme(theme.toml)` loads a template; `@data(monsters.toml)` loads records. Paths are relative to the file containing the directive. `//` starts a comment on a separate line. `@page[...]` overrides supported theme settings for the document.

## Markdown

- `#` through `#####`: headings, optional `{#stable-id}` suffix.
- `*bold*`, `**bold**`, `_italic_`, `_*both*_`, `~~strike~~`, inline backtick code.
- `[label](https://example.com)`: external PDF links and semantic links; only HTTP/HTTPS/mailto activate in PDF.
- `- item` and `1. item`: lists.
- `> quote`: quoted paragraphs.
- `---`: horizontal rule.
- Pipe tables: equal-width columns, consistent number of cells, repeated headers in paged output.
- Fenced code: basic lexical highlighting for Rust, PHP, JS/TS, Python, JSON, TOML and SQL; unknown languages remain monospace.

## Paged directives

- `@pagebreak`: explicit page boundary (chapter boundary in EPUB).
- `@circle(cx=155,cy=200,r=90,pad=14)`: circle obstacle in paged output.
- `@lorem(100, ar)` or `@lorem(100, en)`: sample paragraphs.
- `@StatBlock(id="red_dragon")`: built-in data-driven card.
- `@toc[title = Contents, depth = 3]`: automatic contents; generated heading IDs; PDF/PNG page numbers and HTML/EPUB links.
- `\ref{stable-id}`: page number of a named heading, in paragraph/list text. Requires fixed-page output (PDF/PNG).

## Images

`![Alt text](picture.png "160") {caption="Illustration"}`. PNG/JPEG only; width in points; optional caption. Assets are embedded in all exports. Maximum 32 MiB and 16 million pixels per asset. Remote images, SVG and image floats are not implemented.

## Limitations

The supported language is a Markdown subset, not a CommonMark implementation. Invalid or unsupported features should fail rather than lose content. Cross-references and TOC use bounded multi-pass layout. Page-number references are not supported in reflowable formats. Layout of images, TOC and page references uses full reflow in watch mode.

## Column-local layout (v0.5 development)

- `@float[shape=rect,side=start,width=100,height=120,pad=12]` creates a rectangular float relative to the current column. `side=end` places it at the opposite edge, `shape=circle` uses width as diameter (omit height).
- `@float[image=picture.png,alt=Illustration,width=100,side=start]` creates an image float, preserving aspect ratio. Omit height. Local paths are tracked as watch dependencies.
- `@grid[columns=2,gap=12]` begins a row-major grid. Each following `@cell TEXT` contains inline Markdown. Close with `@endgrid`. Rows stay atomic; partial rows are supported. Nested blocks, spans and arbitrary placement are not supported. Settings for these directives are single-line, comma-separated `key=value` pairs. Values must not contain commas.


## Positioned text and side notes

`@place[x=160,y=280,width=280,height=140,text=Caption]`: absolute text box, top-left origin in points; does not reserve flow space. `@sidenote[side=start,text=Note]`: margin note with automatic stacking and bounded geometry. Both accept inline Markdown; page references inside them are rejected. Semantic outputs render in-flow asides. Use single-line key/value settings without embedded commas.


## Interactive blocks (v0.7 development)

- `@accordion[title=Details,text=**Content**,open=true]`: native disclosure in HTML; expanded in all other formats. `open` defaults to false.
- `@chart[title=Attributes,unit=points]`: start a chart; append 1–64 `@bar[label=Strength,value=27]` lines and `@endchart`. Values are integers 0–1,000,000,000. Bars scale relative to the largest value and start at zero; EPUB receives the table of values. Settings are single-line comma-separated pairs. Title and bar labels are literal text, accordion content accepts inline Markdown. No arbitrary scripts, nesting, negative values or other chart types yet.


## Endnotes and subject index

References `[^id]` are supported in ordinary paragraph and list text; code is literal. Define each note exactly once with `[^id]: text` on a single line. Unused definitions, missing/duplicate IDs, nested references, and repeated `@notes` are errors. Note sections lower to a chapter heading, numbered headings, and paragraphs. `@notes[title=Notes]` optionally sets its location/title. `@index[title=Index]` starts a manually curated heading-target index, `@index-entry[term=...,anchor=...]` adds a target, and `@endindex` closes it. Index links target explicit heading IDs. Page numbers are available in fixed layout only. These are bounded book features, not automatic term discovery or per-page footnotes.


`@tabs[title=...,selected=1]` / `@tab[label=...,text=...]` / `@endtabs`: 2–8 rich-text panels, one selected in HTML; all panels expanded in PDF, PNG, EPUB and DOCX.

### Native callouts and Heading 6

Use `###### Heading six` for a level-six heading; TOC accepts `depth=6`. `@callout[**Notice:** Text]` creates an atomic native callout frame, styled by `[primitives.callout]`. See [primitive components](primitives.md).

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

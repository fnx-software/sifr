# Starter templates

Templates are ordinary .sifr sources, theme/data TOML, optional assets and one manifest. They are not a new scripting language, renderer, CSS cascade or template runtime. A template creates an independent project that can be edited with any text editor or future Tauri Studio.

```bash
sifr templates
sifr new my-novel --template novel
sifr compile my-novel/main.sifr -f pdf
sifr preview my-novel/main.sifr -f pdf
sifr new second-book --template-dir my-novel
```

`sifr new` defaults to novel; destination must be new and its parent must exist. Source packs are embedded in the binary, so listing and scaffolding require no network, fonts or installed template registry. A custom pack is an explicitly chosen local directory. Edit the generated project, update its manifest file list, and use that directory as your own template. There is no download or installation mechanism.

## Built-in starter catalog

| ID | Purpose | Advertised exports |
|---|---|---|
| novel | Chapter-based Arabic/English print and ebook manuscript | pdf, epub, docx |
| rpg | Original two-column adventure and reusable creature cards | pdf, html, epub |
| report | Executive summary, metric chart, table and recommendations | pdf, html, docx |
| invoice | Editable invoice document, not accounting or tax calculation software | pdf, html, docx |
| interactive-book | HTML-first learning book with tabs, disclosures and static fallbacks | html, pdf, epub |
| ebook | Reflowable EPUB chapters, metadata and navigation | epub, pdf |
| static-site | Single-page responsive HTML content; no routing or multi-page site builder | html |
| documentation | Technical guide with sections, code blocks and contents | html, pdf, epub |
| exam | Printable question sheet, manually reviewed and graded | pdf, docx |
| math | Plain Unicode mathematics and tables; no formula layout or symbolic solver | pdf, docx, html |
| gamebook | Read-and-choose narrative with numbered scenes; not a game runtime | html, pdf, epub |

These are functional starter documents, not polished premium design packs. Advertised outputs refer to each supplied sample; later edits may use features unsupported by a given format. Invoice amounts are literal examples, not computed taxes or accounting records. Math uses plain text/Unicode, not equation typesetting. Gamebooks are numbered scenes, not a game runtime. Static page is one HTML file, not routing or site generation. Exams require manual grading. RPG content is original sample material, not a reproduction of a proprietary rulebook. The engine's existing format limitations still apply.

## Create your own template

```toml
schema = 1
id = "my-template"
title = "My template"
description = "A reusable publication"
entry = "main.sifr"
formats = ["pdf", "epub"]
files = ["main.sifr", "theme.toml", "chapters/01.sifr"]
```

Place this in template.toml. List every required source/dependency explicitly, including assets. The manifest itself is copied automatically. It does not influence compilation. No file substitutions, automatic script execution or commands, automatic dependency discovery, remote packages, or filesystem overwrite. Source names are portable relative paths; paths, duplicate case-insensitive file names, reserved Windows names, missing files, and symlink entries are rejected. Maximum 128 files, 16 MiB per file and 32 MiB total; manifest max 64 KiB. Allowed extensions: sifr, toml, png, jpg, jpeg, md, txt, rhai. No executable or font files bundled. The local CLI still assumes trusted project sources and a destination parent not being modified by an adversary. Copying a template never executes or compiles it. Studio must enforce its own project scope when compiling.

## Design workflow

One content format, one renderer pipeline. Improve reusable paragraph/character/object styles and page masters before adding elaborate template syntax. Each starter must pass real export checks for every advertised format. Next, validate polished novel, RPG and report layouts with actual publications. A Tauri template gallery can read this same Rust catalog and call the same creation functions. Do not duplicate the catalog or engine in Studio.

Local template packs may carry .rhai component scripts explicitly listed in the manifest. Creating a project only copies them. Compiling an invoked program requires a separate `--allow-scripts` decision. See [programmable components](programmed-components.md).

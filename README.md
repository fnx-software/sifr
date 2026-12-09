# Sifr — Markdown Plus مع فصل البيانات والأشكال

> محرك تنضيد كتب مبني على Rust — يصدر PDF / HTML / EPUB / PNG / DOCX من مصدر واحد.

![Status](https://img.shields.io/badge/status-1.0.0--rc.1-orange)

**Release candidate, not a stable release.** See [release gates and known limits](docs/release.md).
![Rust](https://img.shields.io/badge/rust-2021-ed1e56)
![License](https://img.shields.io/badge/license-MIT-blue)

---

## 🎯 الفلسفة

**Typst** يحوّل كل وثيقة إلى برنامج. **Sifr** يختار مساراً مختلفاً:

```
┌─────────────────┐   ┌─────────────────┐   ┌─────────────────┐
│   Data (TOML)   │   │  Theme (TOML)   │   │ Content (.sifr) │
│   monsters.toml │ + │   theme.toml    │ + │   book.sifr     │
└────────┬────────┘   └────────┬────────┘   └────────┬────────┘
         │                     │                     │
         └─────────────────────┴─────────────────────┘
                               │
                               ▼
                    ┌─────────────────────┐
                    │   Sifr Engine       │
                    │   (Rust + cosmic-   │
                    │    text + krilla)   │
                    └──────────┬──────────┘
                               │
            ┌──────────────────┼──────────────────┐
            ▼                  ▼                  ▼
         📄 PDF            🌐 HTML            📚 EPUB
```

### لماذا Sifr؟

| الميزة | Typst | Sifr |
|--------|-------|------|
| فصل Data/Style | ⚠️ جزئي | ✅ كامل |
| RTL-first | ⚠️ محدود | ✅ ممتاز |
| EPUB | ❌ | ✅ |
| D&D Stat Blocks | ❌ | ✅ مدمج |
| Interactive HTML | varies | ✅ native disclosures, tabs, charts |
| Academic math | ✅ | 🔵 مخطط |

---

## 🚀 التثبيت

### من المصدر
```bash
git clone https://github.com/fnx-software/sifr.git
cd sifr
cargo build --release
# executable في target/release/sifr
```

### المتطلبات
- Rust stable (minimum supported Rust version not yet verified)
- (اختياري) مجلد `fonts/` للخطوط المخصصة

---

## 📝 الاستخدام السريع

### 1. أنشئ ملف `book.sifr`:
```markdown
# رحلتي في المكتبة القديمة

@theme(theme.toml)
@data(monsters.toml)

في أعماق المكتبة القديمة، حيث تتراكم المخطوطات...

## التنين الأحمر

@StatBlock(id="red_dragon")

_بطاقة وصف التنين الأحمر._
```

### 2. ملف `theme.toml`:
```toml
font_family = "Amiri"
page_bg      = [250, 243, 224]
text_color   = [35, 28, 24]
accent_color = [146, 38, 16]
margin       = 42.0
font_size    = 15.0
line_height  = 24.0
page_numbers = true
page_number_start = 1
page_number_align = "center"
```

### 3. ملف `monsters.toml`:
```toml
[monsters.red_dragon]
name = "التنين الأحمر البالغ"
kind = "تنين ضخم — فوضوي شرير"
ac = 19
hp = 256
stats = "STR 27 | DEX 10 | CON 25"
action = "أنفاس النار: مخروط 60 قدماً..."
```

### 4. البناء:
```bash
# PDF
sifr compile book.sifr -f pdf

# HTML
sifr compile book.sifr -f html

# EPUB
sifr compile book.sifr -f epub

# PNG (للمعاينة)
sifr compile book.sifr -f png

# Watch mode
sifr watch book.sifr -f pdf
```

---

**ملاحظة:** ترقيم الصفحات والإحالات إلى صفحات العناوين متاحة في PDF وPNG. العناوين ذات المعرّفات مدعومة في HTML وEPUB، أما الإحالات إلى أرقام الصفحات فتتطلب صيغة ذات صفحات ثابتة. المثال أعلاه وملفات `example/` يستخدمان الميزات المنفذة فقط.

## 📚 صيغة Sifr

### Markdown المدعوم

```markdown
# عنوان رئيسي
## عنوان فرعي

نص عادي مع *emphasis* و _italic_ و **bold**.

- قائمة غير مرقمة
- عنصر آخر

1. قائمة مرقمة
2. عنصر آخر

// هذا تعليق لا يظهر

@pagebreak
```

### أوامر Sifr

```markdown
@theme(path/to/theme.toml)
@data(path/to/data.toml)
@include(path/to/chapter.sifr)

@page[
  size = a5
  margin = 50
  font_size = 14
]

@circle(cx=155, cy=200, r=90, pad=14)

@StatBlock(id="red_dragon")

@lorem(100, ar)
```

### (قريباً في v0.4)
```markdown
![وصف الصورة](images/dragon.png)

[رابط خارجي](https://example.com)

`inline code`

```rust
fn main() {
    println!("Hello Sifr!");
}
```

| Header 1 | Header 2 |
|----------|----------|
| Cell 1   | Cell 2   |

> اقتباس جميل

---
```

---

## 🏗️ البنية المعمارية

```
sifr/
├── main.rs              # المحرك الرئيسي
├── Cargo.toml
├── theme.toml           # ثيم افتراضي
├── monsters.toml        # بيانات D&D
├── book.sifr            # مثال كتاب
├── fonts/               # خطوط مخصصة (اختياري)
├── docs/
│   ├── syntax.md        # مرجع الصيغة
│   ├── theme.md         # مرجع الثيم
│   └── components.md    # دليل المكونات
└── FEATURES.md          # تتبع الميزات
```

---

## 🎨 الثيم

كل متغيرات `theme.toml`:

| المفتاح | النوع | الوصف |
|---------|-------|-------|
| `font_family` | string | اسم الخط |
| `page_size` | string | `a4`, `a5`, `b5`, `letter` |
| `dir` | string? | `rtl`, `ltr`, أو `null` للتلقائي |
| `page_bg` | `[u8;3]` | لون خلفية الصفحة |
| `text_color` | `[u8;3]` | لون النص |
| `accent_color` | `[u8;3]` | اللون المميز (العناوين) |
| `card_bg` | `[u8;3]` | خلفية البطاقات (Stat Blocks) |
| `shape_color` | `[u8;3]` | لون الأشكال الهندسية |
| `margin` | f32 | الهوامش (نقاط) |
| `font_size` | f32 | حجم الخط الأساسي |
| `line_height` | f32 | ارتفاع السطر |

---

## 🛠️ التطوير

```bash
cargo build           # بناء
cargo run -- compile book.sifr -f pdf
cargo test            # اختبارات
cargo clippy          # lint
```

---

## 🗺️ خارطة الطريق

انظر [`FEATURES.md`](./FEATURES.md) للتفاصيل الكاملة.

**v0.4 (قيد التطوير)**: Markdown كامل + توثيق
**v0.5**: Components system + Layout engine
**Studio direction**: Rust + Tauri desktop editor, reusing the existing engine

---

## 📄 الترخيص

MIT License — انظر `LICENSE`.

---

## 🙏 شكر

- [cosmic-text](https://github.com/pop-os/cosmic-text) — تنضيد النصوص
- [krilla](https://github.com/Lauriatus/krilla) — توليد PDF
- [tiny-skia](https://github.com/linebender/tiny-skia) — rasterization
- [Typst](https://typst.app) — الإلهام (ولكن بمسار مختلف)

### Current export limitations

PDF/PNG currently support the v0.3 paged block set. Advanced Markdown blocks (images, tables, code blocks, blockquotes and horizontal rules) require further paged-layout work; the CLI now fails explicitly instead of dropping those blocks. EPUB image packaging and custom plugin rendering are not implemented. Legacy Sifr `*bold*` and `_italic_` remain supported. Unicode first-strong direction is used for automatic paragraph direction; visual bidi validation is still required.

EPUB uses a deterministic, non-cryptographic content fingerprint as a fallback identifier. The modification time is generated in UTC; set `SOURCE_DATE_EPOCH` to reproduce timestamps. Publisher-supplied publication identifiers and explicit language metadata remain future work.


## Performance and development builds

```bash
cargo check --locked --all-targets   # quick feedback without linking
cargo build --locked                 # normal incremental development
cargo build --locked --release       # production, unchanged optimization
python3 scripts/benchmark.py --candidate target/release/sifr --profile-candidate
```

For a valid before/after comparison, build the baseline commit `8152923`
and the current revision in separate target directories:

```bash
BENCH=$(mktemp -d)
git worktree add --detach "$BENCH/baseline" 815292307ae3b21cc10f6616e0f2aafb9eebe071
cargo build --locked --release --manifest-path "$BENCH/baseline/Cargo.toml" --target-dir "$BENCH/target-baseline"
cargo build --locked --release
python3 scripts/benchmark.py --baseline "$BENCH/target-baseline/release/sifr" --candidate target/release/sifr --runs 5 --profile-candidate
git worktree remove "$BENCH/baseline"
```

The harness prints SHA-256 fingerprints and rejects byte-identical executables.
The benchmark reports median whole-process PDF, HTML and EPUB export time;
candidate stage profiling is a separate untimed diagnostic run.
Run `sifr compile example/book.sifr -f pdf --timings` to inspect startup, parsing,
layout and rendering. Startup includes argument parsing and font/cache initialization;
render includes serialization and output writing. The compile timer excludes startup.

The optional `fast` Cargo profile remains available for repeated builds but uses
its own target directory and compiles all dependencies on first use. It is not a
proven cold-build acceleration. Do not compare a cold custom-profile build with a
cached release build; measure the same revisions under comparable cache conditions.

CI benchmark timing is informational, not a flaky pass/fail threshold.

The paged flow uses adaptive prefix search with exact contextual line measurements,
a bounded per-document width cache and reusable shaping buffer. Each selected line
is measured to fit and its adjacent longer prefix is checked when one exists.
For unusual non-monotonic font shaping, line breaks may differ from exhaustive
greedy scanning; multilingual regression tests compare representative cases. PDF and PNG shape each
rendered line once, and semantic exports no longer initialize system fonts.
Unbreakable words wider than a clear line now fail explicitly instead of
overflowing; automatic grapheme splitting is not implemented.

For isolating the adaptive line-breaking change, compare against commit `bb6a46a`
instead of `8152923`. The CI benchmark now uses that verified intermediate revision.

### PDF glyph batching

The PDF renderer batches adjacent single-byte printable ASCII glyphs only when
font, font size, baseline, logical cluster adjacency and forward position agree.
Advances come from the shaper's positioned glyphs. Complex clusters, ligatures
and reordered Arabic glyphs retain the single-glyph path. No new dependency.

CI compares the candidate to commit `621fd0c` using Poppler extracted text,
page counts and raster differences on a representative two-page bilingual fixture:

```bash
python3 scripts/verify_pdf_parity.py --baseline /path/to/sifr-before --candidate target/release/sifr
```

The parity script requires `pdftotext` and `pdftoppm`. It normalizes extracted
whitespace and allows a small raster rounding tolerance. It is not exhaustive
Unicode, accessibility, or print conformance testing. Do not claim a speedup
or full parity until the new gates pass.

### Incremental layout in watch mode

```bash
sifr watch example/book.sifr -f pdf --timings
sifr watch example/book.sifr -f pdf --timings --full-layout
```

PDF and PNG watch sessions keep the last successful layout in memory.
The engine compares parsed blocks exactly, restores the latest safe checkpoint
before the first changed block, and reflows the remaining suffix. Checkpoints
record page and command counts and cursor position, rather than copying every
intermediate page. Checkpoints are recorded only when no float is active.
Theme or data changes invalidate the entire cache. Failed layout attempts
preserve the last valid cache. Restart watch when system or custom fonts change.

With `--timings`, `sifr-layout reused_blocks=... total_blocks=... reused_pages=...`
reports the reused prefix. Use `--full-layout` to disable reuse for comparison
or troubleshooting. A standalone `compile` does not retain previous state.

This is an incremental **layout** milestone, not incremental parsing or
incremental PDF/PNG serialization. The whole document is still read and
parsed, and the complete output is still rendered and written. No persistent
cache or arbitrary mid-paragraph reuse is introduced.

Run the informational release benchmark:

```bash
cargo test --locked --release --lib layout::incremental::tests::benchmark_tail_edit -- --ignored --nocapture
```

It measures warm full-layout versus cached-layout medians for repeated tail
edits, while asserting identical drawing commands. It does not measure
watch polling latency or end-to-end PDF writing time.

#### Verified warm-layout benchmark (1d37e02)

| Environment | Full layout median | Incremental layout median | Speedup |
|---|---:|---:|---:|
| macOS (project owner) | 62.786 ms | 0.855 ms | 73.42x |
| Linux (GitHub Actions) | 74.660 ms | 0.295 ms | 253.04x |

All five edits reused 239 of 240 blocks and 43 completed pages, with identical
drawing commands. These timings measure a tail edit in an already-running layout
session, not cold compilation, full PDF export, or watch polling/debounce latency.
[Linux benchmark](https://github.com/fnx-software/sifr/actions/runs/48122447494).

The checked-in quickstart example now contains its data and theme dependencies.
Basic heading anchors and page-number references are implemented; see the separate paged example below.


### Automatic page numbering (PDF / PNG)

Enable it in the TOML theme:

```toml
page_numbers = true
page_number_start = 1
page_number_align = "center"
```

Or override the same settings using `@page[page_numbers = true, page_number_start = 5, page_number_align = right]`. Alignment is physical (`left`, `center`, `right`), independent of paragraph direction. Numbers use decimal Western digits, a fixed 10-point size, and the theme text color and font. With numbering enabled, the margin must be at least 24 points. Numbering is disabled by default for existing documents. HTML and reflowable EPUB ignore this page decoration. Full and incremental layouts both finalize each page once, and changing numbering settings invalidates the previous layout. Explicitly positioned shapes may still intrude into margins; general header/footer templates are a separate future feature.


### Named heading anchors and page references

Use a stable ID at the end of a heading (ASCII letter, then letters, digits or hyphens; maximum 64 bytes). A page reference in a paragraph or list item uses `\ref{name}`. Inline code is literal.

```markdown
@theme(theme.toml)

# رحلتي في المكتبة القديمة {#intro}

انظر وصف التنين في الصفحة \ref{dragon-details}.

@pagebreak

## التنين الأحمر {#dragon-details}

تبدأ تفاصيل التنين هنا. للعودة إلى المقدمة، انظر الصفحة \ref{intro}.
```

Run `sifr compile example/references.sifr -f pdf` or use PNG. A reference prints the actual page number of the heading's first laid-out line, using the configured start number when numbering is enabled (otherwise physical pages starting at 1). Forward and backward references work across included files. Invalid, missing or duplicate anchors fail compilation. Pagination is recomputed until the reference page map stabilizes, with an eight-pass limit.

HTML and reflowable EPUB export heading IDs when no page references are present. They reject documents containing page-number references rather than inventing fixed pages. PDF references are numeric text, not clickable links. Reference-bearing documents currently use full layout in watch mode, because edits later in the book can change an earlier reference. The incremental checkpoint optimization still applies to documents without page references.

### Paged Markdown blocks

`example/markdown.sifr` demonstrates inline monospace, code blocks, blockquotes, rules and tables across PDF, PNG, HTML and EPUB. Paged tables have equal-width columns, wrapped cells, atomic rows and repeated headers; explicit RTL reverses column order. Oversize rows and unbreakable cells fail explicitly. Code blocks preserve indentation and blank lines, expand tabs to four spaces and reject overlong lines. The basic lexical highlighter described below is available.

### Images, links and code highlighting

Use `![Alternative text](picture.png "160") {caption="Illustration"}`. Local PNG/JPEG assets resolve relative to their source/include file, preserve aspect ratio, and are embedded in PDF, HTML and EPUB. PNG output draws the image as pixels. Images are bounded to 32 MiB and 16 million pixels per asset. Image-bearing documents use full layout in watch mode until asset-aware cache keys are implemented. Captions may flow to the next page; SVG, EXIF orientation handling and float images are not yet supported.

External HTTP/HTTPS/mailto links get PDF annotations and visible underlines in paged output. Unsafe schemes are not activated. Strikethrough is drawn using shaped glyph ranges. Code blocks include a basic lexical highlighter for Rust, PHP, JavaScript/TypeScript, Python, JSON, TOML and SQL; not a complete language grammar. Unknown languages render plain monospace. Multiline lexical state and internal PDF destinations remain future work.


### Automatic table of contents

Place `@toc` or `@toc[title = Contents, depth = 3]` in the document. The depth is 1–5. Named heading IDs are preserved; missing ones are generated without collisions. PDF/PNG paginate until the page map is stable. HTML and EPUB use heading links instead of artificial page numbers. `example/toc.sifr` is a bilingual sample. TOC-containing documents use the safe full-layout path during watch. The table of contents is not a PDF outline yet.

See [syntax](docs/syntax.md), [themes](docs/theme.md), and [components](docs/components.md) for the supported language subset.

### Running page decorations

```toml
page_header = "{title}"
page_header_align = "right"
page_footer = "Page {page}"
page_footer_align = "center"
```

Optional single-line headers/footers support `{title}` and `{page}` placeholders, physical alignment, and the same 10-point font as page numbers. A custom footer replaces the default numeric footer. Both occupy the page margins and require at least 24 points; overly wide decoration text fails rather than clipping. Title/theme changes invalidate cached pages. Fixed-page decorations are ignored by HTML/EPUB.

### Multi-column layout (v0.5 development)

```text
@page[columns = 2, column_gap = 20, dir = auto, page_numbers = true]
# كتاب متعدد الأعمدة
@lorem(350, ar)
```

See [example/columns.sifr](example/columns.sifr). PDF/PNG flow across 1–4 columns in reading order, with page-wide running decorations. Tables repeat headers across column boundaries. See [theme reference](docs/theme.md) for limitations.

### Column-local floats and card grids (v0.5 development)

```text
@float[shape=rect, side=start, width=100, height=120, pad=12]
@lorem(100, ar)

@grid[columns=2, gap=12]
@cell **Strength** — 27
@cell **Dexterity** — 10
@endgrid
```

Float sides follow the document's reading order. Circle floats use `shape=circle` and omit height. Local image floats use `image=picture.png, alt=Illustration, width=100` with automatic aspect ratio. Floats leave at least 80pt for text, are placed without overlap, and are cleared by block-level tables, grids, code, quotes and images. Grids wrap rich-text cells, keep rows atomic across column/page transitions, and fill in reading order. HTML/EPUB use reflowable CSS float/grid approximations. See `example/floats-grid.sifr`. Arbitrary polygons, overlapping floats, grid spans and nested components are not implemented.


### Positioned text, marginalia and paragraph flow (v0.5 development)

`@place[x=160,y=280,width=280,height=140,text=Caption]` places a rich-text overlay on the current physical page, measured in points from its top-left corner. It does not reserve flow space; overlap is intentional and the author is responsible for placement. Overflow is an error. `@sidenote[side=start,text=Note]` uses the physical margin on the logical start side, requires at least 64pt margins, stacks notes without overlap, and rejects a note that cannot fit on its current page. Semantic exports render both as in-flow asides. See `example/positioning.sifr`.

`paragraph_dir = "auto"` allows per-paragraph direction independent of `dir` (document/column order). `widow_control = true` opts into keeping the first or last two lines of a flowing paragraph together when the next clear line fits; active floats and cases with insufficient capacity are excluded. It does not balance columns or remove all nearly empty final pages. Defaults preserve existing documents.


### Reusable components

`@data(components.toml)` loads reusable declarative grid definitions. `@component[monster]{name="Red Dragon",hp=256}` expands a component with checked parameters and defaults into rich-text cards. See `example/components.sifr` and [component docs](docs/components.md). This is a safe placeholder subset, not full Handlebars.


### Publishing foundations (v0.6 development)

Use `@page[size=custom,page_width=432,page_height=648,bleed=9]` for a 6×9 inch trim and 9pt bleed. Dimensions are points. PDF media and bleed boxes include the symmetric bleed; the trim box defines the finished book. Background color extends through bleed; body geometry is unchanged. PNG is still rendered at trim size. Only ordinary RGB PDF is emitted; PDF/X, ICC output intent and CMYK conversion are not implemented.

Load `@data(publication.toml)` containing a `[publication]` table to set title, language, authors, publisher, identifier, description, and contents_title independently of the visual theme. PDF receives title, language, authors, description and creator; EPUB gets the publisher, identifier, title, authors, language, description and navigation title; HTML gets corresponding language and metadata. Unspecified language uses the previous ar/en fallback. See `example/publication.sifr` and `docs/publishing.md`.


### PDF navigation and EPUB direction conformance

PDF headings now produce hierarchical bookmarks based on actual layout positions. TOC rows and numeric `\ref{id}` page references are clickable internal PDF destinations. EPUB and HTML use element `dir` attributes instead of CSS `direction`; code and numeric stat fields have explicit LTR direction. PDF bookmarks and internal links do not change PNG output. Explicit numeric page references remain fixed-layout only.


`crop_marks = true` in `@page` or theme TOML reserves 18pt outside bleed on each edge and draws eight crop marks. It preserves trim layout; internal and external link coordinates follow the shifted origin. `example/print-marks.sifr` is a proof sample. Use `scripts/preflight_pdf.py ... --mark-space 18` for the expanded MediaBox. These are RGB crop marks, not CMYK registration marks or PDF/X output.


`@fullbleed[image=cover.png,alt=Cover artwork]` places a local PNG/JPEG artwork at the start of an empty physical page. The PDF image uses cover-fit cropping and clips at the bleed box (never under the crop marks). PNG uses the corresponding trim crop. HTML/EPUB preserve the artwork as an embedded figure. Subsequent text deliberately overlays the artwork; add `@pagebreak` to start ordinary body pages. Headers/footers remain enabled if configured. Restarting a watch is not needed for tracked artwork edits; image-bearing documents use full reflow.


### Interactive documents (v0.7 development)

`@accordion[title=Details,text=**Rich text**,open=true]` produces a keyboard-accessible native HTML details/summary element. PDF/PNG and EPUB include expanded content, regardless of `open`. `@chart[title=Attributes,unit=points]` followed by `@bar[label=Strength,value=27]` rows and `@endchart` creates a nonnegative integer bar chart. HTML displays bars plus a readable table, PDF/PNG draw paged bars, and EPUB preserves data as a table. No executable author code, external runtime or network resources are required. See `example/interactive.sifr`.


### Local live preview

```bash
sifr preview example/interactive.sifr --port 8787
```

Open the announced `http://127.0.0.1:8787/` address. It polls dependencies, replaces the HTML preview only after successful changes, and shows errors while keeping the last good document. This is a local development server: loopback binding, strict Host checking, fixed routes, iframe sandbox and content security policy. It does not expose source files, upload endpoints or arbitrary scripting. Stop it with Ctrl+C. It previews reflowable HTML, not the paged PDF/PNG geometry; use `watch -f pdf` for print output.


### Output safety

All renderers stage output in exclusively created files beside the destination, then rename after successful rendering. Source dependencies, symbolic links, and Unix hard-link aliases are rejected, including derived multipage PNG names. All PNG pages are rendered before publishing any; final renames are per-file, not a group transaction. Obsolete page files from previous exports are not deleted automatically. Compile only trusted local source documents: includes and asset paths intentionally access the local filesystem.


### Book apparatus

Use `Text[^source]` and a one-line definition `[^source]: **Source information**`. Notes are numbered by first reference, not definition order, and all references link to the same note. By default, the endnotes section is appended; `@notes[title=Notes and sources]` places it explicitly. These are **endnotes**, not page-bottom footnotes. Subject indexes use `@index[title=Index]`, one or more `@index-entry[term=Dragon,anchor=chapter]` lines, and `@endindex`. Targets are explicit heading IDs, sorted by case-insensitive Unicode code point order (not locale-specific collation). PDF/PNG resolve actual page numbers; HTML/EPUB link to heading IDs across chapters. See `example/book-apparatus.sifr`.


### Paged live preview

`target/release/sifr preview example/book-apparatus.sifr --format pdf --port 8787` serves the actual PDF bytes rendered by the same engine as compile, including margins, columns, links and print geometry. It retains fonts and incremental layout checkpoints across edits (reference-bearing documents may require a full layout). No temporary export is written. Use a browser with a native PDF viewer or the Open document link. Browser page/zoom state may reset on reload. This server is still local only and intended for trusted source documents.


### Editable Word export (v0.9 development)

`target/release/sifr compile example/editable.sifr -f docx` produces a native OOXML Word document with editable paragraphs, styled headings, rich text, tables, embedded PNG/JPEG, external and internal links, page breaks, basic columns, metadata, and expanded interactive blocks. The print geometry is intentionally reflowable: lists use literal markers, positioned text and notes reflow, chart values become tables, and full-bleed images become inline images. Numeric fixed-page references and decorative circle/rectangle floats are rejected. Print-only marks, bleed and running header/footer/page-number settings are not reproduced. This is not PDF-to-Word visual parity. Structural package checks and an independent LibreOffice opening smoke test are provided.


`@tabs[title=Languages,selected=2]` starts a group of 2–8 `@tab[label=English,text=Content]` panels terminated by `@endtabs`. HTML uses native keyboard-operable radio controls styled as tabs, without JavaScript. PDF/PNG/EPUB/DOCX render every panel in order. See `example/tabs.sifr`.


### Release candidate

The branch `release/v1.0-rc` uses version `1.0.0-rc.1`. `sifr check example/editable.sifr -f docx` performs a real export in an exclusive disposable directory and publishes nothing to the project. `sifr preview example/book-apparatus.sifr -f pdf` serves the fixed-layout preview. See [CHANGELOG](CHANGELOG.md), [release gates](docs/release.md), and [DOCX format limits](docs/docx.md). Stable publishing and registry release are deliberately manual after validation.


### Document effects

Optional `[effects.text_shadow]` and `[effects.box_shadow]` theme tables provide offset, blur, RGB color and opacity. See `example/effects.toml`, `example/effects.sifr` and [effects](docs/effects.md). PDF and PNG share a bounded soft-shadow raster pass; the foreground remains vector text in PDF. Box shadows apply only to grid/component cards, stat blocks and positioned text frames. HTML uses CSS; EPUB and DOCX preserve editable/readable content without decorative shadows. No effect is enabled by default. Sifr Studio will use Rust + Tauri, not Flutter; see [architecture](docs/architecture.md) and [Studio](docs/studio.md).


### Starter templates

Use `sifr templates`, `sifr new my-book --template novel`, then `sifr compile my-book/main.sifr -f pdf`. Eleven embedded starter packs use the existing source/theme/data syntax. Reuse a local template with `sifr new another-book --template-dir my-book`. No remote registry, overwrite or second renderer. See [template guide](docs/templates.md).


### Programmable components (development)

Create a local project with `sifr new my-characters --template-dir example/component-pack`, then `sifr compile my-characters/main.sifr -f pdf --allow-scripts`. A developer writes a Rhai component program returning existing document blocks; authors only supply `@component` parameters. Script execution is opt-in for trusted projects. See [programmable components](docs/programmed-components.md).

### Advanced programmable components (API v2 development)

Use named object styles, nested components, atomic containers and validated vector/SVG geometry. Try `sifr new advanced-cards --template-dir example/advanced-component-pack`, then `sifr preview advanced-cards/main.sifr -f pdf --allow-scripts`. See [advanced component design](docs/advanced-components.md) for the bounded contract and format fallbacks.

### Native primitive overrides (pre-Studio)

Inspect the built-in catalog with `sifr primitives`. Override individual heading, paragraph, inline, quotation, table, callout and other styles from a template data pack or the user theme. Try `sifr new primitive-demo --template-dir example/primitive-pack`; see [primitive components](docs/primitives.md).

### Sifr Studio — P2 development slice

An initial local Tauri source workspace, native component registry and paginated editor preview are in development. Build the local UI with `npm --prefix studio install --ignore-scripts` and `npm --prefix studio run build`, then run `cargo run --manifest-path studio/src-tauri/Cargo.toml` (separate desktop dependency resolution). See [Studio instructions and limits](studio/README.md). The standalone CLI build remains unchanged.

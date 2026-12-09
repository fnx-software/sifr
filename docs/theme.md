# Sifr theme reference — development v0.4

Theme TOML is optional; omitted values use defaults.

```toml
font_family = "Amiri"
page_size = "a4"
dir = "auto"
margin = 42.0
font_size = 15.0
line_height = 24.0
page_bg = [250, 243, 224]
text_color = [35, 28, 24]
accent_color = [146, 38, 16]
card_bg = [247, 240, 224]
shape_color = [180, 75, 45]
page_numbers = true
page_number_start = 1
page_number_align = "center"
```

Page size: a4, a5, b5, letter. Distances are points, colors are RGB triplets. Direction: auto, ltr, rtl. Page numbers are optional, require at least 24 points of margin, and use physical left/center/right alignment. `@page[size = a5, page_numbers = true]` overrides supported settings. HTML/EPUB reflow their text and ignore paged footers. Custom page sizes and professional print color spaces are future work.

## Running page decorations

`page_header` and `page_footer` are optional single-line templates (max 512 bytes). `{title}` and `{page}` expand at page finalization. `page_header_align` and `page_footer_align` select left/center/right. Custom footer replaces default page number. Margins must be at least 24 points, and overly wide decorations are errors.

## Multi-column paged flow (v0.5 development)

`columns = 2` selects 1–4 equal-width columns; `column_gap = 20.0` sets the gutter in points. Each column requires at least 80 points of available width. Both settings are available in `@page` and TOML. Explicit RTL/LTR or the document's first strong text determines physical column order. Flow advances through columns before creating a new page; `@pagebreak` always advances to a new physical page. Headers and footers remain page-wide, and table headers repeat at column boundaries. HTML/EPUB remain reflowable and ignore paged columns. Existing page-coordinate circle floats are rejected in multi-column mode until column-aware floats are implemented. No column balancing or spanning blocks yet.


`paragraph_dir = "auto"` (or `ltr`, `rtl`) overrides paragraph shaping independently of document reading order. If absent, `dir` retains its prior behavior. `widow_control = true` enables two-line first/last-line protection for ordinary flow when no float obstructs the current line; it is off by default. These settings are also supported in `@page`.


## Custom trim and bleed

`page_size = "custom"` with both `page_width` and `page_height` in points (144–1440 each; additional pixel budget applies). For `@page`, use `size=custom`. `bleed` is optional symmetric PDF bleed (0–72pt); PDF layout coordinates are relative to trim and its background extends through bleed. PNG remains trim-size. This does not provide print color management or PDF/X.


`crop_marks = true` reserves 18pt of physical media outside bleed and adds RGB crop marks in PDF; trim geometry and all other export formats are unchanged.


See [effects](effects.md) for optional `[effects.text_shadow]` and `[effects.box_shadow]` tables. Effects are paint-only; no layout space is reserved and shadows clip at trim in paged output.

## Native primitive styles

Use `[primitives.heading1]`, `[primitives.paragraph]`, `[primitives.bold]`, `[primitives.table]` and other typed property tables. Templates can split patches across `@data` files; user theme properties take precedence over explicitly registered native plugin and template properties. See [primitive components](primitives.md) for the complete contract and examples.

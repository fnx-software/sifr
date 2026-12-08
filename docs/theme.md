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

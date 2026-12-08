# Document effects

Sifr supports optional outer text and box shadows, not an arbitrary CSS or InDesign-effects engine. Keep visual settings in the existing theme TOML. For example:

```toml
[effects.text_shadow]
offset_x = 1.5
offset_y = 2.0
blur = 2.0
color = [65, 35, 165]
opacity = 0.55

[effects.box_shadow]
offset_x = 5.0
offset_y = 6.0
blur = 5.0
color = [0, 100, 200]
opacity = 0.5
```

Use `@theme(effects.toml)`. Units are points, offsets can be negative, blur is 0–12pt, offsets are bounded to +/-72pt, opacity is 0–1, color is an RGB array. Omit a table to disable that effect. Opacity zero also disables it. There is one theme-wide text shadow and one theme-wide card shadow; no per-character selectors, named styles, spread, multiple shadows, inner shadows, or blend modes yet.

PDF and PNG share a 216dpi local alpha-mask renderer with an approximate Gaussian blur. The PDF foreground remains searchable vector glyphs and vector card geometry; only the shadow is an image. The effect is clipped to trim (not the bleed or crop marks) and does not affect line breaks, layout, or pagination. Box shadows are emitted only for cards, stat blocks and positioned text frames, never backgrounds, table lines or chart bars. Allow adequate gaps between boxes. Text shadow applies to all paged text, including headings and running decorations. HTML uses native CSS, so exact soft-shadow appearance is not guaranteed to match PDF pixels. EPUB and DOCX preserve content but intentionally omit shadow effects; editable Word remains reflowable. This is RGB output, not PDF/X compliance.

```bash
sifr compile example/effects.sifr -f pdf
sifr compile example/effects.sifr -f png
sifr compile example/effects.sifr -f html
python3 scripts/verify_shadows.py target/release/sifr
```

The independent PDF check compares raw extracted text and visible colored shadow pixels in Poppler-rendered output. Actual visual review is still necessary. No new Cargo dependency is introduced.

The Poppler fixture checks text-only, box-only and combined shadows separately against the unchanged source layout, so one working effect cannot mask a missing second effect. PNG reuses the same shaped high-DPI buffer for the foreground and text shadow.

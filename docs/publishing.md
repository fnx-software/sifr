# Publishing (v0.6 development)

The first publishing milestone supplies physical trim dimensions, symmetric PDF bleed, and book metadata. Example:

```text
@data(publication.toml)
@page[size=custom,page_width=432,page_height=648,bleed=9,margin=36]
```

Points use 72pt per inch. A 432×648pt trim is 6×9in; 9pt bleed on every edge produces a 450×666pt PDF media box. The trim box is inset by 9pt. Only the page background automatically extends through bleed. Full-bleed artwork and printer marks are not implemented. PNG excludes bleed; reflowable outputs ignore fixed geometry.

```toml
[publication]
title = "Carnet de publication"
language = "fr-FR"
authors = ["Sifr Examples"]
publisher = "Sifr Examples"
identifier = "urn:sifr:example:publication-fr"
description = "Un exemple de publication avec métadonnées."
contents_title = "Sommaire"
```

Publication metadata is loaded through `@data`, with no more than one publication table across distinct data files. The explicit title overrides the first heading as the publication title, including running headers; the heading content is unchanged. Language tags use a bounded syntactic subset, not registry validation. An explicit identifier is preserved in EPUB, and otherwise a content-derived identifier is used. PDF gets title, language, authors and description, not publisher/ISBN fields yet.

## Independent verification

```bash
sifr compile example/publication.sifr -f pdf
python3 scripts/preflight_pdf.py example/publication.pdf --trim-width 432 --trim-height 648 --bleed 9
sifr compile example/publication.sifr -f epub
epubcheck example/publication.epub
```

Poppler checks page boxes and font embedding; EPUBCheck checks the EPUB package. Neither validates all visual/typographic requirements. Do not claim PDF/X compliance: krilla's PDF/A and PDF/UA configuration is not a PDF/X validator, and a PDF with boxes is not automatically a PDF/X document. Output intent, ICC color transforms, printer-specific profile selection, and an independent PDF/X validator remain mandatory release work.


### Crop marks

Enable `crop_marks=true` to reserve 18pt of media outside the bleed area. A 432×648pt trim with 9pt bleed and 18pt mark space has a 486×702pt MediaBox, an inset 450×666pt BleedBox, and the original trim inset by 27pt. The eight marks stay outside bleed; they use RGB black. PNG and reflowable formats ignore marks. Test `example/print-marks.sifr` with `--mark-space 18` in the geometry preflight script. Full-bleed artwork and color-managed production remain future work.


### Full-bleed artwork

Start an empty page with `@fullbleed[image=cover.png,alt=Cover artwork]`, then add an explicit `@pagebreak` before body content. The image preserves aspect ratio, center-crops to the bleed rectangle, and clips before the crop-mark area. The PNG preview uses the same trim crop. Text after the directive overlays the image by design. Use an appropriate high-resolution source; effective resolution, print color management, cover spine calculations and PDF/X validation are not yet enforced. The path is relative to the containing source file and tracked by watch.

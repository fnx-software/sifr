# Editable DOCX export

Run `sifr compile example/editable.sifr -f docx`. Word determines pagination; the exported content is not a screenshot or flattened PDF. Text, headings, paragraphs and tables are editable, images are embedded, and hyperlinks target real Word bookmarks or external URLs. The exporter uses the existing ZIP dependency and emits a bounded OOXML package.

Supported: bilingual paragraph direction and basic run styling; heading styles; lists with literal markers; tables and grid cells; local raster artwork; page breaks; section dimensions, margins and columns; notes, subject index and TOC as internal links; chart values and expanded disclosures; document title/author/language/description. 

Unsupported: exact print positioning, bleed/marks, running page decorations, Word-native list numbering, native Word endnote fields, arbitrary shape floats, and fixed Sifr page references. Shape-only floats and fixed page references fail explicitly. Absolute text and margin notes become in-flow paragraphs; full-bleed and image floats become ordinary embedded images. No claim of Word visual parity or all OOXML feature support.

Validate the package using `python3 scripts/verify_docx.py example/editable.docx`. Optionally run with `--libreoffice` for an independent open/render smoke test. Inspect actual output in Word or LibreOffice before publication.

Paragraphs use logical OOXML alignment (`w:jc=start`) rather than legacy physical `left/right`, with independent bidi flags. Table direction follows its header text (or document direction for headerless grids). The independent LibreOffice smoke test checks actual horizontal coordinates for the Arabic heading and English paragraph.

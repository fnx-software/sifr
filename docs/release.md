# Sifr 1.0 release gates

Status: **1.0.0-rc.1 — release candidate**, not a stable tag. The candidate scope is a local, declarative authoring engine with PDF, PNG, HTML, EPUB and editable DOCX outputs. It is not a complete InDesign or Typst replacement.

## Candidate acceptance

- Locked Rust check/test/release build on Linux, macOS and Windows.
- Independent HTML and PDF live-preview HTTP tests, including failure recovery and host checks.
- PDF representative raster/text parity, physical print-box and font-embedding checks.
- EPUBCheck on all checked-in representative semantic samples, including notes/index/tabs.
- DOCX package XML/relationship integrity and independent LibreOffice opening/render smoke.
- Candidate packages generated with SHA-256 checksums and source crate package verification.
- Human visual review on representative Arabic/English books, multi-column pages and actual Word documents.

## Stable release blockers / deferred scope

Do not label the current branch 1.0.0 stable until the acceptance gates are reviewed. In particular, actual user workloads and Arabic PDF text extraction need validation. Complex Arabic combining marks can duplicate in extracted text; representative visual parity alone does not establish correct searchable/copyable Unicode. Full PDF/X, ICC output intent and CMYK are not implemented. RGB proof PDF is the supported print format. Page-bottom footnotes, full column balancing, locale-aware indexing, advanced Unicode line breaks/hyphenation, explicit OpenType controls, arbitrary contours, nested grid/components, full Handlebars, general scripting, additional LaTeX/slides exporters and Tauri Studio remain outside the candidate's verified scope. Endnotes are supported but are not foot-of-page notes. Word export is editable/reflowable rather than print-identical.

## Use

```bash
cargo build --locked --release
target/release/sifr --version
target/release/sifr check example/book-apparatus.sifr -f pdf
target/release/sifr check example/editable.sifr -f docx
target/release/sifr preview example/book-apparatus.sifr -f pdf
python3 scripts/package_release.py target/release/sifr --out dist
```

`check` performs a real export into an exclusive disposable directory. It does not certify PDF/X/EPUB/OOXML conformance; independent validators are separate. Generated artifacts are candidate binaries only. No workflow creates a stable Git tag, publishes to a registry or merges branches. Font availability affects rendering across platforms; install the same licensed fonts for reproducible layout. Only compile trusted local source documents; include/data/image directives can read local paths.

## Stable publication

After review, resolve or explicitly accept every blocker, decide the supported 1.0 scope, change Cargo.toml and Cargo.lock together to 1.0.0, rerun release gates on the exact commit, then tag and publish from the approved branch. The release candidate workflow deliberately does not publish automatically.


RC follow-up: neutral text such as note numbers inherits the document's direction when paragraph_dir=auto, and chart bars grow in their label's direction. This fixes inconsistent alignment in the bilingual editable sample; it does not certify Arabic PDF extraction.


Release archive packaging uses `scripts/release-files.txt` as an explicit source manifest; update it when adding distributable examples or docs. Generated output files are excluded. ZIP and tar/gzip metadata, paths, file order and permissions are normalized. Identical inputs using the same packaging runtime produce identical archives. This is not a claim of reproducible Rust binaries across machines or compression implementations. The archive and checksum are staged before replacement; the pair is not a filesystem-wide transaction.


PDF search/copy follow-up: embedded simple ASCII words within RTL lines are serialized in logical order at their original shaped positions. The independent Poppler raw-text smoke checks this regression; this does not solve general Arabic cluster mappings, all Unicode scripts, or tagged PDF reading order. Representative raster/text parity is still required.


Document effects are opt-in. New feature work remains on a separate branch until the candidate's regression checks pass. Shadow-enabled RGB proof output is not PDF/X or an ICC/CMYK implementation. Studio is a separate Tauri application and is not a stable CLI release requirement.

# Interactive documents and preview (v0.7 development)

Native HTML details/summary disclosures require no script. A disclosure always expands in PDF, PNG and EPUB; it cannot hide print content. Charts use nonnegative integer values and accessible table labels. EPUB receives the same values as a readable table without interactive scripts.

```text
@accordion[title=Details,text=**Rich text**,open=true]
@chart[title=Attributes,unit=points]
@bar[label=Strength,value=27]
@bar[label=Dexterity,value=10]
@endchart
```

The local server starts with `sifr preview example/interactive.sifr --port 8787`. Open the displayed loopback URL and edit the source or included data/theme/images. It checks mtime and length of known dependencies on browser polls, retries unsuccessful builds, and preserves the last good HTML. The preview's script only controls reload/status; author documents contain no script, run in a sandboxed iframe, and use a restrictive CSP. The server rejects nonlocal Host headers and serves only three fixed routes. This is not a public hosting server. Do not proxy it to an external network. It does not provide scroll preservation, file editing, drag/drop, or Flutter integration. The browser is responsible for rendering reflowable HTML.

Run `python3 scripts/verify_preview.py target/debug/sifr` after a debug build for the end-to-end preview test.


Use `--format pdf` for fixed-layout preview using the same PDF byte renderer as compile, with warm font/layout state and retention of the last successful PDF. The PDF frame uses the browser's native viewer; HTML remains sandboxed. Direct document links can open the PDF in a separate viewer. Files are not served from disk. PDF rendering and serialization still run in full, with incremental layout where safe. Viewer behavior is browser-dependent.


### Tabs

Use `@tabs[title=Languages,selected=2]`, two to eight `@tab[label=...,text=...]` lines, and `@endtabs`. Selection is 1-based (default first). HTML uses native radio group semantics and CSS; there is no scripted WAI-ARIA tab widget or arbitrary author script. All static exports include every panel in order. Labels must be unique within a group. Nested panels and animation are not supported.

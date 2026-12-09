# Programmable components (development API v1/v2)

A component developer writes a local Rhai program and defines its parameter names in TOML. A writer calls the same `@component` directive used for declarative components. Sifr evaluates the program before layout and converts its result to existing semantic blocks; all five exporters reuse their normal paths. The legacy native Plugin trait is not a dynamic plugin SDK. No DLL, native module loader, arbitrary HTML, or second layout engine is introduced.

## Quickstart

```bash
sifr new my-characters --template-dir example/component-pack
sifr compile my-characters/main.sifr -f pdf --allow-scripts
sifr preview my-characters/main.sifr -f pdf --allow-scripts
sifr check my-characters/main.sifr -f html --allow-scripts
```

A script component can be included in an existing project using `@data(components.toml)`. Paths are relative to the declaring TOML file. The manifest must list both the data file and every script when distributing a local template. Copying a template never runs code. Legacy parameters arrays remain supported: every listed argument is required and passed as a string. New fields tables bind validated, typed arguments before execution; do not mix the two declaration modes. Each invocation has a fresh scope with a constant args map. Script source is compiled once per path per document load, and invoked scripts are watched dependencies.

## Contract

### Typed fields and metadata (API v1, additive)

Both component kinds may declare optional title, description and version strings, and a fields table. The script-free Rust API `sifr::parser::inspect_components(path)` and CLI `sifr components components.toml` return a name-sorted catalog (TOML on the CLI), even when the script is absent. Neither reads nor runs script code. This is metadata, not a trust grant. `api` remains the runtime contract; `version` identifies the author's component version.

```toml
[script_components.character-stats]
api = 1
file = "components/character-stats.rhai"
title = "Character Statistics"
description = "Calculated ability scores"
version = "1.0.0"

[script_components.character-stats.fields.name]
type = "string"
required = true
max_length = 128

[script_components.character-stats.fields.str]
type = "integer"
label = "Strength"
default = 10
min = 1
max = 30
```

Types: `string`, `integer` (i64), `number` (finite f64), `boolean` (`true`/`false`), and `enum` (string selected from `choices`). Defaults use TOML values of the declared type (number also accepts integer defaults); numeric bounds are inclusive. String length bounds count UTF-8 bytes (maximum 2048). A field without a default is required unless `required = false`; an omitted optional field without a default is Rhai unit `()` or empty literal text in a declarative component. Required fields cannot also have defaults. Explicit invocation values retain the existing literal syntax (including the ban on empty invocation values). Schema declarations and unknown/missing/out-of-range inputs fail explicitly. At most 32 typed fields are allowed. Labels and descriptions are optional literal strings; field keys are sorted for inspection. In a typed script, `args.str` is an integer directly, not a string.

Declarative typed fields must match their placeholders exactly; use field defaults instead of the legacy defaults table. They are converted to literal text, never parsed as additional markup. Legacy declarations continue to work.

### Deterministic expansion and reload

Identical script source and validated inputs on the same engine build produce the same semantic blocks, independent of invocation history. The runtime uses fresh scopes, ordered inputs and no exposed time, random, network, process or filesystem APIs. Tests compare blocks across fresh loads and HTML across processes. This is not a promise of byte-identical PDF, EPUB or DOCX across different builds, fonts, environments or metadata timestamps. Script files are tracked as dependencies; bounded content fingerprints detect edits even with unchanged mtime/size. The successful build records the digest of the script bytes actually compiled, so a concurrent edit or removal during rendering remains visible to the next poll. Preview and watch recover when a missing or invalid dependency is repaired, preserving the last valid output. This remains polling-based trusted-local compilation, not an OS sandbox.

### Legacy declaration

```toml
[script_components.character-stats]
api = 1
file = "components/character-stats.rhai"
parameters = ["name", "str", "dex", "con", "int", "wis", "cha"]
```

```text
@component[character-stats]{name="Aragon",str=18,dex=14,con=16,int=12,wis=10,cha=15}
```

Return an array of 1–32 object maps. A span is a literal string or a map with text and optional boolean bold/italic and RGB color. Each spans array has 1–32 spans. Supported blocks:

| kind | Required fields |
|---|---|
| paragraph | spans |
| heading | level (1–5), spans; no explicit anchor |
| grid | columns (1–4), gap (integer 0–72pt), cells (1–64 arrays of spans) |
| table | headers (1–8 arrays of spans), rows (1–32 rows of equally many cells) |

The renderer handles wrapping, pagination, font shaping, direction, and escaping. There are no custom coordinates, SVG, arbitrary nesting, per-component font families/object styles, page references, raw HTML/JavaScript or resource access in API v1. Existing global theme and layout limits apply. Future primitives should be driven by real publication examples rather than renderer-specific plugins.

## Trust and bounds

Script execution is disabled by default, even if a project declares components. Pass `--allow-scripts` only for trusted projects. In Rust, opt in with `PluginRegistry::new().with_script_components(true)` when calling `load_document`. CLI compile/check/watch/preview accept the flag. Paths cannot be absolute, contain traversal or symlinks, or leave the declaring data directory. Rhai is embedded with external modules and timestamps disabled, no filesystem/process/network functions registered, eval disabled, operation/recursion/collection/source limits and bounded output text. These are defense-in-depth, not an OS sandbox or a guarantee against hostile inputs or interpreter vulnerabilities. Do not enable arbitrary downloaded code automatically. Studio must separately scope file access and enforce a trust decision. Use the script-free declarative components for untrusted content. The trusted-local CLI file-loading model remains unchanged.

Limits: 64 KiB script, 50,000 interpreter operations per call, 16 call levels, 256 calls per document, 64 KiB text per call, 2 MiB total script output text, 2048 bytes per span. No network registry or automatic downloads. The example uses original tabletop rules sample data, not copied rulebook artwork.

## API v2 — advanced component design

See [Advanced components](advanced-components.md) for named object styles, bounded nested component calls, measured containers and vector/SVG output. API v1 remains supported with its original output kinds; v2 is opt-in per script declaration.

API v2 additionally accepts heading level 6; API v1 remains 1–5. Native primitive style patches do not execute Rhai and can be loaded without script permission. See [primitive components](primitives.md).

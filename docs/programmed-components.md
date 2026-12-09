# Programmable components (development API v1)

A component developer writes a local Rhai program and defines its parameter names in TOML. A writer calls the same `@component` directive used for declarative components. Sifr evaluates the program before layout and converts its result to existing semantic blocks; all five exporters reuse their normal paths. The legacy native Plugin trait is not a dynamic plugin SDK. No DLL, native module loader, arbitrary HTML, or second layout engine is introduced.

## Quickstart

```bash
sifr new my-characters --template-dir example/component-pack
sifr compile my-characters/main.sifr -f pdf --allow-scripts
sifr preview my-characters/main.sifr -f pdf --allow-scripts
sifr check my-characters/main.sifr -f html --allow-scripts
```

A script component can be included in an existing project using `@data(components.toml)`. Paths are relative to the declaring TOML file. The manifest must list both the data file and every script when distributing a local template. Copying a template never runs code. All referenced parameters are required; their values are strings, including numeric-looking arguments. A developer can use Rhai's parse_int or parse_float to interpret them. Each invocation has a fresh scope with a constant args map. Script source is compiled once per path per document load, and invoked scripts are watched dependencies.

## Contract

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

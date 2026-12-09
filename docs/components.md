# Sifr components — current implementation

## StatBlock

`@data(monsters.toml)` loads TOML records; `@StatBlock(id="red_dragon")` renders the selected record.

```toml
[monsters.red_dragon]
name = "Red Dragon"
kind = "Dragon"
ac = 19
hp = 256
stats = "STR 27"
action = "Fire breath"
```

StatBlock wraps its fields and remains atomic on a page. Missing IDs and duplicate records are errors.

The built-in StatBlock is separate from the generic declarative and programmable component APIs below.

## Declarative components (v0.5 development)

```toml
[components.monster]
columns = 2
gap = 10.0
cells = ["**{{name}}**", "HP: {{hp}}", "AC: {{ac}}", "_{{kind}}_"]

[components.monster.defaults]
kind = "Dragon"
ac = "19"
```

Load with `@data(components.toml)`, then invoke `@component[monster]{name="Red Dragon",hp=256}`. Definitions are checked before rendering; missing/unknown/duplicate parameters are errors. Values are inserted as literal text, not interpreted as Markdown, executable code or nested directives. Quoted invocation values may contain commas. The supported interpolation subset is `{{parameter}}`; full Handlebars, file templates, nested components and arbitrary component layouts are not implemented. Components expand to the existing rich-text grid AST, so all five exporters and incremental layout work without separate renderers. Data changes are tracked by watch.

Typed fields and optional title, description and version are shared with programmable components. See [Programmable components](programmed-components.md) for the schema, defaults, bounds and script-free inspector API. For a declarative component, fields must match the interpolation placeholders and cannot be combined with legacy defaults.

Declarative grids can set `object_style = "card"` to use a named `[object_styles.card]` definition for their cells, without enabling scripts. See [Advanced components](advanced-components.md) for style bounds and format fallbacks.

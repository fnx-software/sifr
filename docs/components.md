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

Generic declarative component templates, custom parameter schemas, grids, and Handlebars are not implemented yet. This document describes only the built-in component.

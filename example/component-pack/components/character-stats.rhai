// API v1: args contains literal string values from @component.
fn modifier(score) {
    if score >= 10 { (score - 10) / 2 }
    else { (score - 11) / 2 }
}

let labels = ["STR", "DEX", "CON", "INT", "WIS", "CHA"];
let keys = ["str", "dex", "con", "int", "wis", "cha"];
let cells = [];
for i in 0..6 {
    let score = parse_int(args[keys[i]]);
    if score < 1 || score > 30 {
        throw "Ability score must be between 1 and 30";
    }
    let mod = modifier(score);
    let sign = if mod >= 0 { "+" } else { "" };
    let ink = if mod < 0 { [170, 45, 35] } else { [35, 100, 65] };
    cells.push([
        #{ text: labels[i], bold: true, color: [125, 41, 27] },
        #{ text: "  " + score.to_string() + " (" + sign + mod.to_string() + ")", color: ink }
    ]);
}
[
    #{ kind: "heading", level: 3, spans: [args.name] },
    #{ kind: "grid", columns: 3, gap: 12, cells: cells }
]

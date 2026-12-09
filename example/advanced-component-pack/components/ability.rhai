let score = parse_int(args.score);
if score < 1 || score > 30 { throw "Invalid score"; }
let bonus = if score >= 10 { (score - 10) / 2 } else { (score - 11) / 2 };
let sign = if bonus >= 0 { "+" } else { "" };
let ink = if bonus < 0 { [170,45,35] } else { [35,100,65] };
[
    #{ kind:"container", style:"ability", children:[
        #{ kind:"paragraph", spans:[#{text:args.label,bold:true}] },
        #{ kind:"paragraph", spans:[#{text:score.to_string()+" ("+sign+bonus.to_string()+")",color:ink,bold:true}] }
    ]}
]

let labels = ["STR","DEX","CON","INT","WIS","CHA"];
let keys = ["str","dex","con","int","wis","cha"];
let cards = [];
for i in 0..6 {
    cards.push(#{ kind:"component", name:"ability", args:#{label:labels[i],score:args[keys[i]]} });
}
[
    #{kind:"container",style:"panel",children:[
        #{kind:"heading",level:3,spans:[args.name]},
        #{kind:"svg",width:120,height:64,alt:"Crimson and teal character seal",source:
            "<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 120 64'><rect x='2' y='2' width='116' height='60' fill='#7D291B'/><circle cx='60' cy='32' r='23' fill='#239B82'/><path d='M60 14 L78 32 L60 50 L42 32 Z' fill='#FCF4DA' stroke='#44261E'/><path d='M14 32 Q27 8 40 32 M80 32 C90 8 100 56 106 32' fill='none' stroke='#FCF4DA' stroke-width='2'/></svg>"
        },
        #{kind:"container",columns:3,style:"grid",children:cards},
        #{kind:"component",name:"rank",args:#{label:"Character profile"}}
    ]}
]

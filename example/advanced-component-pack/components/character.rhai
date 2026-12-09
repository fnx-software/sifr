let labels = ["STR","DEX","CON","INT","WIS","CHA"];
let keys = ["str","dex","con","int","wis","cha"];
let cards = [];
for i in 0..6 {
    cards.push(#{ kind:"component", name:"ability", args:#{label:labels[i],score:args[keys[i]]} });
}
[
    #{kind:"container",style:"panel",children:[
        #{kind:"heading",level:3,spans:[args.name]},
        #{kind:"svg",width:120,height:64,alt:"Crimson and teal character seal",paths:[
            #{kind:"rect",x:2,y:2,width:116,height:60,fill:[125,41,27]},
            #{kind:"circle",cx:60,cy:32,r:23,fill:[35,155,130]},
            #{kind:"path",d:"M60 14 L78 32 L60 50 L42 32 Z",fill:[252,244,218],stroke:[68,38,30],stroke_width:1},
            #{kind:"path",d:"M14 32 Q27 8 40 32 M80 32 C90 8 100 56 106 32",stroke:[252,244,218],stroke_width:2}
        ]},
        #{kind:"container",columns:3,style:"grid",children:cards},
        #{kind:"component",name:"rank",args:#{label:"Character profile"}}
    ]}
]

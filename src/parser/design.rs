//! Resolved, bounded component design nodes. Geometry is shared by every exporter.
use std::collections::HashMap;
use serde::Deserialize;
use super::{Block, RichSpan, plain_text};

pub const MAX_DEPTH: usize = 8;
pub const MAX_PATHS: usize = 32;
pub const MAX_SEGMENTS: usize = 128;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ObjectAlign {
    #[default]
    Start,
    Center,
    End,
}

impl ObjectAlign {
    pub fn as_str(self) -> &'static str {
        match self { Self::Start => "start", Self::Center => "center", Self::End => "end" }
    }
    pub(crate) fn offset(self, free: f32, rtl: bool) -> f32 {
        match self {
            Self::Center => free / 2.0,
            Self::Start if rtl => free,
            Self::End if !rtl => free,
            _ => 0.0,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ObjectStyle {
    pub fill: Option<[u8; 3]>,
    pub border_color: Option<[u8; 3]>,
    pub border_width: f32,
    pub padding: f32,
    pub gap: f32,
    pub margin_before: f32,
    pub margin_after: f32,
    pub opacity: f32,
    pub align: ObjectAlign,
    pub text_color: Option<[u8; 3]>,
    /// Direct paragraph/heading base direction, independent of frame order.
    pub paragraph_dir: Option<String>,
}

impl Default for ObjectStyle {
    fn default() -> Self {
        Self { fill: None, border_color: None, border_width: 0.0, padding: 8.0, gap: 6.0,
            margin_before: 0.0, margin_after: 0.0, opacity: 1.0,
            align: ObjectAlign::Start, text_color: None, paragraph_dir: None }
    }
}

impl ObjectStyle {
    pub(crate) fn validate(&self) -> Result<(), String> {
        if ![self.padding,self.gap,self.margin_before,self.margin_after].iter().all(|v| (0.0..=72.0).contains(v))
            || !(0.0..=12.0).contains(&self.border_width) || !(0.0..=1.0).contains(&self.opacity)
            || (self.border_width > 0.0) != self.border_color.is_some() {
            return Err("Invalid object style: spacing 0–72pt, border 0–12pt with color, opacity 0–1".into());
        }
        if self.paragraph_dir.as_deref().is_some_and(|dir| !["auto", "ltr", "rtl"].contains(&dir)) {
            return Err("Object style paragraph_dir must be auto, ltr or rtl".into());
        }
        Ok(())
    }

    pub(crate) fn text_direction<'a>(&'a self, document: Option<&'a str>) -> Option<&'a str> {
        self.paragraph_dir.as_deref().or(document)
    }

    pub(crate) fn inset(&self) -> f32 { self.padding + self.border_width }

    pub(crate) fn transparent(gap: f32) -> Self {
        Self { padding: 0.0, gap, ..Self::default() }
    }
}

pub(super) type Styles = HashMap<String, ObjectStyle>;

#[derive(Clone, Debug, PartialEq)]
pub struct FrameSpec {
    pub style: ObjectStyle,
    pub columns: u8,
    pub children: Vec<Block>,
}

impl FrameSpec {
    pub(crate) fn validate(&self, depth: usize) -> Result<(), String> {
        if depth >= MAX_DEPTH || !(1..=4).contains(&self.columns)
            || self.children.is_empty() || self.children.len() > 64 {
            return Err("Container requires 1–4 columns, 1–64 children and depth below 8".into());
        }
        self.style.validate()?;
        for child in &self.children {
            match child {
                Block::Heading { level, .. } if !(1..=5).contains(level) => return Err("Invalid container heading level".into()),
                Block::Paragraph(s) | Block::Heading { spans: s, anchor: None, .. } => {
                    if plain_text(s).trim().is_empty() || s.iter().any(|s| s.text.contains("[^") || s.text.contains(r"\ref{")) {
                        return Err("Container text must be nonempty and cannot contain page references or notes".into());
                    }
                }
                Block::Grid(grid) => {
                    grid.validate()?;
                    if grid.cells.iter().flatten().any(|s| s.text.contains("[^") || s.text.contains(r"\ref{")) {
                        return Err("Container grid cannot contain page references or notes".into());
                    }
                }
                Block::Frame(frame) => frame.validate(depth + 1)?,
                Block::Vector(vector) => vector.validate()?,
                _ => return Err("Container children must be text, unanchored headings, grids, containers or vectors".into()),
            }
        }
        Ok(())
    }
}

pub(crate) fn first_direction(block: &Block) -> Option<bool> {
    match block {
        Block::Paragraph(s) | Block::Heading { spans: s, .. } => super::first_strong_direction(s),
        Block::Frame(frame) => frame.children.iter().find_map(first_direction),
        Block::Grid(grid) => grid.cells.iter().find_map(|s| super::first_strong_direction(s)),
        _ => None,
    }
}

pub(crate) fn styled_spans(spans: &[RichSpan], style: &ObjectStyle) -> Vec<RichSpan> {
    spans.iter().map(|span| {
        let mut span = span.clone();
        if span.foreground.is_none() && span.link.is_none() { span.foreground = style.text_color; }
        span
    }).collect()
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PathCommand {
    Move(f32, f32),
    Line(f32, f32),
    Quad(f32, f32, f32, f32),
    Cubic(f32, f32, f32, f32, f32, f32),
    Close,
}

#[derive(Clone, Debug, PartialEq)]
pub struct VectorPath {
    pub commands: Vec<PathCommand>,
    pub fill: Option<[u8; 3]>,
    pub stroke: Option<[u8; 3]>,
    pub stroke_width: f32,
    pub opacity: f32,
}

impl VectorPath {
    pub(crate) fn validate(&self, width: f32, height: f32) -> Result<(), String> {
        if self.commands.is_empty() || self.commands.len() > MAX_SEGMENTS
            || (self.fill.is_none() && self.stroke.is_none())
            || !(0.0..=24.0).contains(&self.stroke_width)
            || (self.stroke_width > 0.0) != self.stroke.is_some()
            || !(0.0..=1.0).contains(&self.opacity) {
            return Err("Invalid vector path paint or segment limit".into());
        }
        let pad = self.stroke_width / 2.0;
        let inside = |x: f32, y: f32| (pad..=width-pad).contains(&x) && (pad..=height-pad).contains(&y);
        let mut open = false;
        let mut drawn = false;
        let mut contour = false;
        for cmd in &self.commands {
            let valid = match *cmd {
                PathCommand::Move(x,y) => {
                    if open && !contour { return Err("Empty vector contour".into()); }
                    open = true; contour = false; inside(x,y)
                }
                PathCommand::Line(x,y) => { contour = true; drawn = true; open && inside(x,y) }
                PathCommand::Quad(a,b,x,y) => { contour = true; drawn = true; open && inside(a,b) && inside(x,y) }
                PathCommand::Cubic(a,b,c,d,x,y) => { contour = true; drawn = true; open && inside(a,b) && inside(c,d) && inside(x,y) }
                PathCommand::Close => { let valid = open && contour; open = false; valid }
            };
            if !valid { return Err("Vector path must start with move; all coordinates and stroke must fit its viewport".into()); }
        }
        if !drawn || (open && !contour) { return Err("Vector path has no drawable geometry".into()); }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct VectorSpec {
    pub width: f32,
    pub height: f32,
    pub alt: String,
    pub paths: Vec<VectorPath>,
}

impl VectorSpec {
    pub(crate) fn validate(&self) -> Result<(), String> {
        if !(1.0..=1024.0).contains(&self.width) || !(1.0..=1024.0).contains(&self.height)
            || self.paths.is_empty() || self.paths.len() > MAX_PATHS
            || self.alt.trim().is_empty() || self.alt.len() > 512
            || self.alt.chars().any(|c| c.is_control() || c == '\u{fffe}' || c == '\u{ffff}') {
            return Err("Vector requires 1–1024pt dimensions, literal alt text, and 1–32 paths".into());
        }
        for path in &self.paths { path.validate(self.width, self.height)?; }
        Ok(())
    }

    pub(crate) fn scale_for(&self, width: f32) -> f32 { (width / self.width).min(1.0) }

    // Internal frame background; text is kept as independent searchable glyphs.
    pub(crate) fn background(width: f32, height: f32, style: &ObjectStyle) -> Option<Self> {
        if style.opacity == 0.0 || (style.fill.is_none() && style.border_color.is_none()) { return None; }
        let pad = style.border_width / 2.0;
        Some(Self { width, height, alt: String::new(), paths: vec![VectorPath {
            commands: rectangle(pad, pad, width - 2.0*pad, height - 2.0*pad),
            fill: style.fill, stroke: style.border_color, stroke_width: style.border_width, opacity: style.opacity,
        }] })
    }
}

pub(super) fn rectangle(x: f32, y: f32, w: f32, h: f32) -> Vec<PathCommand> {
    use PathCommand::*;
    vec![Move(x,y), Line(x+w,y), Line(x+w,y+h), Line(x,y+h), Close]
}

pub(super) fn ellipse(x: f32, y: f32, rx: f32, ry: f32) -> Vec<PathCommand> {
    use PathCommand::*;
    let k = 0.552_284_8;
    vec![Move(x+rx,y),
        Cubic(x+rx,y+k*ry,x+k*rx,y+ry,x,y+ry),
        Cubic(x-k*rx,y+ry,x-rx,y+k*ry,x-rx,y),
        Cubic(x-rx,y-k*ry,x-k*rx,y-ry,x,y-ry),
        Cubic(x+k*rx,y-ry,x+rx,y-k*ry,x+rx,y),Close]
}

// A deliberately small SVG path-data grammar, not an XML/CSS interpreter.
// Explicit absolute commands M/L/H/V/Q/C/Z; compact numbers and commas work.
// Repeated numeric groups repeat the active command (M becomes L).
pub(super) fn parse_svg_path(source: &str) -> Result<Vec<PathCommand>, String> {
    use PathCommand::*;
    if source.len() > 8192 || !source.is_ascii() { return Err("SVG path exceeds 8 KiB or contains non-ASCII syntax".into()); }
    let bytes = source.as_bytes();
    let mut i = 0;
    let mut tokens = Vec::new();
    while i < bytes.len() {
        let b = bytes[i];
        if b.is_ascii_whitespace() || b == b',' { i += 1; continue; }
        if b.is_ascii_alphabetic() { tokens.push(&source[i..i+1]); i+=1; }
        else {
            let start = i;
            if matches!(bytes[i], b'+' | b'-') { i+=1; }
            let mut digits = 0;
            while i < bytes.len() && bytes[i].is_ascii_digit() { i+=1; digits+=1; }
            if i < bytes.len() && bytes[i] == b'.' {
                i+=1;
                while i < bytes.len() && bytes[i].is_ascii_digit() { i+=1; digits+=1; }
            }
            if digits == 0 { return Err("Invalid SVG path number".into()); }
            if i < bytes.len() && matches!(bytes[i], b'e' | b'E') {
                i+=1;
                if i < bytes.len() && matches!(bytes[i], b'+' | b'-') { i+=1; }
                let exp = i;
                while i < bytes.len() && bytes[i].is_ascii_digit() { i+=1; }
                if exp == i { return Err("Invalid SVG exponent".into()); }
            }
            tokens.push(&source[start..i]);
        }
        if tokens.len() > MAX_SEGMENTS * 7 { return Err("SVG path has too many tokens".into()); }
    }
    let mut result = Vec::new();
    let mut i = 0;
    let mut active = "";
    let mut current = (0.0,0.0);
    while i < tokens.len() {
        if tokens[i].as_bytes()[0].is_ascii_alphabetic() { active = tokens[i]; i+=1; }
        let n = match active { "M"|"L"=>2,"H"|"V"=>1,"Q"=>4,"C"=>6,"Z"=>0,
            _=>return Err("Unsupported SVG path command; use absolute M L H V Q C Z".into()) };
        if i+n > tokens.len() { return Err("Incomplete SVG path command".into()); }
        let mut p = [0.0;6];
        for (j, token) in tokens[i..i+n].iter().enumerate() {
            p[j] = token.parse::<f32>().map_err(|_| "Invalid SVG coordinate")?;
            if !p[j].is_finite() { return Err("Nonfinite SVG coordinate".into()); }
        }
        i+=n;
        let cmd = match active {
            "M"=>{active="L";current=(p[0],p[1]);Move(p[0],p[1])},
            "L"=>{current=(p[0],p[1]);Line(p[0],p[1])},
            "H"=>{current.0=p[0];Line(current.0,current.1)},
            "V"=>{current.1=p[0];Line(current.0,current.1)},
            "Q"=>{current=(p[2],p[3]);Quad(p[0],p[1],p[2],p[3])},
            "C"=>{current=(p[4],p[5]);Cubic(p[0],p[1],p[2],p[3],p[4],p[5])},
            "Z"=>{active="";Close},
            _=>unreachable!(),
        };
        result.push(cmd);
        if result.len() > MAX_SEGMENTS { return Err("SVG path exceeds 128 segments".into()); }
    }
    Ok(result)
}


#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn svg_path_grammar_is_bounded_and_normalizes_coordinates() {
        let path=parse_svg_path("M5,10 L15 20 25 30 H35 V40 Q40 45 45 50 C50 55 60 65 70 75 Z").unwrap();
        assert_eq!(path,[PathCommand::Move(5.0,10.0),PathCommand::Line(15.0,20.0),
            PathCommand::Line(25.0,30.0),PathCommand::Line(35.0,30.0),PathCommand::Line(35.0,40.0),
            PathCommand::Quad(40.0,45.0,45.0,50.0),PathCommand::Cubic(50.0,55.0,60.0,65.0,70.0,75.0),PathCommand::Close]);
        assert!(parse_svg_path("M1e1 2.5L20.5 10Z").is_ok());
        for source in ["<svg/>","M1 NaN","M0","M0 0 A5 5 0 0 0 5 5","M1 1 z","M0 0 L1e999 2","M1 1 Z 2"] {
            assert!(parse_svg_path(source).is_err(),"{source}");
        }
        let long=format!("M1 1 {}", "L2 2 ".repeat(MAX_SEGMENTS));
        assert!(parse_svg_path(&long).is_err());
    }

    #[test]
    fn stroke_bounds_include_round_caps_and_joins() {
        let mut p=VectorPath{commands:vec![PathCommand::Move(1.0,1.0),PathCommand::Line(19.0,19.0)],
            fill:None,stroke:Some([20,30,40]),stroke_width:2.0,opacity:0.5};
        assert!(p.validate(20.0,20.0).is_ok());
        p.stroke_width=3.0;
        assert!(p.validate(20.0,20.0).is_err());
        p.stroke_width=2.0;
        p.commands=vec![PathCommand::Move(1.0,1.0),PathCommand::Close];
        assert!(p.validate(20.0,20.0).is_err());
    }
}


// SVG XML is a source format, not renderer input. All accepted markup is
// lowered to the same bounded path model. No XML is copied to an exporter.
const SVG_NS:&str="http://www.w3.org/2000/svg";

#[derive(Clone,Copy)]
struct SvgPaint {
    fill:Option<[u8;3]>,
    stroke:Option<[u8;3]>,
    width:f32,
}

fn svg_color(s:&str)->Result<Option<[u8;3]>,String>{
    if s=="none" {return Ok(None);}
    if s=="black"{return Ok(Some([0,0,0]));}
    if s=="white"{return Ok(Some([255,255,255]));}
    let hex=s.strip_prefix('#').ok_or("SVG paint must be none, black, white or a literal hex RGB color")?;
    if !hex.bytes().all(|b|b.is_ascii_hexdigit()){return Err("Invalid SVG hex color".into());}
    let hex=match hex.len(){
        3=>hex.chars().flat_map(|c|[c,c]).collect::<String>(),
        6=>hex.to_owned(),
        _=>return Err("SVG color requires 3 or 6 hex digits".into()),
    };
    let mut c=[0;3];
    for i in 0..3{c[i]=u8::from_str_radix(&hex[i*2..i*2+2],16).map_err(|_|"Invalid SVG color")?;}
    Ok(Some(c))
}

fn svg_number(s:&str)->Result<f32,String>{
    let n=s.trim().parse::<f32>().map_err(|_|"Expected unitless finite SVG number")?;
    if !(-4096.0..=4096.0).contains(&n){return Err("SVG number exceeds bounded range".into());}
    Ok(n)
}

fn svg_numbers(s:&str)->Result<Vec<f32>,String>{
    s.split(|c:char|c.is_ascii_whitespace()||c==',').filter(|s|!s.is_empty()).map(svg_number).collect()
}

fn svg_attr(node:roxmltree::Node<'_,'_>,name:&str,default:Option<f32>)->Result<f32,String>{
    match node.attribute(name){
        Some(s)=>svg_number(s),
        None=>default.ok_or_else(||format!("Missing SVG attribute {name}")),
    }
}

fn svg_attributes(node:roxmltree::Node<'_,'_>,specific:&[&str],group:bool)->Result<(),String>{
    for attr in node.attributes(){
        let name=attr.name();
        let common=matches!(name,"fill"|"stroke"|"stroke-width"|"stroke-linecap"|"stroke-linejoin");
        if attr.namespace().is_some() || !(common||specific.contains(&name)||(!group&&name=="opacity")){
            return Err(format!("Unsupported SVG attribute: {name}"));
        }
        // Native renderers have a common round cap/join contract.
        if matches!(name,"stroke-linecap"|"stroke-linejoin")&&attr.value()!="round"{
            return Err("Only round SVG stroke caps/joins are supported".into());
        }
    }
    Ok(())
}

fn svg_paint(node:roxmltree::Node<'_,'_>,mut paint:SvgPaint)->Result<SvgPaint,String>{
    if let Some(s)=node.attribute("fill"){paint.fill=svg_color(s)?;}
    if let Some(s)=node.attribute("stroke"){paint.stroke=svg_color(s)?;}
    if let Some(s)=node.attribute("stroke-width"){paint.width=svg_number(s)?;}
    if !(0.0..=24.0).contains(&paint.width){return Err("Invalid SVG stroke width".into());}
    Ok(paint)
}

fn svg_transform(commands:&mut [PathCommand],origin:(f32,f32),scale:f32,offset:(f32,f32)){
    use PathCommand::*;
    let tx=|x:f32|(x-origin.0)*scale+offset.0;
    let ty=|y:f32|(y-origin.1)*scale+offset.1;
    for cmd in commands{
        *cmd=match *cmd{
            Move(x,y)=>Move(tx(x),ty(y)),Line(x,y)=>Line(tx(x),ty(y)),
            Quad(a,b,x,y)=>Quad(tx(a),ty(b),tx(x),ty(y)),
            Cubic(a,b,c,d,x,y)=>Cubic(tx(a),ty(b),tx(c),ty(d),tx(x),ty(y)),Close=>Close,
        };
    }
}

fn svg_children(node:roxmltree::Node<'_,'_>,paint:SvgPaint,paths:&mut Vec<VectorPath>,depth:usize)->Result<(),String>{
    if depth>=MAX_DEPTH{return Err("SVG group depth exceeded".into());}
    for child in node.children(){
        if child.is_comment() || (child.is_text()&&child.text().unwrap_or("").trim().is_empty()){continue;}
        if !child.is_element()||child.tag_name().namespace()!=Some(SVG_NS){return Err("Unsupported SVG node or namespace".into());}
        let kind=child.tag_name().name();
        if matches!(kind,"title"|"desc"){
            if child.attributes().len()!=0 || child.children().any(|n|!n.is_text()){
                return Err("SVG title/desc must be plain text".into());
            }
            continue; // the block's explicit alt is authoritative
        }
        if kind=="g"{
            svg_attributes(child,&[],true)?;
            svg_children(child,svg_paint(child,paint)?,paths,depth+1)?;
            continue;
        }
        if child.children().any(|n|!n.is_comment()&&!(n.is_text()&&n.text().unwrap_or("").trim().is_empty())){
            return Err("SVG shape cannot contain child markup".into());
        }
        let specific:&[&str]=match kind{
            "rect"=>&["x","y","width","height"],
            "circle"=>&["cx","cy","r"],
            "ellipse"=>&["cx","cy","rx","ry"],
            "line"=>&["x1","y1","x2","y2"],
            "polygon"|"polyline"=>&["points"],
            "path"=>&["d"],
            _=>return Err(format!("Unsupported SVG element: {kind}")),
        };
        svg_attributes(child,specific,false)?;
        let p=svg_paint(child,paint)?;
        let opacity=svg_attr(child,"opacity",Some(1.0))?;
        let n=|key,default|svg_attr(child,key,default);
        let commands=match kind{
            "rect"=>{
                let (x,y,w,h)=(n("x",Some(0.0))?,n("y",Some(0.0))?,n("width",None)?,n("height",None)?);
                if w<=0.0||h<=0.0{return Err("Invalid SVG rectangle".into());}
                rectangle(x,y,w,h)
            }
            "circle"|"ellipse"=>{
                let (x,y)=(n("cx",Some(0.0))?,n("cy",Some(0.0))?);
                let (rx,ry)=if kind=="circle"{let r=n("r",None)?;(r,r)}else{(n("rx",None)?,n("ry",None)?)};
                if rx<=0.0||ry<=0.0{return Err("Invalid SVG ellipse".into());}
                ellipse(x,y,rx,ry)
            }
            "line"=>{
                let (x1,y1,x2,y2)=(n("x1",Some(0.0))?,n("y1",Some(0.0))?,n("x2",Some(0.0))?,n("y2",Some(0.0))?);
                if p.stroke.is_none()||(x1==x2&&y1==y2){return Err("SVG line requires a visible stroke and distinct endpoints".into());}
                vec![PathCommand::Move(x1,y1),PathCommand::Line(x2,y2)]
            }
            "polygon"|"polyline"=>{
                let values=svg_numbers(child.attribute("points").ok_or("Missing SVG points")?)?;
                if values.len()%2!=0||values.len()<if kind=="polygon"{6}else{4}||values.len()>128{return Err("Invalid SVG points".into());}
                let mut commands=Vec::new();
                for point in values.chunks_exact(2){commands.push(if commands.is_empty(){PathCommand::Move(point[0],point[1])}else{PathCommand::Line(point[0],point[1])});}
                if kind=="polygon"{commands.push(PathCommand::Close);}
                commands
            }
            "path"=>parse_svg_path(child.attribute("d").ok_or("Missing SVG path data")?)?,
            _=>unreachable!(),
        };
        let fill=if kind=="line"{None}else{p.fill};
        if fill.is_none()&&p.stroke.is_none(){return Err("SVG shape must have paint".into());}
        if p.stroke.is_some()&&p.width<=0.0{return Err("SVG stroke must have positive width".into());}
        paths.push(VectorPath{commands,fill,stroke:p.stroke,stroke_width:if p.stroke.is_some(){p.width}else{0.0},opacity});
        if paths.len()>MAX_PATHS{return Err("SVG path count exceeded".into());}
    }
    Ok(())
}

pub(super) fn parse_svg_xml(source:&str,width:f32,height:f32,alt:String)->Result<VectorSpec,String>{
    if source.len()>8192||source.contains("<!DOCTYPE"){return Err("SVG XML exceeds 8 KiB or contains a DTD".into());}
    if !(1.0..=1024.0).contains(&width)||!(1.0..=1024.0).contains(&height){return Err("Invalid SVG viewport dimensions".into());}
    let options=roxmltree::ParsingOptions{allow_dtd:false,nodes_limit:256,..Default::default()};
    let doc=roxmltree::Document::parse_with_options(source,options).map_err(|e|format!("Invalid SVG XML: {e}"))?;
    if doc.descendants().any(|n|n.is_pi()){return Err("SVG processing instructions are forbidden".into());}
    let root=doc.root_element();
    if root.tag_name().name()!="svg"||root.tag_name().namespace()!=Some(SVG_NS){return Err("SVG XML requires a namespaced svg root".into());}
    svg_attributes(root,&["viewBox","width","height"],true)?;
    let view=svg_numbers(root.attribute("viewBox").ok_or("SVG XML requires viewBox")?)?;
    if view.len()!=4||view[2]<1.0||view[3]<1.0{return Err("Invalid SVG viewBox".into());}
    // Explicit block dimensions are authoritative. Root width/height may
    // be unitless or px/pt, but are not evaluated as CSS.
    for name in ["width","height"]{
        if let Some(s)=root.attribute(name){
            let s=s.strip_suffix("px").or_else(||s.strip_suffix("pt")).unwrap_or(s);
            if svg_number(s)?<=0.0{return Err("Invalid SVG root dimension".into());}
        }
    }
    let scale=(width/view[2]).min(height/view[3]);
    let offset=((width-view[2]*scale)/2.0,(height-view[3]*scale)/2.0);
    let mut paths=Vec::new();
    let paint=svg_paint(root,SvgPaint{fill:Some([0,0,0]),stroke:None,width:1.0})?;
    svg_children(root,paint,&mut paths,0)?;
    for p in &mut paths{
        // Reject geometry outside its original viewBox, even if letterboxing
        // would hide it. Never silently crop an unsupported graphic.
        let mut local=p.clone();
        svg_transform(&mut local.commands,(view[0],view[1]),1.0,(0.0,0.0));
        local.validate(view[2],view[3])?;
        svg_transform(&mut p.commands,(view[0],view[1]),scale,offset);
        p.stroke_width*=scale;
    }
    let spec=VectorSpec{width,height,alt,paths};
    spec.validate()?;
    Ok(spec)
}

#[cfg(test)]
mod svg_xml_tests {
    use super::*;

    #[test]
    fn xml_is_lowered_to_validated_paths_and_scaled_viewbox(){
        let source=r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="10 20 40 20" width="40px" height="20px"><g fill="#0A8" stroke="none"><rect x="10" y="20" width="40" height="20"/><path d="M20 25L40 25L30 35Z" fill="#fff"/></g></svg>"##;
        let vector=parse_svg_xml(source,80.0,40.0,"Seal".into()).unwrap();
        assert_eq!(vector.paths.len(),2);
        assert_eq!(vector.paths[0].fill,Some([0,170,136]));
        assert_eq!(vector.paths[0].commands[0],PathCommand::Move(0.0,0.0));
        assert_eq!(vector.paths[1].commands[0],PathCommand::Move(20.0,10.0));
    }

    #[test]
    fn svg_xml_rejects_active_or_unsupported_content(){
        for element in [
            "<script>alert(1)</script>","<foreignObject/>","<image href='https://example.invalid/x'/>",
            "<path d='M1 1L8 8' onclick='alert(1)'/>","<rect width='5' height='5' style='fill:red'/>",
            "<rect width='5' height='5' fill='url(#x)'/>","<g transform='rotate(3)'/>",
            "<path d='M1 1 L99 99'/>","<use href='#x'/>","<path d='M1 1L8 8' stroke='red'/>",
        ]{
            let source=format!("<svg xmlns='{SVG_NS}' viewBox='0 0 10 10'>{element}</svg>");
            assert!(parse_svg_xml(&source,10.0,10.0,"Icon".into()).is_err(),"{element}");
        }
        assert!(parse_svg_xml("<!DOCTYPE svg [<!ENTITY x SYSTEM 'file:///etc/passwd'>]><svg/>",10.0,10.0,"X".into()).is_err());
    }
}

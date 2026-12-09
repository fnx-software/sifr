//! Native primitive catalog and typed style cascade shared by all exporters.
//! Semantic behavior is not replaceable by arbitrary markup or scripts.
use std::collections::BTreeMap;
use serde::{Deserialize, Serialize};
use crate::parser::RichSpan;
mod heading1;
mod heading2;
mod heading3;
mod heading4;
mod heading5;
mod heading6;
mod paragraph;
mod bold;
mod italic;
mod strikethrough;
mod inline_code;
mod link;
mod quotation;
mod table;
mod callout;
mod list;
mod horizontal_rule;
mod code_block;
mod grid;
mod image;
mod caption;
mod circle;
mod float;
mod frame;
mod vector;
mod stat_block;
mod positioned;
mod side_note;
mod accordion;
mod tabs;
mod bar_chart;
mod toc;
mod index;
mod page_break;
mod full_bleed;
mod note;
mod notes;
mod component;
mod plugin_block;

#[derive(Clone, Copy, Debug, Serialize)]
pub struct HeadingDefaults {
    pub size_delta: f32,
    pub height_delta: f32,
    pub accent: bool,
    pub space_after: f32,
    pub rule: f32,
}

#[derive(Clone, Copy, Debug, Serialize)]
pub struct Definition {
    pub id: &'static str,
    pub kind: &'static str,
    pub properties: &'static [&'static str],
    pub formats: &'static [&'static str],
    pub customization: &'static str,
    #[serde(skip)]
    pub(crate) selector: Option<&'static str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub heading: Option<HeadingDefaults>,
}

pub const CATALOG: &[Definition] = &[
    heading1::DEFINITION,
    heading2::DEFINITION,
    heading3::DEFINITION,
    heading4::DEFINITION,
    heading5::DEFINITION,
    heading6::DEFINITION,
    paragraph::DEFINITION,
    bold::DEFINITION,
    italic::DEFINITION,
    strikethrough::DEFINITION,
    inline_code::DEFINITION,
    link::DEFINITION,
    quotation::DEFINITION,
    table::DEFINITION,
    callout::DEFINITION,
    list::DEFINITION,
    horizontal_rule::DEFINITION,
    code_block::DEFINITION,
    grid::DEFINITION,
    image::DEFINITION,
    caption::DEFINITION,
    circle::DEFINITION,
    float::DEFINITION,
    frame::DEFINITION,
    vector::DEFINITION,
    stat_block::DEFINITION,
    positioned::DEFINITION,
    side_note::DEFINITION,
    accordion::DEFINITION,
    tabs::DEFINITION,
    bar_chart::DEFINITION,
    toc::DEFINITION,
    index::DEFINITION,
    page_break::DEFINITION,
    full_bleed::DEFINITION,
    note::DEFINITION,
    notes::DEFINITION,
    component::DEFINITION,
    plugin_block::DEFINITION,
];

pub fn definition(id: &str) -> Option<&'static Definition> {
    CATALOG.iter().find(|definition| definition.id == id)
}

pub fn heading_id(level: u8) -> &'static str {
    match level { 1=>"heading1",2=>"heading2",3=>"heading3",4=>"heading4",5=>"heading5",_=>"heading6" }
}

pub fn heading_defaults(level: u8) -> HeadingDefaults {
    definition(heading_id(level)).and_then(|d| d.heading).expect("built-in heading definition")
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct StyleOverride {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub font_size: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub line_height: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub color: Option<[u8;3]>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub background: Option<[u8;3]>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub border_color: Option<[u8;3]>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub border_width: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub padding: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub space_after: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub width: Option<f32>,
}

macro_rules! fields {
    ($m:ident) => { $m!(font_size,line_height,color,background,border_color,border_width,padding,space_after,width); };
}

impl StyleOverride {
    pub fn validate(&self, id: &str) -> Result<(),String> {
        let d=definition(id).ok_or_else(||format!("Unknown primitive: {id}"))?;
        macro_rules! allowed { ($($field:ident),*) => { $(if self.$field.is_some()&&!d.properties.contains(&stringify!($field)) {
            return Err(format!("Primitive {id} does not support {}",stringify!($field)));
        })* }; }
        fields!(allowed);
        for (name,value,min,max) in [
            ("font_size",self.font_size,3.0,144.0),("line_height",self.line_height,3.0,216.0),
            ("border_width",self.border_width,0.0,12.0),("padding",self.padding,0.0,72.0),
            ("space_after",self.space_after,0.0,144.0),("width",self.width,1.0,1440.0)
        ] {
            if value.is_some_and(|v| !(min..=max).contains(&v)) {
                return Err(format!("Primitive {id} {name} must be finite and in {min}..={max}"));
            }
        }
        if id=="list" && self.padding.is_some_and(|v|v<4.0){return Err("List padding must leave room for its marker (at least 4pt)".into());}
        if self.font_size.zip(self.line_height).is_some_and(|(size,height)|height<size) {
            return Err(format!("Primitive {id} line_height must be >= font_size"));
        }
        Ok(())
    }

    fn overlay(&mut self, other: Self) {
        macro_rules! merge { ($($field:ident),*) => { $(if other.$field.is_some() { self.$field=other.$field; })* }; }
        fields!(merge);
    }

    pub fn metrics(self, size:f32, height:f32)->(f32,f32) {
        let size=self.font_size.unwrap_or(size);
        (size,self.line_height.unwrap_or(height).max(size))
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct PrimitiveStyles(pub BTreeMap<String,StyleOverride>);

impl PrimitiveStyles {
    pub fn get(&self,id:&str)->StyleOverride { self.0.get(id).copied().unwrap_or_default() }
    pub fn validate(&self)->Result<(),String>{
        if self.0.len()>CATALOG.len(){return Err("Too many primitive overrides".into());}
        for (id,style) in &self.0 { style.validate(id)?; }
        Ok(())
    }
    /// Transactional property-level merge; only explicitly set values replace defaults.
    pub fn overlay(&mut self,other:&Self)->Result<(),String>{
        other.validate()?;
        let mut merged=self.clone();
        for (id,style) in &other.0 { merged.0.entry(id.clone()).or_default().overlay(*style); }
        merged.validate()?;
        *self=merged;
        Ok(())
    }

    /// Style an authored span before adding generated emphasis (heading/table header).
    pub(crate) fn automatic_bold(&self,span:&RichSpan,ink:[u8;3])->RichSpan {
        let mut result=span.clone();
        if !span.bold && !self.0.is_empty() {
            result.foreground=self.inline_color(span).or(Some(ink));
        }
        result.bold=true;
        result
    }

    pub fn inline_color(&self,span:&RichSpan)->Option<[u8;3]> {
        if span.foreground.is_some() { return span.foreground; }
        if self.0.is_empty(){return None;}
        for (active,id) in [(span.link.is_some(),"link"),(span.code,"inline_code"),
            (span.strikethrough,"strikethrough"),(span.bold,"bold"),(span.italic,"italic")] {
            if active { if let Some(c)=self.get(id).color {return Some(c);} }
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn independent_catalog_and_validated_property_merge(){
        let ids:std::collections::BTreeSet<_>=CATALOG.iter().map(|d|d.id).collect();
        assert_eq!(ids.len(),CATALOG.len());
        for level in 1..=6 {assert!(definition(heading_id(level)).unwrap().heading.is_some());}
        let mut base:PrimitiveStyles=toml::from_str("[heading1]\ncolor=[1,2,3]\nfont_size=20\n").unwrap();
        let layer=toml::from_str("[heading1]\nfont_size=24\n").unwrap();
        base.overlay(&layer).unwrap();
        assert_eq!(base.get("heading1").color,Some([1,2,3]));
        assert_eq!(base.get("heading1").font_size,Some(24.0));
        let old=base.clone();
        let invalid=toml::from_str("[heading1]\nfont_size=25\n[bold]\npadding=8\n").unwrap();
        assert!(base.overlay(&invalid).is_err());
        assert_eq!(base,old);
        let unknown:PrimitiveStyles=toml::from_str("[not_a_primitive]\ncolor=[1,2,3]\n").unwrap();
        assert!(unknown.validate().is_err());
    }
}

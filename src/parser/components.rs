//! Deliberately bounded declarative components: TOML definitions expand to
//! the existing Grid AST. Values are literal rich-span text, never executable
//! Markdown or recursive directives. No arbitrary scripting or Handlebars engine.
use serde::Deserialize;
use std::collections::{HashMap, HashSet};
use super::{Block, GridSpec, RichSpan, parse_inline_spans};
use super::design::{FrameSpec, ObjectStyle, Styles};
use super::schema::{self, ComponentKind, ComponentMetadata, FieldDefinition, Fields};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct ComponentDefinition {
    #[serde(default = "one_column")]
    columns: u8,
    #[serde(default = "default_gap")]
    gap: f32,
    cells: Vec<String>,
    #[serde(default)]
    defaults: HashMap<String, String>,
    fields: Option<Fields>,
    object_style: Option<String>,
    title: Option<String>,
    description: Option<String>,
    version: Option<String>,
}

fn one_column() -> u8 { 1 }
fn default_gap() -> f32 { 12.0 }

pub(super) fn valid_name(s: &str) -> bool {
    let mut chars = s.bytes();
    s.len() <= 64 && chars.next().is_some_and(|b| b.is_ascii_alphabetic())
        && chars.all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

/// Read interpolation tokens from a template span; values never become new
/// directives or rich markup. The visitor is used for both validation and expansion.
fn substitute(text: &str, mut value: impl FnMut(&str) -> Result<String, String>) -> Result<String, String> {
    let mut result = String::new();
    let mut rest = text;
    while let Some(index) = rest.find("{{") {
        result.push_str(&rest[..index]);
        let suffix = &rest[index + 2..];
        let close = suffix.find("}}").ok_or("Unclosed component parameter")?;
        let key = suffix[..close].trim();
        if !valid_name(key) { return Err(format!("Invalid component parameter: {key}")); }
        result.push_str(&value(key)?);
        if result.len() > 65_536 { return Err("Component text exceeds 64 KiB".into()); }
        rest = &suffix[close + 2..];
    }
    result.push_str(rest);
    if result.len() > 65_536 { return Err("Component text exceeds 64 KiB".into()); }
    Ok(result)
}

impl ComponentDefinition {
    fn parameters(&self) -> Result<HashSet<String>, String> {
        let mut keys = HashSet::new();
        for cell in &self.cells {
            for span in parse_inline_spans(cell) {
                if span.link.as_deref().is_some_and(|url| url.contains("{{")) {
                    return Err("Component parameters cannot interpolate link destinations".into());
                }
                substitute(&span.text, |key| {
                    keys.insert(key.to_owned());
                    Ok(String::new())
                })?;
            }
        }
        Ok(keys)
    }

    pub(super) fn validate(&self, name: &str) -> Result<(), String> {
        if !valid_name(name) || !(1..=4).contains(&self.columns)
            || !self.gap.is_finite() || self.gap < 0.0
            || self.cells.is_empty() || self.cells.len() > 64
            || self.cells.iter().any(|cell| cell.trim().is_empty() || cell.len() > 2048)
            || self.defaults.values().any(|value| value.len() > 2048 || value.chars().any(char::is_control))
        {
            return Err(format!("Invalid component definition: {name}"));
        }
        self.metadata(name)?;
        if self.object_style.as_deref().is_some_and(|name| !valid_name(name)) { return Err("Invalid object style name".into()); }
        Ok(())
    }

    pub(super) fn metadata(&self, name: &str) -> Result<ComponentMetadata, String> {
        let keys = self.parameters()?;
        schema::validate_metadata(self.title.as_deref(), self.description.as_deref(), self.version.as_deref())?;
        let fields = if let Some(fields) = &self.fields {
            if !self.defaults.is_empty() || keys.len() != fields.len()
                || keys.iter().any(|key| !fields.contains_key(key)) {
                return Err(format!("Component {name} fields must match placeholders exactly; do not mix fields and defaults"));
            }
            schema::validate_fields(name, fields)?;
            fields.clone()
        } else {
            if self.defaults.keys().any(|key| !keys.contains(key)) {
                return Err(format!("Unknown default parameter in component {name}"));
            }
            // Legacy declarative definitions retain their original limits.
            keys.into_iter().map(|key| {
                let field = FieldDefinition::legacy(self.defaults.get(&key).cloned());
                (key, field)
            }).collect()
        };
        Ok(ComponentMetadata {
            name: name.to_owned(), kind: ComponentKind::Declarative, api: 1,
            title: self.title.clone(), description: self.description.clone(), version: self.version.clone(), fields,
        })
    }

    pub(super) fn expand(&self, name: &str, params: &HashMap<String, String>, styles: &Styles) -> Result<Block, String> {
        self.validate(name)?;
        let fields = self.metadata(name)?.fields;
        let values = schema::bind_fields(name, &fields, params)?;
        let mut cells = Vec::with_capacity(self.cells.len());
        for cell in &self.cells {
            let spans = parse_inline_spans(cell).into_iter().map(|mut span: RichSpan| {
                span.text = substitute(&span.text, |key| {
                    values.get(key).map(|value| value.literal())
                        .ok_or_else(|| format!("Missing parameter {key} for component {name}"))
                })?;
                Ok(span)
            }).collect::<Result<Vec<_>, String>>()?;
            cells.push(spans);
        }
        let grid = GridSpec { columns: self.columns, gap: self.gap, cells };
        grid.validate()?;
        if let Some(name) = &self.object_style {
            let style = styles.get(name).ok_or_else(|| format!("Unknown object style: {name}"))?;
            let children = grid.cells.into_iter().map(|spans| Block::Frame(FrameSpec {
                style: style.clone(), columns: 1, children: vec![Block::Paragraph(spans)],
            })).collect();
            Ok(Block::Frame(FrameSpec { style: ObjectStyle::transparent(grid.gap), columns: grid.columns, children }))
        } else { Ok(Block::Grid(grid)) }
    }
}

// Invocation settings support quoted values containing commas, without escape
// processing. A doubled quote is not interpreted as an escape.
fn parse_params(raw: &str) -> Result<HashMap<String, String>, String> {
    let mut out = HashMap::new();
    let mut rest = raw.trim();
    while !rest.is_empty() {
        let (key, tail) = rest.split_once('=').ok_or("Expected component parameter key=value")?;
        let key = key.trim();
        if !valid_name(key) { return Err(format!("Invalid component parameter: {key}")); }
        let tail = tail.trim_start();
        let (value, tail) = if let Some(quoted) = tail.strip_prefix('"') {
            let end = quoted.find('"').ok_or("Unclosed quoted component parameter")?;
            (&quoted[..end], quoted[end+1..].trim_start())
        } else {
            let end = tail.find(',').unwrap_or(tail.len());
            (tail[..end].trim_end(), &tail[end..])
        };
        if value.is_empty() || value.len() > 2048 || value.chars().any(char::is_control)
            || out.insert(key.to_owned(), value.to_owned()).is_some() {
            return Err(format!("Invalid or duplicate component parameter: {key}"));
        }
        if tail.is_empty() { break; }
        rest = tail.strip_prefix(',').ok_or("Expected comma between component parameters")?.trim_start();
        if rest.is_empty() { return Err("Trailing component parameter comma".into()); }
    }
    Ok(out)
}

pub(super) fn parse_invocation(line: &str) -> Result<Block, String> {
    let rest = line.strip_prefix("@component[").ok_or("Invalid component directive")?;
    let (name, raw) = rest.split_once("]{").ok_or("Expected @component[name]{key=value}")?;
    let raw = raw.strip_suffix('}').ok_or("Unclosed component invocation")?;
    if !valid_name(name) || raw.len() > 65_536 {
        return Err("Invalid component name or parameters".into());
    }
    Ok(Block::Component { name: name.to_owned(), params: parse_params(raw)? })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn quoted_component_arguments_can_contain_commas() {
        let params = parse_params(r#"name="Dragon, ancient", hp=256"#).unwrap();
        assert_eq!(params["name"], "Dragon, ancient");
        assert_eq!(params["hp"], "256");
        assert!(parse_params("hp=1,hp=2").is_err());
        assert!(parse_params(r#"name="unclosed"#).is_err());
    }
}

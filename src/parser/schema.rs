//! Shared, bounded component input schema and script-free inspector metadata.
use std::collections::{BTreeMap, HashMap, HashSet};
use serde::{Deserialize, Serialize};
use toml::Value;
use super::components::valid_name;

pub const MAX_FIELDS: usize = 32;
const MAX_TEXT: usize = 2048;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum FieldKind {
    String,
    Integer,
    Number,
    Boolean,
    Enum,
}

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct FieldDefinition {
    #[serde(rename = "type")]
    pub kind: FieldKind,
    pub label: Option<String>,
    pub description: Option<String>,
    pub required: Option<bool>,
    pub default: Option<Value>,
    pub min: Option<Value>,
    pub max: Option<Value>,
    pub min_length: Option<usize>,
    pub max_length: Option<usize>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub choices: Vec<String>,
}

pub type Fields = BTreeMap<String, FieldDefinition>;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ComponentKind {
    Declarative,
    Programmable,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct ComponentMetadata {
    pub name: String,
    pub kind: ComponentKind,
    pub api: u32,
    pub title: Option<String>,
    pub description: Option<String>,
    pub version: Option<String>,
    pub fields: Fields,
}

#[derive(Clone, Debug, PartialEq)]
pub(super) enum InputValue {
    String(String),
    Integer(i64),
    Number(f64),
    Boolean(bool),
    Missing,
}

impl InputValue {
    pub(super) fn literal(&self) -> String {
        match self {
            Self::String(value) => value.clone(),
            Self::Integer(value) => value.to_string(),
            Self::Number(value) => value.to_string(),
            Self::Boolean(value) => value.to_string(),
            Self::Missing => String::new(),
        }
    }
}

fn bounded_text(value: &str, max: usize) -> bool {
    !value.trim().is_empty() && value.len() <= max && !value.chars().any(char::is_control)
}

pub(super) fn validate_metadata(
    title: Option<&str>, description: Option<&str>, version: Option<&str>,
) -> Result<(), String> {
    for (value, limit, label) in [
        (title, 256, "title"), (description, MAX_TEXT, "description"), (version, 64, "version"),
    ] {
        if value.is_some_and(|value| !bounded_text(value, limit)) {
            return Err(format!("Invalid component {label}"));
        }
    }
    Ok(())
}

fn number(value: &Value) -> Option<f64> {
    value.as_float().or_else(|| value.as_integer().map(|n| n as f64))
        .filter(|n| n.is_finite())
}

impl FieldDefinition {
    pub(super) fn legacy(default: Option<String>) -> Self {
        Self {
            kind: FieldKind::String, label: None, description: None, required: None,
            default: default.map(Value::String), min: None, max: None,
            min_length: None, max_length: None, choices: Vec::new(),
        }
    }

    /// A default makes the field optional unless explicitly required.
    pub fn is_required(&self) -> bool {
        self.required.unwrap_or(self.default.is_none())
    }

    fn validate(&self) -> Result<(), String> {
        validate_metadata(self.label.as_deref(), self.description.as_deref(), None)?;
        if self.required == Some(true) && self.default.is_some() {
            return Err("A required field cannot also specify a default".into());
        }
        match self.kind {
            FieldKind::Integer => {
                let min = self.min.as_ref().map(|v| v.as_integer().ok_or("min must be an integer")).transpose()?;
                let max = self.max.as_ref().map(|v| v.as_integer().ok_or("max must be an integer")).transpose()?;
                if matches!((min, max), (Some(min), Some(max)) if min > max) {
                    return Err("min must not exceed max".into());
                }
            }
            FieldKind::Number => {
                let min = self.min.as_ref().map(|v| number(v).ok_or("min must be a finite number")).transpose()?;
                let max = self.max.as_ref().map(|v| number(v).ok_or("max must be a finite number")).transpose()?;
                if matches!((min, max), (Some(min), Some(max)) if min > max) {
                    return Err("min must not exceed max".into());
                }
            }
            _ if self.min.is_some() || self.max.is_some() => {
                return Err("min/max are only valid for numeric fields".into());
            }
            _ => {}
        }
        if self.kind == FieldKind::String {
            if self.max_length.unwrap_or(MAX_TEXT) > MAX_TEXT
                || self.min_length.unwrap_or(0) > self.max_length.unwrap_or(MAX_TEXT) {
                return Err("Invalid string byte-length bounds".into());
            }
        } else if self.min_length.is_some() || self.max_length.is_some() {
            return Err("min_length/max_length require a string field".into());
        }
        if self.kind == FieldKind::Enum {
            let unique: HashSet<_> = self.choices.iter().collect();
            if self.choices.is_empty() || self.choices.len() > 64 || unique.len() != self.choices.len()
                || self.choices.iter().any(|s| !bounded_text(s, MAX_TEXT)) {
                return Err("Enum requires 1–64 distinct nonempty literal choices".into());
            }
        } else if !self.choices.is_empty() {
            return Err("choices require an enum field".into());
        }
        if let Some(default) = &self.default {
            self.from_default(default)?;
        }
        Ok(())
    }

    fn from_default(&self, default: &Value) -> Result<InputValue, String> {
        let value = match self.kind {
            FieldKind::String | FieldKind::Enum => InputValue::String(
                default.as_str().ok_or("default must be a string")?.to_owned()
            ),
            FieldKind::Integer => InputValue::Integer(default.as_integer().ok_or("default must be an integer")?),
            FieldKind::Number => InputValue::Number(number(default).ok_or("default must be a finite number")?),
            FieldKind::Boolean => InputValue::Boolean(default.as_bool().ok_or("default must be a boolean")?),
        };
        self.check_value(value)
    }

    fn from_literal(&self, literal: &str) -> Result<InputValue, String> {
        let value = match self.kind {
            FieldKind::String | FieldKind::Enum => InputValue::String(literal.to_owned()),
            FieldKind::Integer => InputValue::Integer(literal.parse().map_err(|_| "expected integer")?),
            FieldKind::Number => InputValue::Number(literal.parse().map_err(|_| "expected finite number")?),
            FieldKind::Boolean => InputValue::Boolean(literal.parse().map_err(|_| "expected true or false")?),
        };
        self.check_value(value)
    }

    fn check_value(&self, value: InputValue) -> Result<InputValue, String> {
        match &value {
            InputValue::String(s) => {
                if s.len() > MAX_TEXT || s.chars().any(char::is_control) {
                    return Err("string exceeds literal text bounds".into());
                }
                if self.kind == FieldKind::Enum && !self.choices.contains(s) {
                    return Err("value is not an allowed choice".into());
                }
                if s.len() < self.min_length.unwrap_or(0) || s.len() > self.max_length.unwrap_or(MAX_TEXT) {
                    return Err("string outside byte-length bounds".into());
                }
            }
            InputValue::Integer(n) => {
                if self.min.as_ref().and_then(Value::as_integer).is_some_and(|min| *n < min)
                    || self.max.as_ref().and_then(Value::as_integer).is_some_and(|max| *n > max) {
                    return Err("integer outside allowed range".into());
                }
            }
            InputValue::Number(n) => {
                if !n.is_finite() || self.min.as_ref().and_then(number).is_some_and(|min| *n < min)
                    || self.max.as_ref().and_then(number).is_some_and(|max| *n > max) {
                    return Err("number outside allowed finite range".into());
                }
            }
            _ => {}
        }
        Ok(value)
    }
}

pub(super) fn validate_fields(name: &str, fields: &Fields) -> Result<(), String> {
    if fields.len() > MAX_FIELDS {
        return Err(format!("Component {name} exceeds {MAX_FIELDS} fields"));
    }
    for (key, field) in fields {
        if !valid_name(key) {
            return Err(format!("Invalid field name {key} in component {name}"));
        }
        field.validate().map_err(|e| format!("Component {name}, field {key}: {e}"))?;
    }
    Ok(())
}

/// BTreeMap keeps validation, metadata, and interpreter argument ordering stable.
pub(super) fn bind_fields(name: &str, fields: &Fields, params: &HashMap<String, String>)
    -> Result<BTreeMap<String, InputValue>, String> {
    if let Some(key) = params.keys().filter(|key| !fields.contains_key(*key)).min() {
        return Err(format!("Unknown parameter {key} for component {name}"));
    }
    fields.iter().map(|(key, field)| {
        let value = if let Some(raw) = params.get(key) {
            field.from_literal(raw)
        } else if let Some(default) = &field.default {
            field.from_default(default)
        } else if field.is_required() {
            Err("missing required parameter".into())
        } else {
            Ok(InputValue::Missing)
        };
        value.map(|value| (key.clone(), value)).map_err(|e| format!("Component {name}, field {key}: {e}"))
    }).collect()
}

//! Declarative interactive blocks with readable fallbacks in paged exports.
use super::{Block, RichSpan, parse_inline_spans, plain_text};
use super::layout_directives::settings;

#[derive(Clone, Debug, PartialEq)]
pub struct AccordionSpec {
    pub title: String,
    pub spans: Vec<RichSpan>,
    pub open: bool,
}

impl AccordionSpec {
    pub(crate) fn validate(&self) -> Result<(), String> {
        if self.title.trim().is_empty() || self.title.len() > 256
            || self.title.chars().any(char::is_control)
            || plain_text(&self.spans).trim().is_empty() || plain_text(&self.spans).len() > 8192 {
            return Err("Accordion requires a title (max 256 bytes) and content (max 8192 bytes)".into());
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BarDatum {
    pub label: String,
    pub value: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BarChart {
    pub title: String,
    pub unit: String,
    pub rows: Vec<BarDatum>,
}

impl BarChart {
    pub(crate) fn validate(&self) -> Result<(), String> {
        if self.title.trim().is_empty() || self.title.len() > 256 || self.unit.len() > 32
            || self.title.chars().chain(self.unit.chars()).any(char::is_control)
            || self.rows.is_empty() || self.rows.len() > 64
            || self.rows.iter().any(|row| row.label.trim().is_empty() || row.label.len() > 256
                || row.label.chars().any(char::is_control) || row.value > 1_000_000_000) {
            return Err("Chart requires 1–64 labeled values between 0 and 1,000,000,000".into());
        }
        Ok(())
    }

    pub fn maximum(&self) -> u32 {
        self.rows.iter().map(|row| row.value).max().unwrap_or(0).max(1)
    }

    pub fn displayed_value(&self, value: u32) -> String {
        if self.unit.is_empty() { value.to_string() }
        else { format!("{value} {}", self.unit) }
    }
}

pub(super) fn parse_accordion(raw: &str) -> Result<Block, String> {
    let mut spec = AccordionSpec { title: String::new(), spans: Vec::new(), open: false };
    for (key, value) in settings(raw)? {
        match key {
            "title" => spec.title = value.to_owned(),
            "text" => spec.spans = parse_inline_spans(value),
            "open" => spec.open = value.parse().map_err(|_| "Accordion open must be true or false")?,
            _ => return Err(format!("Unknown accordion setting: {key}")),
        }
    }
    spec.validate()?;
    Ok(Block::Accordion(spec))
}

pub(super) fn parse_chart(raw: &str, lines: &[&str], index: &mut usize) -> Result<Block, String> {
    let mut chart = BarChart { title: String::new(), unit: String::new(), rows: Vec::new() };
    for (key, value) in settings(raw)? {
        match key {
            "title" => chart.title = value.to_owned(),
            "unit" => chart.unit = value.to_owned(),
            _ => return Err(format!("Unknown chart setting: {key}")),
        }
    }
    *index += 1;
    while *index < lines.len() {
        let line = lines[*index].trim();
        if line == "@endchart" {
            chart.validate()?;
            return Ok(Block::BarChart(chart));
        }
        if let Some(raw) = line.strip_prefix("@bar[").and_then(|s| s.strip_suffix(']')) {
            if chart.rows.len() >= 64 { return Err("Too many chart rows".into()); }
            let mut label = None;
            let mut value = None;
            for (key, data) in settings(raw)? {
                match key {
                    "label" => label = Some(data.to_owned()),
                    "value" => value = Some(data.parse::<u32>().map_err(|_| "Chart value must be a nonnegative integer")?),
                    _ => return Err(format!("Unknown bar setting: {key}")),
                }
            }
            chart.rows.push(BarDatum { label: label.ok_or("Chart bar requires label")?,
                value: value.ok_or("Chart bar requires value")? });
        } else if !line.is_empty() && !line.starts_with("//") {
            return Err("Expected @bar[label=...,value=...] or @endchart".into());
        }
        *index += 1;
    }
    Err("Unclosed chart; expected @endchart".into())
}


#[derive(Clone, Debug, PartialEq)]
pub struct TabSet {
    pub title: String,
    pub selected: usize,
    pub panels: Vec<AccordionSpec>,
}

impl TabSet {
    pub(crate) fn validate(&self) -> Result<(), String> {
        if self.title.trim().is_empty() || self.title.len() > 256 || self.title.chars().any(char::is_control)
            || !(2..=8).contains(&self.panels.len()) || self.selected >= self.panels.len() {
            return Err("Tabs require a title, 2–8 panels and a valid 1-based selected panel".into());
        }
        let mut labels = std::collections::HashSet::new();
        for panel in &self.panels {
            panel.validate()?;
            if !labels.insert(panel.title.as_str()) { return Err("Duplicate tab label".into()); }
        }
        Ok(())
    }
}

pub(super) fn parse_tabs(raw: &str, lines: &[&str], index: &mut usize) -> Result<Block, String> {
    let mut spec = TabSet { title: String::new(), selected: 0, panels: Vec::new() };
    for (key, value) in settings(raw)? {
        match key {
            "title" => spec.title = value.to_owned(),
            "selected" => spec.selected = value.parse::<usize>().ok().and_then(|n| n.checked_sub(1))
                .ok_or("Tab selection must be a positive integer")?,
            _ => return Err(format!("Unknown tabs setting: {key}")),
        }
    }
    *index += 1;
    while *index < lines.len() {
        let line = lines[*index].trim();
        if line == "@endtabs" {
            spec.validate()?;
            return Ok(Block::Tabs(spec));
        }
        if let Some(raw) = line.strip_prefix("@tab[").and_then(|s| s.strip_suffix(']')) {
            if spec.panels.len() == 8 { return Err("Too many tabs".into()); }
            let mut panel = AccordionSpec { title: String::new(), spans: Vec::new(), open: false };
            for (key, value) in settings(raw)? {
                match key {
                    "label" => panel.title = value.to_owned(),
                    "text" => panel.spans = parse_inline_spans(value),
                    _ => return Err(format!("Unknown tab setting: {key}")),
                }
            }
            panel.validate()?;
            spec.panels.push(panel);
        } else if !line.is_empty() && !line.starts_with("//") {
            return Err("Expected @tab[label=...,text=...] or @endtabs".into());
        }
        *index += 1;
    }
    Err("Unclosed tabs; expected @endtabs".into())
}

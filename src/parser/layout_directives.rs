//! Declarative, bounded flow directives. No arbitrary scripting or nesting.
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use super::{parse_inline_spans, Block, RichSpan};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FloatSide { Start, End }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FloatShape { Rect, Circle }

#[derive(Clone, Debug, PartialEq)]
pub struct FloatSpec {
    pub side: FloatSide,
    pub shape: FloatShape,
    pub width: f32,
    pub height: Option<f32>,
    pub padding: f32,
    pub image: Option<String>,
    pub alt: String,
}

impl FloatSpec {
    pub(crate) fn validate(&self) -> Result<(), String> {
        if !self.width.is_finite() || self.width <= 0.0
            || !self.padding.is_finite() || self.padding < 0.0
            || self.height.is_some_and(|h| !h.is_finite() || h <= 0.0)
        {
            return Err("Invalid float dimensions or padding".into());
        }
        if self.image.is_some() {
            if self.shape != FloatShape::Rect || self.height.is_some() {
                return Err("Image floats must use shape=rect and automatic height".into());
            }
        } else if self.shape == FloatShape::Circle {
            if self.height.is_some() {
                return Err("Circle float height is determined by its width".into());
            }
        } else if self.height.is_none() {
            return Err("A rectangular float requires height".into());
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct GridSpec {
    pub columns: u8,
    pub gap: f32,
    pub cells: Vec<Vec<RichSpan>>,
}

impl GridSpec {
    pub(crate) fn validate(&self) -> Result<(), String> {
        if !(1..=4).contains(&self.columns) || !self.gap.is_finite() || self.gap < 0.0
            || self.cells.is_empty() || self.cells.len() > 1024
            || self.cells.iter().any(|cell| super::plain_text(cell).trim().is_empty())
        {
            return Err("Grid requires 1–4 columns, a nonnegative finite gap and 1–1024 nonempty cells".into());
        }
        Ok(())
    }
}

pub(super) fn settings(raw: &str) -> Result<Vec<(&str, &str)>, String> {
    let mut seen = HashSet::new();
    let mut result = Vec::new();
    for item in raw.split(',').map(str::trim).filter(|s| !s.is_empty()) {
        let (key, value) = item.split_once('=').ok_or("Expected key=value in layout directive")?;
        let key = key.trim();
        let value = value.trim();
        let value = if value.starts_with('"') {
            value.strip_prefix('"').and_then(|v| v.strip_suffix('"')).ok_or("Unclosed quoted layout setting")?
        } else { value };
        if key.is_empty() || value.is_empty() || !seen.insert(key) {
            return Err(format!("Empty or repeated layout setting: {key}"));
        }
        result.push((key, value));
    }
    Ok(result)
}

pub(super) fn parse_float(raw: &str, parent: &Path, watched: &mut Vec<PathBuf>, scope: &mut super::scope::LoadScope) -> Result<Block, String> {
    let mut spec = FloatSpec {
        side: FloatSide::Start, shape: FloatShape::Rect, width: 120.0,
        height: None, padding: 10.0, image: None, alt: String::new(),
    };
    for (key, value) in settings(raw)? {
        match key {
            "side" => spec.side = match value {
                "start" => FloatSide::Start, "end" => FloatSide::End,
                _ => return Err("Float side must be start or end".into()),
            },
            "shape" => spec.shape = match value {
                "rect" => FloatShape::Rect, "circle" => FloatShape::Circle,
                _ => return Err("Float shape must be rect or circle".into()),
            },
            "width" => spec.width = value.parse().map_err(|_| "Invalid float width")?,
            "height" => spec.height = Some(value.parse().map_err(|_| "Invalid float height")?),
            "pad" => spec.padding = value.parse().map_err(|_| "Invalid float padding")?,
            "alt" => spec.alt = value.to_owned(),
            "image" => {
                let path = scope.asset(&parent.join(value)).map_err(|e| format!("Cannot find float image: {e}"))?;
                if !path.is_file() { return Err("Float image must be a regular local file".into()); }
                spec.image = Some(path.to_str().ok_or("Invalid UTF-8 image path")?.to_owned());
                watched.push(path);
            }
            _ => return Err(format!("Unknown float setting: {key}")),
        }
    }
    spec.validate()?;
    Ok(Block::Float(spec))
}

/// Each @cell is a rich-text cell. A grid is row-major, and its rows are atomic.
pub(super) fn parse_grid(raw: &str, lines: &[&str], index: &mut usize) -> Result<Block, String> {
    let mut grid = GridSpec { columns: 2, gap: 12.0, cells: Vec::new() };
    for (key, value) in settings(raw)? {
        match key {
            "columns" => grid.columns = value.parse().map_err(|_| "Invalid grid columns")?,
            "gap" => grid.gap = value.parse().map_err(|_| "Invalid grid gap")?,
            _ => return Err(format!("Unknown grid setting: {key}")),
        }
    }
    *index += 1;
    while *index < lines.len() {
        let line = lines[*index].trim();
        if line == "@endgrid" {
            grid.validate()?;
            return Ok(Block::Grid(grid));
        }
        if let Some(text) = line.strip_prefix("@cell ") {
            if grid.cells.len() == 1024 { return Err("Too many grid cells".into()); }
            grid.cells.push(parse_inline_spans(text.trim()));
        } else if !line.is_empty() && !line.starts_with("//") {
            return Err("Expected @cell TEXT or @endgrid inside grid".into());
        }
        *index += 1;
    }
    Err("Unclosed grid; expected @endgrid".into())
}


#[derive(Clone, Debug, PartialEq)]
pub struct PlaceSpec {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
    pub spans: Vec<RichSpan>,
}

impl PlaceSpec {
    pub(crate) fn validate(&self) -> Result<(), String> {
        if ![self.x, self.y, self.width, self.height].iter().all(|n| n.is_finite())
            || self.x < 0.0 || self.y < 0.0 || self.width < 32.0 || self.height < 20.0
            || super::plain_text(&self.spans).trim().is_empty()
        {
            return Err("Invalid positioned text box".into());
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct SideNoteSpec {
    pub side: FloatSide,
    pub spans: Vec<RichSpan>,
}

impl SideNoteSpec {
    pub(crate) fn validate(&self) -> Result<(), String> {
        if super::plain_text(&self.spans).trim().is_empty() {
            return Err("Empty side note".into());
        }
        Ok(())
    }
}

pub(super) fn parse_place(raw: &str) -> Result<Block, String> {
    let mut spec = PlaceSpec { x: 0.0, y: 0.0, width: 120.0, height: 70.0, spans: Vec::new() };
    for (key, value) in settings(raw)? {
        match key {
            "x" => spec.x = value.parse().map_err(|_| "Invalid place x")?,
            "y" => spec.y = value.parse().map_err(|_| "Invalid place y")?,
            "width" => spec.width = value.parse().map_err(|_| "Invalid place width")?,
            "height" => spec.height = value.parse().map_err(|_| "Invalid place height")?,
            "text" => spec.spans = parse_inline_spans(value),
            _ => return Err(format!("Unknown place setting: {key}")),
        }
    }
    spec.validate()?;
    Ok(Block::Place(spec))
}

pub(super) fn parse_sidenote(raw: &str) -> Result<Block, String> {
    let mut spec = SideNoteSpec { side: FloatSide::End, spans: Vec::new() };
    for (key, value) in settings(raw)? {
        match key {
            "side" => spec.side = match value {
                "start" => FloatSide::Start,
                "end" => FloatSide::End,
                _ => return Err("Side note side must be start or end".into()),
            },
            "text" => spec.spans = parse_inline_spans(value),
            _ => return Err(format!("Unknown side note setting: {key}")),
        }
    }
    spec.validate()?;
    Ok(Block::SideNote(spec))
}


pub(super) fn parse_fullbleed(raw: &str, parent: &Path, watched: &mut Vec<PathBuf>, scope: &mut super::scope::LoadScope) -> Result<Block, String> {
    let mut path = None;
    let mut alt = None;
    for (key, value) in settings(raw)? {
        match key {
            "image" => {
                let canonical = scope.asset(&parent.join(value)).map_err(|e| format!("Cannot find full-bleed artwork: {e}"))?;
                if !canonical.is_file() { return Err("Artwork must be a regular local file".into()); }
                let name = canonical.to_str().ok_or("Invalid UTF-8 image path")?.to_owned();
                watched.push(canonical);
                path = Some(name);
            }
            "alt" => alt = Some(value.to_owned()),
            _ => return Err(format!("Unknown full-bleed setting: {key}")),
        }
    }
    Ok(Block::FullBleed {
        path: path.ok_or("Full-bleed artwork requires image")?,
        alt: alt.ok_or("Full-bleed artwork requires alt text")?,
    })
}

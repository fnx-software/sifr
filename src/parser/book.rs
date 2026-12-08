//! Book apparatus: numbered endnotes and a heading-target subject index.
//! Endnotes are not foot-of-page notes. Lowering to existing headings and
//! paragraphs keeps the four renderers and incremental layout consistent.
use std::collections::{HashMap, HashSet};
use super::{Block, RichSpan, TocEntry, parse_inline_spans, plain_text};
use super::layout_directives::settings;
use super::references::valid_id;

pub(super) fn parse_note_definition(line: &str) -> Result<Option<Block>, String> {
    let Some(rest) = line.strip_prefix("[^") else { return Ok(None); };
    let Some((id, text)) = rest.split_once("]:") else { return Ok(None); };
    if !valid_id(id) || text.trim().is_empty() || text.len() > 8192 {
        return Err("Endnote definition requires [^id]: nonempty text (max 8192 bytes)".into());
    }
    Ok(Some(Block::NoteDefinition { id: id.to_owned(), spans: parse_inline_spans(text.trim()) }))
}

fn title_setting(raw: &str, default: &str) -> Result<String, String> {
    let mut title = default.to_owned();
    if !raw.is_empty() {
        for (key, value) in settings(raw)? {
            if key != "title" { return Err(format!("Unknown book setting: {key}")); }
            title = value.to_owned();
        }
    }
    if title.trim().is_empty() || title.len() > 256 || title.chars().any(char::is_control) {
        return Err("Invalid book apparatus title".into());
    }
    Ok(title)
}

pub(super) fn parse_notes(raw: &str) -> Result<Block, String> {
    Ok(Block::NotesPlaceholder { title: title_setting(raw, "Notes")? })
}

pub(super) fn parse_index(raw: &str, lines: &[&str], index: &mut usize) -> Result<Block, String> {
    let title = title_setting(raw, "Index")?;
    let mut entries = Vec::new();
    let mut seen = HashSet::new();
    *index += 1;
    while *index < lines.len() {
        let line = lines[*index].trim();
        if line == "@endindex" {
            if entries.is_empty() { return Err("Index requires at least one entry".into()); }
            // Stable, locale-independent ordering. Locale collation is not implemented.
            entries.sort_by(|a: &TocEntry, b| a.title.to_lowercase().cmp(&b.title.to_lowercase())
                .then_with(|| a.title.cmp(&b.title)).then_with(|| a.anchor.cmp(&b.anchor)));
            return Ok(Block::Index { title, entries });
        }
        if let Some(raw) = line.strip_prefix("@index-entry[").and_then(|s| s.strip_suffix(']')) {
            if entries.len() >= 4096 { return Err("Too many index entries".into()); }
            let mut term = None;
            let mut anchor = None;
            for (key, value) in settings(raw)? {
                match key {
                    "term" => term = Some(value.to_owned()),
                    "anchor" => anchor = Some(value.to_owned()),
                    _ => return Err(format!("Unknown index entry setting: {key}")),
                }
            }
            let term = term.ok_or("Index entry requires term")?;
            let anchor = anchor.ok_or("Index entry requires anchor")?;
            if term.trim().is_empty() || term.len() > 256 || term.chars().any(char::is_control)
                || !valid_id(&anchor) || !seen.insert((term.clone(), anchor.clone())) {
                return Err("Invalid or duplicate index entry".into());
            }
            entries.push(TocEntry { level: 1, title: term, anchor });
        } else if !line.is_empty() && !line.starts_with("//") {
            return Err("Expected @index-entry[term=...,anchor=...] or @endindex".into());
        }
        *index += 1;
    }
    Err("Unclosed index; expected @endindex".into())
}

fn has_marker(spans: &[RichSpan]) -> bool {
    spans.iter().any(|span| !span.code && span.text.contains("[^"))
}

fn reject_marker(spans: &[RichSpan]) -> Result<(), String> {
    if has_marker(spans) {
        Err("Endnote references are supported only in ordinary paragraphs and list items".into())
    } else { Ok(()) }
}

fn replace_markers(
    spans: &[RichSpan], definitions: &HashMap<String, Vec<RichSpan>>,
    numbers: &mut HashMap<String, (usize, String)>, reserved: &mut HashSet<String>,
    order: &mut Vec<String>,
) -> Result<Vec<RichSpan>, String> {
    let mut result = Vec::new();
    for span in spans {
        if span.code || !span.text.contains("[^") {
            result.push(span.clone());
            continue;
        }
        if span.link.is_some() { return Err("Endnote reference cannot occur inside a link".into()); }
        let mut tail = span.text.as_str();
        while let Some(start) = tail.find("[^") {
            let rest = &tail[start + 2..];
            let end = rest.find(']').ok_or("Unclosed endnote reference")?;
            let id = &rest[..end];
            if !valid_id(id) || !definitions.contains_key(id) {
                return Err(format!("Unknown or invalid endnote reference: {id}"));
            }
            if !numbers.contains_key(id) {
                let number = order.len() + 1;
                let mut anchor = format!("sifr-note-{number}");
                while !reserved.insert(anchor.clone()) {
                    anchor.push_str("-n");
                    if !valid_id(&anchor) { return Err("Cannot allocate an endnote anchor".into()); }
                }
                numbers.insert(id.to_owned(), (number, anchor));
                order.push(id.to_owned());
            }
            let (number, anchor) = &numbers[id];
            if start > 0 {
                result.push(RichSpan { text: tail[..start].to_owned(), ..span.clone() });
            }
            result.push(RichSpan {
                text: format!("[{number}]"),
                link: Some(format!("#{anchor}")),
                ..span.clone()
            });
            tail = &rest[end + 1..];
        }
        if !tail.is_empty() {
            result.push(RichSpan { text: tail.to_owned(), ..span.clone() });
        }
    }
    Ok(result)
}

pub(super) fn expand_notes(blocks: &mut Vec<Block>) -> Result<(), String> {
    let mut definitions = HashMap::new();
    let mut reserved = HashSet::new();
    let mut placeholders = 0;
    for block in blocks.iter() {
        match block {
            Block::NoteDefinition { id, spans } => {
                reject_marker(spans)?;
                if plain_text(spans).trim().is_empty() || definitions.insert(id.clone(), spans.clone()).is_some() {
                    return Err(format!("Duplicate or empty endnote: {id}"));
                }
                if definitions.len() > 4096 { return Err("Too many endnotes".into()); }
            }
            Block::NotesPlaceholder { .. } => placeholders += 1,
            Block::Heading { anchor: Some(anchor), .. } => { reserved.insert(anchor.clone()); }
            _ => {}
        }
    }
    if placeholders > 1 { return Err("Only one @notes section is supported".into()); }
    let mut numbers = HashMap::new();
    let mut order = Vec::new();
    for block in blocks.iter_mut() {
        match block {
            Block::Paragraph(spans) | Block::ListItem { spans, .. } => {
                if has_marker(spans) {
                    *spans = replace_markers(spans, &definitions, &mut numbers, &mut reserved, &mut order)?;
                }
            }
            Block::Heading { spans, .. } => reject_marker(spans)?,
            Block::Accordion(spec) => reject_marker(&spec.spans)?,
            Block::Tabs(spec) => { for panel in &spec.panels { reject_marker(&panel.spans)?; } }
            Block::Grid(grid) => { for cell in &grid.cells { reject_marker(cell)?; } }
            Block::Table { headers, rows } => { for cell in headers.iter().chain(rows.iter().flatten()) { reject_marker(cell)?; } }
            Block::Place(spec) => reject_marker(&spec.spans)?,
            Block::SideNote(spec) => reject_marker(&spec.spans)?,
            Block::Blockquote(inner) => {
                for block in inner {
                    if let Block::Paragraph(spans) = block { reject_marker(spans)?; }
                }
            }
            _ => {}
        }
    }
    if definitions.len() != order.len() {
        let mut unused: Vec<_> = definitions.keys().filter(|key| !numbers.contains_key(*key)).cloned().collect();
        unused.sort();
        return Err(format!("Unused endnote(s): {}", unused.join(", ")));
    }
    if order.is_empty() {
        if placeholders != 0 { return Err("@notes requires at least one referenced note".into()); }
        return Ok(());
    }

    let mut expanded = Vec::with_capacity(blocks.len() + 2 * order.len());
    let append = |target: &mut Vec<Block>, title: String| {
        target.push(Block::Heading { level: 1, spans: vec![RichSpan::plain(title)], anchor: None });
        for id in &order {
            let (number, anchor) = &numbers[id];
            target.push(Block::Heading { level: 5,
                spans: vec![RichSpan::plain(format!("[{number}]"))], anchor: Some(anchor.clone()) });
            target.push(Block::Paragraph(definitions[id].clone()));
        }
    };
    for block in std::mem::take(blocks) {
        match block {
            Block::NoteDefinition { .. } => {}
            Block::NotesPlaceholder { title } => append(&mut expanded, title),
            other => expanded.push(other),
        }
    }
    if placeholders == 0 { append(&mut expanded, "Notes".into()); }
    *blocks = expanded;
    Ok(())
}

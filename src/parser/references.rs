//! Named heading anchors and explicit page references.
//! Inline code is literal. Page references are resolved after pagination.

use std::collections::{HashMap, HashSet};
use std::ops::Range;
use super::{Block, RichSpan};

pub(super) fn valid_id(id: &str) -> bool {
    let mut bytes = id.bytes();
    id.len() <= 64
        && bytes.next().is_some_and(|b| b.is_ascii_alphabetic())
        && bytes.all(|b| b.is_ascii_alphanumeric() || b == b'-')
}

pub(super) fn split_heading_anchor(text: &str) -> Result<(&str, Option<String>), String> {
    let Some(start) = text.rfind(" {#") else {
        if text.starts_with("{#") {
            return Err("A named anchor requires a non-empty heading".into());
        }
        return Ok((text, None));
    };
    let id = text[start + 3..].strip_suffix('}')
        .ok_or("Unclosed heading anchor; expected {#name} at the end of the heading")?;
    if !valid_id(id) {
        return Err(format!("Invalid heading anchor: {id:?}; use an ASCII letter followed by letters, digits or hyphens (max 64 bytes)"));
    }
    let heading = text[..start].trim_end();
    if heading.is_empty() {
        return Err("A named anchor requires a non-empty heading".into());
    }
    Ok((heading, Some(id.to_owned())))
}

const REF_PREFIX: &str = r"\ref{";

fn scan_refs(text: &str) -> Result<Vec<(&str, Range<usize>)>, String> {
    let mut found = Vec::new();
    let mut offset = 0;
    while let Some(relative) = text[offset..].find(REF_PREFIX) {
        let start = offset + relative;
        let id_start = start + REF_PREFIX.len();
        let end = id_start + text[id_start..].find('}')
            .ok_or("Unclosed page reference; expected \\ref{name}")?;
        let id = &text[id_start..end];
        if !valid_id(id) {
            return Err(format!("Invalid page reference ID: {id:?}"));
        }
        offset = end + 1;
        found.push((id, start..offset));
    }
    Ok(found)
}

fn collect_refs<'a>(
    spans: &'a [RichSpan], allowed: bool, refs: &mut HashSet<&'a str>,
) -> Result<(), String> {
    for span in spans {
        if span.code { continue; }
        for (id, _) in scan_refs(&span.text)? {
            if !allowed || span.link.is_some() {
                return Err("Page references are supported only in paragraph/list text, outside links and inline code".into());
            }
            refs.insert(id);
        }
    }
    Ok(())
}

fn collect<'a>(
    blocks: &'a [Block], top_level: bool, anchors: &mut HashSet<&'a str>,
    refs: &mut HashSet<&'a str>,
) -> Result<(), String> {
    for block in blocks {
        match block {
            Block::Heading { spans, anchor, .. } => {
                if let Some(id) = anchor {
                    if !top_level || !valid_id(id) {
                        return Err(format!("Invalid heading anchor: {id}"));
                    }
                    if !anchors.insert(id.as_str()) {
                        return Err(format!("Duplicate heading anchor: {id}"));
                    }
                }
                collect_refs(spans, false, refs)?;
            }
            Block::Paragraph(spans) | Block::ListItem { spans, .. } =>
                collect_refs(spans, top_level, refs)?,
            Block::Blockquote(inner) => collect(inner, false, anchors, refs)?,
            Block::Frame(frame) => collect(&frame.children, false, anchors, refs)?,
            Block::Place(spec) => collect_refs(&spec.spans, false, refs)?,
            Block::SideNote(spec) => collect_refs(&spec.spans, false, refs)?,
            Block::Accordion(spec) => collect_refs(&spec.spans, false, refs)?,
            Block::Tabs(spec) => { for panel in &spec.panels { collect_refs(&panel.spans, false, refs)?; } }
            Block::Grid(grid) => {
                for cell in &grid.cells { collect_refs(cell, false, refs)?; }
            }
            Block::Table { headers, rows } => {
                for cell in headers.iter().chain(rows.iter().flatten()) {
                    collect_refs(cell, false, refs)?;
                }
            }
            _ => {}
        }
    }
    Ok(())
}

/// Validate the whole document, including forward references across includes.
/// Returns true when pagination-dependent references are present.
pub(crate) fn validate_references(blocks: &[Block]) -> Result<bool, String> {
    let mut anchors = HashSet::new();
    let mut refs = HashSet::new();
    collect(blocks, true, &mut anchors, &mut refs)?;
    for block in blocks {
        if let Block::Index { entries, .. } = block {
            for entry in entries {
                if !anchors.contains(entry.anchor.as_str()) {
                    return Err(format!("Index target does not exist: {}", entry.anchor));
                }
            }
        }
    }
    let mut missing: Vec<_> = refs.difference(&anchors).copied().collect();
    missing.sort_unstable();
    if !missing.is_empty() {
        return Err(format!("Unknown heading anchor(s): {}", missing.join(", ")));
    }
    Ok(!refs.is_empty())
}

pub(crate) fn resolve_spans(
    spans: &[RichSpan], pages: &HashMap<String, u64>, initial_page: u64,
) -> Result<Vec<RichSpan>, String> {
    let mut result = Vec::new();
    for span in spans {
        if span.code || !span.text.contains(REF_PREFIX) {
            result.push(span.clone());
            continue;
        }
        let refs = scan_refs(&span.text)?;
        let mut offset = 0;
        for (id, range) in refs {
            if range.start > offset {
                result.push(RichSpan { text: span.text[offset..range.start].to_owned(), ..span.clone() });
            }
            result.push(RichSpan {
                text: pages.get(id).copied().unwrap_or(initial_page).to_string(),
                link: Some(format!("#{id}")), ..span.clone()
            });
            offset = range.end;
        }
        if offset < span.text.len() {
            result.push(RichSpan { text: span.text[offset..].to_owned(), ..span.clone() });
        }
    }
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reference_replacement_preserves_formatting_and_utf8() {
        let mut span = RichSpan::plain(r"انظر صفحة \ref{chapter-one} ثم \ref{chapter-two}.");
        span.bold = true;
        let pages = HashMap::from([("chapter-one".to_owned(), 12), ("chapter-two".to_owned(), 103)]);
        let resolved = resolve_spans(&[span], &pages, 1).unwrap();
        assert_eq!(super::super::plain_text(&resolved), "انظر صفحة 12 ثم 103.");
        assert_eq!(resolved[1].link.as_deref(), Some("#chapter-one"));
        assert_eq!(resolved[3].link.as_deref(), Some("#chapter-two"));
        assert!(resolved[0].bold);
        let mut code = RichSpan::plain(r"\ref{chapter-one}");
        code.code = true;
        assert_eq!(resolve_spans(&[code.clone()], &pages, 1).unwrap(), vec![code]);
    }

    #[test]
    fn heading_anchor_syntax_is_strict() {
        assert_eq!(split_heading_anchor("التنين الأحمر {#dragon-details}").unwrap(),
            ("التنين الأحمر", Some("dragon-details".into())));
        for text in ["{#id}", "Title {#}", "Title {#two words}", "Title {#x", "Title {#1a}"] {
            assert!(split_heading_anchor(text).is_err(), "{text}");
        }
    }
}

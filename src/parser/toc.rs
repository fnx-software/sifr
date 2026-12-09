//! Expand a document's table of contents from the actual parsed heading list.
use std::collections::HashSet;
use super::{Block, TocEntry, plain_text};

pub(super) fn parse_toc(pairs: Vec<(String, String)>) -> Result<Block, String> {
    let mut title = "Contents".to_owned();
    let mut depth = 3u8;
    for (key, value) in pairs {
        match key.as_str() {
            "title" => title = value,
            "depth" => depth = value.parse::<u8>().map_err(|_| "Invalid TOC depth")?,
            _ => return Err(format!("Unknown TOC setting: {key}")),
        }
    }
    if title.trim().is_empty() || !(1..=6).contains(&depth) {
        return Err("TOC requires a title and a depth between 1 and 6".into());
    }
    Ok(Block::Toc { title, depth, entries: Vec::new() })
}

pub(crate) fn has_toc(blocks: &[Block]) -> bool {
    blocks.iter().any(|block| matches!(block, Block::Toc { .. } | Block::Index { .. }))
}

pub(super) fn populate_toc(blocks: &mut [Block]) {
    if !has_toc(blocks) { return; }
    let mut reserved: HashSet<String> = blocks.iter().filter_map(|block| {
        if let Block::Heading { anchor: Some(anchor), .. } = block {
            Some(anchor.clone())
        } else { None }
    }).collect();
    let mut entries = Vec::new();
    let mut next = 1usize;
    for block in blocks.iter_mut() {
        if let Block::Heading { level, spans, anchor } = block {
            let title = plain_text(spans);
            if title.trim().is_empty() { continue; }
            if anchor.is_none() {
                loop {
                    let id = format!("sifr-heading-{next}");
                    next += 1;
                    if reserved.insert(id.clone()) {
                        *anchor = Some(id);
                        break;
                    }
                }
            }
            entries.push(TocEntry { level: *level, title, anchor: anchor.clone().unwrap() });
        }
    }
    for block in blocks {
        if let Block::Toc { depth, entries: out, .. } = block {
            *out = entries.iter().filter(|entry| entry.level <= *depth).cloned().collect();
        }
    }
}

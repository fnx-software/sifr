use super::{
    Block, RichSpan, parse_inline_spans, parse_heading, parse_ordered_list_item,
    parse_table_row, is_table_separator, parse_blockquote_line,
    parse_code_fence,
};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use crate::plugin::PluginRegistry;

pub fn parse_kv_block(raw: &str) -> Vec<(String, String)> {
    let mut pairs = Vec::new();
    for line in raw.split(&['\n', ','][..]) {
        let trimmed = line.trim();
        if trimmed.is_empty() { continue; }
        let sep_idx = trimmed.find(':').into_iter().chain(trimmed.find('=')).min();
        if let Some(pos) = sep_idx {
            let k = trimmed[..pos].trim().to_lowercase();
            let v = trimmed[pos + 1..].trim().trim_matches('"').trim_matches('\'').to_string();
            if !k.is_empty() { pairs.push((k, v)); }
        }
    }
    pairs
}

pub fn extract_arg(line: &str) -> String {
    if let (Some(a), Some(b)) = (line.find('('), line.rfind(')')) {
        if a >= b { return String::new(); }
        line[a + 1..b].trim().trim_matches('"').trim_matches('\'').to_string()
    } else if let (Some(a), Some(b)) = (line.find('['), line.rfind(']')) {
        if a >= b { return String::new(); }
        line[a + 1..b].trim().trim_matches('"').trim_matches('\'').to_string()
    } else {
        String::new()
    }
}

pub(super) fn parse_sifr_scoped(
    file_path: &Path,
    visited: &mut HashSet<PathBuf>,
    watched: &mut Vec<PathBuf>,
    blocks: &mut Vec<Block>,
    theme_path: &mut Option<PathBuf>,
    page_overrides: &mut Vec<(String, String)>,
    data_paths: &mut Vec<PathBuf>,
    doc_title: &mut Option<String>,
    plugin_registry: &PluginRegistry,
    scope: &mut super::scope::LoadScope,
) -> Result<(), String> {
    scope.check_parse(visited.len() + 1, blocks.len())?;
    let (canonical, content) = scope.text(file_path)?;
    
    if !visited.insert(canonical.clone()) {
        return Err(format!("Circular @include detected: {}", file_path.display()));
    }
    
    watched.push(canonical.clone());
    let parent_dir = canonical.parent().unwrap_or_else(|| Path::new("."));
    // Source was read through the load policy before any parsing.
    
    let mut para_buf = String::new();
    let flush_para = |buf: &mut String, out: &mut Vec<Block>| {
        let trimmed = buf.trim();
        if !trimmed.is_empty() {
            out.push(Block::Paragraph(parse_inline_spans(trimmed)));
        }
        buf.clear();
    };
    
    let lines: Vec<&str> = content.lines().collect();
    let mut i = 0;
    
    while i < lines.len() {
        scope.check_parse(visited.len(), blocks.len())?;
        let line = lines[i].trim();
        
        if line.is_empty() { flush_para(&mut para_buf, blocks); i += 1; continue; }
        if line.starts_with("//") { i += 1; continue; }
        
        if let Some(block) = super::book::parse_note_definition(line)? {
            flush_para(&mut para_buf, blocks);
            blocks.push(block);
            i += 1;
            continue;
        }
        if line == "@notes" || line.starts_with("@notes[") {
            flush_para(&mut para_buf, blocks);
            let raw = if line == "@notes" { "" } else {
                line.strip_prefix("@notes[").and_then(|s| s.strip_suffix(']')).ok_or("Invalid notes settings")?
            };
            blocks.push(super::book::parse_notes(raw)?);
            i += 1;
            continue;
        }
        if line == "@index" || line.starts_with("@index[") {
            flush_para(&mut para_buf, blocks);
            let raw = if line == "@index" { "" } else {
                line.strip_prefix("@index[").and_then(|s| s.strip_suffix(']')).ok_or("Invalid index settings")?
            };
            blocks.push(super::book::parse_index(raw, &lines, &mut i)?);
            i += 1;
            continue;
        }
        if line.starts_with("@index-entry[") || line == "@endindex" {
            return Err("Index entry/end outside @index".into());
        }
        if line.starts_with("@callout[") {
            flush_para(&mut para_buf, blocks);
            let text=line.strip_prefix("@callout[").and_then(|v|v.strip_suffix(']')).ok_or("Unclosed callout")?;
            if text.trim().is_empty()||text.len()>8192{return Err("Callout requires 1–8192 bytes of inline content".into());}
            blocks.push(Block::Callout(parse_inline_spans(text)));
            i+=1;
            continue;
        }
        if line.starts_with("@component[") {
            flush_para(&mut para_buf, blocks);
            blocks.push(super::components::parse_invocation(line)?);
            i += 1;
            continue;
        }
        if line.starts_with("@accordion[") || line.starts_with("@chart[") || line.starts_with("@tabs[") {
            flush_para(&mut para_buf, blocks);
            let (name, raw) = line.split_once('[').ok_or("Invalid interactive directive")?;
            let raw = raw.strip_suffix(']').ok_or("Interactive settings must be on one line")?;
            let block = match name {
                "@accordion" => super::interactive::parse_accordion(raw)?,
                "@tabs" => super::interactive::parse_tabs(raw, &lines, &mut i)?,
                "@chart" => super::interactive::parse_chart(raw, &lines, &mut i)?,
                _ => return Err("Unknown interactive directive".into()),
            };
            blocks.push(block);
            i += 1;
            continue;
        }
        if line.starts_with("@tab[") || line == "@endtabs" { return Err("Tab row/end outside @tabs".into()); }
        if line.starts_with("@bar[") || line == "@endchart" {
            return Err("Chart row/end outside @chart".into());
        }
        if line.starts_with("@float[") || line.starts_with("@grid[") || line.starts_with("@place[") || line.starts_with("@sidenote[") || line.starts_with("@fullbleed[") {
            flush_para(&mut para_buf, blocks);
            let (name, raw) = line.split_once('[').ok_or("Invalid layout directive")?;
            let raw = raw.strip_suffix(']').ok_or("Layout directive settings must be on one line")?;
            let block = match name {
                "@float" => super::layout_directives::parse_float(raw, parent_dir, watched, scope)?,
                "@grid" => super::layout_directives::parse_grid(raw, &lines, &mut i)?,
                "@place" => super::layout_directives::parse_place(raw)?,
                "@sidenote" => super::layout_directives::parse_sidenote(raw)?,
                "@fullbleed" => super::layout_directives::parse_fullbleed(raw, parent_dir, watched, scope)?,
                _ => return Err("Unknown layout directive".into()),
            };
            blocks.push(block);
            i += 1;
            continue;
        }
        if line.starts_with("@cell") || line == "@endgrid" {
            return Err("Grid cell/end outside @grid".into());
        }

        if line.starts_with('@') && line.contains('[') && !line.contains(']') {
            flush_para(&mut para_buf, blocks);
            let mut combined = line.to_string();
            while i + 1 < lines.len() && !combined.contains(']') {
                i += 1; combined.push('\n'); combined.push_str(lines[i]);
            }
            if !combined.contains(']') { return Err(format!("Unclosed command in {}", file_path.display())); }
            let cmd_name = combined.split('[').next().unwrap_or("").trim();
            let inner = combined.find('[').and_then(|a| combined.rfind(']').map(|b| &combined[a + 1..b])).unwrap_or("");
            let pairs = parse_kv_block(inner);
            
            match cmd_name {
                "@page" => page_overrides.extend(pairs),
                "@toc" => blocks.push(super::toc::parse_toc(pairs)?),
                "@circle" => {
                    let (mut cx, mut cy, mut r, mut pad) = (155.0_f32, -1.0_f32, 90.0_f32, 14.0_f32);
                    for (k, v) in pairs {
                        if let Ok(val) = v.parse::<f32>() {
                            match k.as_str() { "cx" => cx = val, "cy" => cy = val, "r" => r = val, "pad" => pad = val, _ => {} }
                        }
                    }
                    blocks.push(Block::Circle { cx, cy, r, pad });
                }
                "@StatBlock" => {
                    let id = pairs.into_iter().find(|(k, _)| k == "id").map(|(_, v)| v).filter(|v| !v.is_empty()).ok_or("Missing StatBlock id")?;
                    blocks.push(Block::StatBlock { id });
                }
                _ => {
                    if let Some(plugin_name) = cmd_name.strip_prefix('@') {
                        if plugin_registry.has_plugin(plugin_name) {
                            let data: HashMap<String, String> = pairs.into_iter().collect();
                            blocks.push(Block::PluginBlock { plugin_name: plugin_name.to_string(), data });
                        } else {
                            return Err(format!("Unknown command: {cmd_name}"));
                        }
                    }
                }
            }
            i += 1; continue;
        }
        
        if line == "@toc" || line.starts_with("@toc[") {
            flush_para(&mut para_buf, blocks);
            blocks.push(super::toc::parse_toc(if line == "@toc" { Vec::new() } else { parse_kv_block(&extract_arg(line)) })?);
        } else if line.starts_with("@page[") {
            flush_para(&mut para_buf, blocks);
            page_overrides.extend(parse_kv_block(&extract_arg(line)));
        } else if line.starts_with("@include(") {
            flush_para(&mut para_buf, blocks);
            let rel = extract_arg(line);
            parse_sifr_scoped(&parent_dir.join(rel), visited, watched, blocks, theme_path, page_overrides, data_paths, doc_title, plugin_registry, scope)?;
        } else if line.starts_with("@theme(") {
            flush_para(&mut para_buf, blocks);
            *theme_path = Some(parent_dir.join(extract_arg(line)));
        } else if line.starts_with("@data(") {
            flush_para(&mut para_buf, blocks);
            data_paths.push(parent_dir.join(extract_arg(line)));
        } else if line.starts_with("@lorem(") {
            flush_para(&mut para_buf, blocks);
            let arg = extract_arg(line);
            let mut count = 100_usize;
            let mut arabic = false;
            for part in arg.split(',').map(str::trim) {
                match part {
                    "ar" => arabic = true,
                    "en" => arabic = false,
                    _ => count = part.parse::<usize>().map_err(|_| format!("Invalid lorem argument: {part}"))?,
                }
            }
            if count > 100_000 { return Err("Lorem count exceeds 100000 words".to_string()); }
            scope.lorem(count)?;
            blocks.push(Block::Paragraph(vec![RichSpan::plain(generate_lorem(count, arabic))]));
        } else if line.starts_with("@StatBlock(") || line.starts_with("@StatBlock[") {
            flush_para(&mut para_buf, blocks);
            let id = parse_kv_block(&extract_arg(line)).into_iter()
                .find(|(k, _)| k == "id").map(|(_, v)| v)
                .unwrap_or_else(|| extract_arg(line));
            if id.is_empty() { return Err("Missing StatBlock id".to_string()); }
            blocks.push(Block::StatBlock { id });
        } else if line == "@pagebreak" || line == "@pagebreak()" {
            flush_para(&mut para_buf, blocks);
            blocks.push(Block::PageBreak);
        } else if line.starts_with("@circle(") || line.starts_with("@circle[") {
            flush_para(&mut para_buf, blocks);
            let (mut cx, mut cy, mut r, mut pad) = (155.0_f32, -1.0_f32, 90.0_f32, 14.0_f32);
            for (k, v) in parse_kv_block(&extract_arg(line)) {
                if let Ok(val) = v.parse::<f32>() {
                    match k.as_str() { "cx" => cx = val, "cy" => cy = val, "r" => r = val, "pad" => pad = val, _ => {} }
                }
            }
            blocks.push(Block::Circle { cx, cy, r, pad });
        } else if let Some((level, text)) = parse_heading(line) {
            flush_para(&mut para_buf, blocks);
            let (text, anchor) = super::references::split_heading_anchor(text)?;
            let spans = parse_inline_spans(text);
            if level == 1 && doc_title.is_none() {
                *doc_title = Some(super::plain_text(&spans));
            }
            blocks.push(Block::Heading { level, spans, anchor });
        } else if let Some((num, text)) = parse_ordered_list_item(line) {
            flush_para(&mut para_buf, blocks);
            blocks.push(Block::ListItem { ordered: true, index: num, spans: parse_inline_spans(text) });
        } else if let Some(text) = line.strip_prefix("- ") {
            flush_para(&mut para_buf, blocks);
            blocks.push(Block::ListItem { ordered: false, index: 0, spans: parse_inline_spans(text.trim()) });
        } else if line.starts_with("![") {
            flush_para(&mut para_buf, blocks);
            let (path, alt, width, caption) = super::markdown::parse_image_spec(line).ok_or("Invalid image syntax")?;
            let path = scope.asset(&parent_dir.join(path)).map_err(|e| format!("Cannot find image: {e}"))?;
            if !path.is_file() { return Err("Image must be a regular local file".into()); }
            watched.push(path.clone());
            let path = path.to_str().ok_or("Image path is not valid UTF-8")?.to_owned();
            blocks.push(Block::Image { path, alt, width, caption });
        } else if parse_code_fence(line).is_some() {
            flush_para(&mut para_buf, blocks);
            let lang = parse_code_fence(line).unwrap().to_string();
            let mut code_lines = Vec::new();
            i += 1;
            while i < lines.len() {
                if parse_code_fence(lines[i]).is_some() && lines[i].trim().starts_with("```") && lines[i].trim().len() == 3 { break; }
                code_lines.push(lines[i]);
                i += 1;
            }
            if i >= lines.len() {
                return Err(format!("Unclosed code fence in {}", file_path.display()));
            }
            blocks.push(Block::CodeBlock { lang, code: code_lines.join("\n") });
        } else if (line == "---" || line == "***" || line == "___" || (line.len() >= 3 && line.chars().all(|c| c == '-' || c == ' ')) || (line.len() >= 3 && line.chars().all(|c| c == '*' || c == ' '))) && line.chars().filter(|&c| c == '-' || c == '*').count() >= 3 {
            flush_para(&mut para_buf, blocks);
            blocks.push(Block::HorizontalRule);
        } else if parse_blockquote_line(line).is_some() {
            flush_para(&mut para_buf, blocks);
            let mut quote_blocks = Vec::new();
            while i < lines.len() {
                if let Some(inner) = parse_blockquote_line(lines[i]) {
                    quote_blocks.push(Block::Paragraph(parse_inline_spans(inner)));
                    i += 1;
                } else { break; }
            }
            blocks.push(Block::Blockquote(quote_blocks));
            continue;
        } else if line.starts_with('|') && line.ends_with('|') {
            flush_para(&mut para_buf, blocks);
            let mut headers: Option<Vec<Vec<RichSpan>>> = None;
            let mut rows: Vec<Vec<Vec<RichSpan>>> = Vec::new();
            while i < lines.len() {
                let cur = lines[i].trim();
                if !cur.starts_with('|') || !cur.ends_with('|') { break; }
                if is_table_separator(cur) { i += 1; continue; }
                if let Some(cells) = parse_table_row(cur) {
                    if headers.is_none() { headers = Some(cells); } else { rows.push(cells); }
                }
                i += 1;
            }
            if let Some(h) = headers {
                if h.is_empty() || rows.iter().any(|row| row.len() != h.len()) {
                    return Err(format!("Inconsistent table column count in {}", file_path.display()));
                }
                blocks.push(Block::Table { headers: h, rows });
            }
            continue;
        } else {
            if !para_buf.is_empty() { para_buf.push(' '); }
            para_buf.push_str(line);
        }
        i += 1;
    }
    flush_para(&mut para_buf, blocks);
    scope.check_parse(visited.len(), blocks.len())?;
    visited.remove(&canonical);
    Ok(())
}

fn generate_lorem(count: usize, arabic: bool) -> String {
    const LATIN: &[&str] = &[
        "Lorem ", "ipsum ", "dolor ", "sit ", "amet, ", "consectetur ", "adipiscing ", "elit. ",
        "Sed ", "do ", "eiusmod ", "tempor ", "incididunt ", "ut ", "labore ", "et ", "dolore ",
        "magna ", "aliqua. ", "Ut ", "enim ", "ad ", "minim ", "veniam, ", "quis ", "nostrud ",
        "exercitation ", "ullamco ", "laboris ", "nisi ", "ut ", "aliquip ", "ex ", "ea ", "commodo ",
        "consequat. ", "Duis ", "aute ", "irure ", "dolor ", "in ", "reprehenderit ", "in ",
        "voluptate ", "velit ", "esse ", "cillum ", "dolore ", "eu ", "fugiat ", "nulla ", "pariatur. ",
    ];
    const ARABIC: &[&str] = &[
        "في ", "أعماق ", "المكتبة ", "القديمة ", "حيث ", "تتراكم ", "المخطوطات ", "والأسفار ",
        "المذهّبة، ", "تنبعث ", "حكايات ", "المغامرين ", "عبر ", "صفحات ", "مرتبة ", "بعناية ",
        "فائقة. ", "كل ", "فصل ", "يحمل ", "أسراراً ", "جديدة ", "تُروى ", "بوضوح ", "وجمال ",
        "في ", "التنضيد ", "والطباعة. ",
    ];
    let bank = if arabic { ARABIC } else { LATIN };
    let mut out = Vec::with_capacity(count);
    for i in 0..count {
        out.push(bank[i % bank.len()]);
    }
    out.join("")
}


/// Trusted-source parser retained for CLI/library compatibility.
#[allow(clippy::too_many_arguments)]
pub fn parse_sifr_recursive(
    file_path: &Path, visited: &mut HashSet<PathBuf>, watched: &mut Vec<PathBuf>,
    blocks: &mut Vec<Block>, theme_path: &mut Option<PathBuf>,
    page_overrides: &mut Vec<(String, String)>, data_paths: &mut Vec<PathBuf>,
    doc_title: &mut Option<String>, plugin_registry: &PluginRegistry,
) -> Result<(), String> {
    parse_sifr_scoped(file_path, visited, watched, blocks, theme_path,
        page_overrides, data_paths, doc_title, plugin_registry,
        &mut super::scope::LoadScope::trusted())
}

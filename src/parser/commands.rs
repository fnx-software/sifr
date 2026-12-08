use super::{Block, RichSpan, parse_inline_spans, parse_heading, parse_ordered_list_item, 
            parse_table_row, is_table_separator, parse_blockquote_line, parse_image_line, 
            parse_code_fence};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use crate::plugin::PluginRegistry;

pub fn parse_kv_block(raw: &str) -> Vec<(String, String)> {
    let mut pairs = Vec::new();
    for line in raw.split(&['\n', ','][..]) {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let sep_idx = trimmed.find(':').into_iter().chain(trimmed.find('=')).min();
        if let Some(pos) = sep_idx {
            let k = trimmed[..pos].trim().to_lowercase();
            let v = trimmed[pos + 1..].trim().trim_matches('"').trim_matches('\'').to_string();
            if !k.is_empty() {
                pairs.push((k, v));
            }
        }
    }
    pairs
}

pub fn extract_arg(line: &str) -> String {
    if let (Some(a), Some(b)) = (line.find('('), line.rfind(')')) {
        line[a + 1..b].trim().trim_matches('"').trim_matches('\'').to_string()
    } else if let (Some(a), Some(b)) = (line.find('['), line.rfind(']')) {
        line[a + 1..b].trim().trim_matches('"').trim_matches('\'').to_string()
    } else {
        String::new()
    }
}

pub fn parse_sifr_recursive(
    file_path: &Path,
    visited: &mut HashSet<PathBuf>,
    watched: &mut Vec<PathBuf>,
    blocks: &mut Vec<Block>,
    theme_path: &mut Option<PathBuf>,
    page_overrides: &mut Vec<(String, String)>,
    doc_title: &mut Option<String>,
    plugin_registry: &PluginRegistry,
) -> Result<(), String> {
    let canonical = std::fs::canonicalize(file_path)
        .map_err(|e| format!("Cannot find file {}: {}", file_path.display(), e))?;
    
    if !visited.insert(canonical.clone()) {
        return Err(format!("Circular @include detected: {}", file_path.display()));
    }
    
    watched.push(canonical.clone());
    let parent_dir = canonical.parent().unwrap_or_else(|| Path::new("."));
    let content = std::fs::read_to_string(&canonical)
        .map_err(|e| format!("Cannot read {}: {}", file_path.display(), e))?;
    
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
        let line = lines[i].trim();
        
        if line.is_empty() {
            flush_para(&mut para_buf, blocks);
            i += 1;
            continue;
        }
        
        if line.starts_with("//") {
            i += 1;
            continue;
        }
        
        // Multi-line commands: @page[ ... ]
        if line.starts_with('@') && line.contains('[') && !line.contains(']') {
            flush_para(&mut para_buf, blocks);
            let mut combined = line.to_string();
            while i + 1 < lines.len() && !combined.contains(']') {
                i += 1;
                combined.push('\n');
                combined.push_str(lines[i]);
            }
            let cmd_name = combined.split('[').next().unwrap_or("").trim();
            let inner = combined
                .find('[')
                .and_then(|a| combined.rfind(']').map(|b| &combined[a + 1..b]))
                .unwrap_or("");
            let pairs = parse_kv_block(inner);
            
            match cmd_name {
                "@page" => page_overrides.extend(pairs),
                "@circle" => {
                    let (mut cx, mut cy, mut r, mut pad) = (155.0_f32, -1.0_f32, 90.0_f32, 14.0_f32);
                    for (k, v) in pairs {
                        if let Ok(val) = v.parse::<f32>() {
                            match k.as_str() {
                                "cx" => cx = val,
                                "cy" => cy = val,
                                "r" => r = val,
                                "pad" => pad = val,
                                _ => {}
                            }
                        }
                    }
                    blocks.push(Block::Circle { cx, cy, r, pad });
                }
                _ => {
                    // Check if it's a plugin command
                    if let Some(plugin_name) = cmd_name.strip_prefix('@') {
                        if plugin_registry.has_plugin(plugin_name) {
                            let data: HashMap<String, String> = pairs.into_iter().collect();
                            blocks.push(Block::PluginBlock {
                                plugin_name: plugin_name.to_string(),
                                data,
                            });
                        }
                    }
                }
            }
            i += 1;
            continue;
        }
        
        if line.starts_with("@page[") {
            flush_para(&mut para_buf, blocks);
            page_overrides.extend(parse_kv_block(&extract_arg(line)));
        } else if line.starts_with("@include(") {
            flush_para(&mut para_buf, blocks);
            let rel = extract_arg(line);
            parse_sifr_recursive(
                &parent_dir.join(rel),
                visited,
                watched,
                blocks,
                theme_path,
                page_overrides,
                doc_title,
                plugin_registry,
            )?;
        } else if line.starts_with("@theme(") {
            flush_para(&mut para_buf, blocks);
            *theme_path = Some(parent_dir.join(extract_arg(line)));
        } else if line == "@pagebreak" || line == "@pagebreak()" {
            flush_para(&mut para_buf, blocks);
            blocks.push(Block::PageBreak);
        } else if line.starts_with("@circle(") || line.starts_with("@circle[") {
            flush_para(&mut para_buf, blocks);
            let (mut cx, mut cy, mut r, mut pad) = (155.0_f32, -1.0_f32, 90.0_f32, 14.0_f32);
            for (k, v) in parse_kv_block(&extract_arg(line)) {
                if let Ok(val) = v.parse::<f32>() {
                    match k.as_str() {
                        "cx" => cx = val,
                        "cy" => cy = val,
                        "r" => r = val,
                        "pad" => pad = val,
                        _ => {}
                    }
                }
            }
            blocks.push(Block::Circle { cx, cy, r, pad });
        } else if let Some((level, text)) = parse_heading(line) {
            flush_para(&mut para_buf, blocks);
            let spans = parse_inline_spans(text);
            if level == 1 && doc_title.is_none() {
                *doc_title = Some(crate::parser::markdown::plain_text(&spans));
            }
            blocks.push(Block::Heading { level, spans });
        } else if let Some((num, text)) = parse_ordered_list_item(line) {
            flush_para(&mut para_buf, blocks);
            blocks.push(Block::ListItem { ordered: true, index: num, spans: parse_inline_spans(text) });
        } else if let Some(text) = line.strip_prefix("- ") {
            flush_para(&mut para_buf, blocks);
            blocks.push(Block::ListItem { ordered: false, index: 0, spans: parse_inline_spans(text.trim()) });
        } else if line.starts_with("![") {
            flush_para(&mut para_buf, blocks);
            if let Some((path, alt, width)) = parse_image_line(line) {
                blocks.push(Block::Image { path, alt, width, caption: None });
            }
        } else if parse_code_fence(line).is_some() {
            flush_para(&mut para_buf, blocks);
            let lang = parse_code_fence(line).unwrap().to_string();
            let mut code_lines = Vec::new();
            i += 1;
            while i < lines.len() {
                if parse_code_fence(lines[i]).is_some() && lines[i].trim().starts_with("```") && lines[i].trim().len() == 3 {
                    break;
                }
                code_lines.push(lines[i]);
                i += 1;
            }
            blocks.push(Block::CodeBlock { lang, code: code_lines.join("\n") });
        } else if (line == "---" || line == "***" || line == "___"
            || (line.len() >= 3 && line.chars().all(|c| c == '-' || c == ' '))
            || (line.len() >= 3 && line.chars().all(|c| c == '*' || c == ' ')))
            && line.chars().filter(|&c| c == '-' || c == '*').count() >= 3
        {
            flush_para(&mut para_buf, blocks);
            blocks.push(Block::HorizontalRule);
        } else if parse_blockquote_line(line).is_some() {
            flush_para(&mut para_buf, blocks);
            let mut quote_blocks = Vec::new();
            while i < lines.len() {
                if let Some(inner) = parse_blockquote_line(lines[i]) {
                    quote_blocks.push(Block::Paragraph(parse_inline_spans(inner)));
                    i += 1;
                } else {
                    break;
                }
            }
            blocks.push(Block::Blockquote(quote_blocks));
            continue;
        } else if line.starts_with('|') && line.ends_with('|') {
            flush_para(&mut para_buf, blocks);
            let mut headers: Option<Vec<Vec<RichSpan>>> = None;
            let mut rows: Vec<Vec<Vec<RichSpan>>> = Vec::new();
            while i < lines.len() {
                let cur = lines[i].trim();
                if !cur.starts_with('|') || !cur.ends_with('|') {
                    break;
                }
                if is_table_separator(cur) {
                    i += 1;
                    continue;
                }
                if let Some(cells) = parse_table_row(cur) {
                    if headers.is_none() {
                        headers = Some(cells);
                    } else {
                        rows.push(cells);
                    }
                }
                i += 1;
            }
            if let Some(h) = headers {
                blocks.push(Block::Table { headers: h, rows });
            }
            continue;
        } else {
            if !para_buf.is_empty() {
                para_buf.push(' ');
            }
            para_buf.push_str(line);
        }
        
        i += 1;
    }
    
    flush_para(&mut para_buf, blocks);
    visited.remove(&canonical);
    Ok(())
}
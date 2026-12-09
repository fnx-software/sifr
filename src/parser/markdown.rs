use super::RichSpan;

use unicode_bidi::{bidi_class, BidiClass};

/// Unicode first-strong paragraph direction. Digits, punctuation and combining
/// marks are ignored unless Unicode assigns the character a strong bidi class.
pub fn first_strong_direction(spans: &[RichSpan]) -> Option<bool> {
    for c in spans.iter().flat_map(|span| span.text.chars()) {
        match bidi_class(c) {
            BidiClass::R | BidiClass::AL => return Some(true),
            BidiClass::L => return Some(false),
            _ => {}
        }
    }
    None
}

pub fn detect_rtl(spans: &[RichSpan], forced_dir: Option<&str>) -> bool {
    resolve_direction(spans, forced_dir, false)
}

/// Auto paragraphs with no strong character inherit document direction.
/// Preserve the public detect_rtl helper's historical LTR default.
pub(crate) fn resolve_direction(spans: &[RichSpan], forced_dir: Option<&str>, fallback_rtl: bool) -> bool {
    match forced_dir {
        Some(d) if d.eq_ignore_ascii_case("rtl") => true,
        Some(d) if d.eq_ignore_ascii_case("ltr") => false,
        _ => first_strong_direction(spans).unwrap_or(fallback_rtl),
    }
}

pub fn plain_text(spans: &[RichSpan]) -> String {
    let mut s = String::new();
    for sp in spans {
        s.push_str(&sp.text);
    }
    s
}

/// Parse inline formatting: *bold*, _italic_, ~~strike~~, `code`, [text](url)
pub fn parse_inline_spans(input: &str) -> Vec<RichSpan> {
    let mut spans: Vec<RichSpan> = Vec::new();
    let mut buf = String::new();
    let chars: Vec<char> = input.chars().collect();
    let n = chars.len();
    let mut i = 0;

    let flush = |buf: &mut String, out: &mut Vec<RichSpan>| {
        if !buf.is_empty() {
            out.push(RichSpan::plain(std::mem::take(buf)));
        }
    };

    while i < n {
        // Link: [text](url)
        if chars[i] == '[' && i + 1 < n {
            if let Some(close_bracket) = chars[i + 1..].iter().position(|&c| c == ']') {
                let cb = i + 1 + close_bracket;
                if cb + 1 < n && chars[cb + 1] == '(' {
                    if let Some(close_paren) = chars[cb + 2..].iter().position(|&c| c == ')') {
                        let cp = cb + 2 + close_paren;
                        let text: String = chars[i + 1..cb].iter().collect();
                        let url: String = chars[cb + 2..cp].iter().collect();
                        flush(&mut buf, &mut spans);
                        spans.push(RichSpan {
                            text,
                            bold: false,
                            italic: false,
                            strikethrough: false,
                            code: false,
                            link: Some(url),
                            foreground: None,
                        });
                        i = cp + 1;
                        continue;
                    }
                }
            }
        }

        // Strikethrough: ~~text~~
        if i + 1 < n && chars[i] == '~' && chars[i + 1] == '~' {
            if let Some(end) = (i + 2..n.saturating_sub(1)).find(|&j| chars[j] == '~' && chars[j + 1] == '~') {
                if end > i + 2 {
                    flush(&mut buf, &mut spans);
                    let inner: String = chars[i + 2..end].iter().collect();
                    spans.push(RichSpan {
                        text: inner,
                        bold: false,
                        italic: false,
                        strikethrough: true,
                        code: false,
                        link: None,
                            foreground: None,
                    });
                    i = end + 2;
                    continue;
                }
            }
        }

        // Inline code: `code`
        if chars[i] == '`' {
            if let Some(end) = chars[i + 1..n].iter().position(|&c| c == '`') {
                if end > 0 {
                    flush(&mut buf, &mut spans);
                    let inner: String = chars[i + 1..i + 1 + end].iter().collect();
                    spans.push(RichSpan {
                        text: inner,
                        bold: false,
                        italic: false,
                        strikethrough: false,
                        code: true,
                        link: None,
                            foreground: None,
                    });
                    i = i + 1 + end + 1;
                    continue;
                }
            }
        }

        // Preserve legacy Sifr combined emphasis: _*text*_ and *_text_*.
        if i + 1 < n && ((chars[i] == '_' && chars[i + 1] == '*')
            || (chars[i] == '*' && chars[i + 1] == '_'))
        {
            let a = chars[i + 1];
            let b = chars[i];
            if let Some(end) = (i + 2..n.saturating_sub(1)).find(|&j| chars[j] == a && chars[j + 1] == b) {
                if end > i + 2 {
                    flush(&mut buf, &mut spans);
                    let mut span = RichSpan::plain(chars[i + 2..end].iter().collect::<String>());
                    span.bold = true;
                    span.italic = true;
                    spans.push(span);
                    i = end + 2;
                    continue;
                }
            }
        }

        // Bold+Italic: ***text*** or ___text___
        if i + 2 < n
            && ((chars[i] == '*' && chars[i + 1] == '*' && chars[i + 2] == '*')
                || (chars[i] == '_' && chars[i + 1] == '_' && chars[i + 2] == '_'))
        {
            let mark = chars[i];
            if let Some(end) = (i + 3..n.saturating_sub(2)).find(|&j| {
                chars[j] == mark && chars[j + 1] == mark && chars[j + 2] == mark
            }) {
                if end > i + 3 {
                    flush(&mut buf, &mut spans);
                    let inner: String = chars[i + 3..end].iter().collect();
                    spans.push(RichSpan {
                        text: inner,
                        bold: true,
                        italic: true,
                        strikethrough: false,
                        code: false,
                        link: None,
                            foreground: None,
                    });
                    i = end + 3;
                    continue;
                }
            }
        }

        // Bold: **text** or __text__
        if i + 1 < n
            && ((chars[i] == '*' && chars[i + 1] == '*')
                || (chars[i] == '_' && chars[i + 1] == '_'))
        {
            let mark = chars[i];
            if let Some(end) = (i + 2..n.saturating_sub(1)).find(|&j| chars[j] == mark && chars[j + 1] == mark) {
                if end > i + 2 {
                    flush(&mut buf, &mut spans);
                    let inner: String = chars[i + 2..end].iter().collect();
                    spans.push(RichSpan {
                        text: inner,
                        bold: true,
                        italic: false,
                        strikethrough: false,
                        code: false,
                        link: None,
                            foreground: None,
                    });
                    i = end + 2;
                    continue;
                }
            }
        }

        // Legacy Sifr bold: *text*; italic: _text_.
        if (chars[i] == '*' || chars[i] == '_') && i + 1 < n && !chars[i + 1].is_whitespace() {
            let mark = chars[i];
            if mark == '_' && i > 0 && !chars[i - 1].is_whitespace() && !matches!(chars[i - 1], '(' | '[' | '"' | '،') {
                buf.push(chars[i]);
                i += 1;
                continue;
            }
            if let Some(end) = chars[i + 1..n].iter().position(|&c| c == mark) {
                if end > 0 {
                    flush(&mut buf, &mut spans);
                    let inner: String = chars[i + 1..i + 1 + end].iter().collect();
                    spans.push(RichSpan {
                        text: inner,
                        bold: mark == '*',
                        italic: mark == '_',
                        strikethrough: false,
                        code: false,
                        link: None,
                            foreground: None,
                    });
                    i = i + 1 + end + 1;
                    continue;
                }
            }
        }

        buf.push(chars[i]);
        i += 1;
    }
    flush(&mut buf, &mut spans);
    if spans.is_empty() {
        spans.push(RichSpan::plain(""));
    }
    spans
}

pub fn parse_heading(line: &str) -> Option<(u8, &str)> {
    let hashes = line.bytes().take_while(|&b| b == b'#').count();
    if (1..=6).contains(&hashes) && line.as_bytes().get(hashes) == Some(&b' ') {
        Some((hashes as u8, line[hashes + 1..].trim()))
    } else {
        None
    }
}

pub fn parse_ordered_list_item(line: &str) -> Option<(usize, &str)> {
    let dot_pos = line.find(". ")?;
    if dot_pos == 0 {
        return None;
    }
    let num_part = &line[..dot_pos];
    if !num_part.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    let num = num_part.parse::<usize>().ok()?;
    Some((num, line[dot_pos + 2..].trim()))
}

pub fn parse_table_row(line: &str) -> Option<Vec<Vec<RichSpan>>> {
    let trimmed = line.trim();
    if trimmed.len() < 2 || !trimmed.starts_with('|') || !trimmed.ends_with('|') {
        return None;
    }
    let inner = &trimmed[1..trimmed.len() - 1];
    let cells: Vec<Vec<RichSpan>> = inner
        .split('|')
        .map(|c| parse_inline_spans(c.trim()))
        .collect();
    if cells.is_empty() {
        None
    } else {
        Some(cells)
    }
}

pub fn is_table_separator(line: &str) -> bool {
    let trimmed = line.trim();
    if trimmed.len() < 2 || !trimmed.starts_with('|') || !trimmed.ends_with('|') {
        return false;
    }
    trimmed[1..trimmed.len() - 1]
        .split('|')
        .all(|c| {
            let t = c.trim();
            !t.is_empty() && t.chars().all(|ch| ch == '-' || ch == ':' || ch.is_whitespace())
        })
}

pub fn parse_blockquote_line(line: &str) -> Option<&str> {
    let trimmed = line.trim_start();
    trimmed.strip_prefix("> ").or_else(|| trimmed.strip_prefix('>')).map(|s| s.trim())
}

/// Markdown image with optional width in points and optional visible caption.
/// ![alt](local.png "180") {caption="Caption"}
pub(crate) fn parse_image_spec(line: &str) -> Option<(String, String, Option<f32>, Option<String>)> {
    let trimmed = line.trim().strip_prefix("![")?;
    let close = trimmed.find("](")?;
    let alt = trimmed[..close].to_string();
    let rest = &trimmed[close + 2..];
    let paren = rest.find(')')?;
    let inner = rest[..paren].trim();
    let tail = rest[paren + 1..].trim();
    let (path, width) = if inner.ends_with('"') {
        let start = inner[..inner.len() - 1].rfind('"')?;
        let width = inner[start + 1..inner.len() - 1].parse::<f32>().ok()?;
        if !width.is_finite() || width <= 0.0 { return None; }
        (inner[..start].trim(), Some(width))
    } else { (inner, None) };
    if path.is_empty() { return None; }
    let caption = if tail.is_empty() { None } else {
        Some(tail.strip_prefix("{caption=\"")?.strip_suffix("\"}")?.to_owned())
    };
    Some((path.to_owned(), alt, width, caption))
}

pub fn parse_image_line(line: &str) -> Option<(String, String, Option<f32>)> {
    parse_image_spec(line).map(|(path, alt, width, _)| (path, alt, width))
}

pub fn parse_code_fence(line: &str) -> Option<&str> {
    let trimmed = line.trim();
    if !trimmed.starts_with("```") {
        return None;
    }
    Some(trimmed[3..].trim())
}

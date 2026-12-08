use cosmic_text::{Attrs, Buffer, Family, FontSystem, Metrics, Shaping, Style, Weight};
use crate::parser::{Block, LoadedDoc, RichSpan, detect_rtl, first_strong_direction};

pub struct CircleObstacle {
    pub cx: f32,
    pub cy: f32,
    pub r: f32,
    pub padding: f32,
}

impl CircleObstacle {
    pub fn available_span(&self, y: f32, line_h: f32, margin: f32, page_w: f32) -> (f32, f32) {
        let eff_r = self.r + self.padding;
        let y_sample = self.cy.clamp(y, y + line_h);
        let dy = (y_sample - self.cy).abs();
        if dy >= eff_r {
            return (margin, page_w - margin);
        }
        let dx = (eff_r * eff_r - dy * dy).sqrt();
        let space_right = (page_w - margin) - (self.cx + dx);
        let space_left = (self.cx - dx) - margin;
        if space_right >= space_left && space_right >= 80.0 {
            ((self.cx + dx).max(margin), page_w - margin)
        } else if space_left >= 80.0 {
            (margin, (self.cx - dx).min(page_w - margin))
        } else {
            (margin, margin)
        }
    }
}

#[derive(Clone)]
pub enum DrawCmd {
    Rect { x: f32, y: f32, w: f32, h: f32, color: [u8; 3] },
    Circle { cx: f32, cy: f32, r: f32, color: [u8; 3] },
    RichLine {
        spans: Vec<RichSpan>,
        x_start: f32,
        x_end: f32,
        y: f32,
        font_size: f32,
        line_height: f32,
        color: [u8; 3],
        rtl: bool,
    },
}

pub struct PositionedGlyph {
    pub font_id: cosmic_text::fontdb::ID,
    pub font_size: f32,
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub glyph_id: u16,
    pub start: usize,
    pub end: usize,
}

fn make_attrs(font_family: Option<&str>) -> Attrs<'_> {
    match font_family {
        Some(name) if !name.trim().is_empty() => Attrs::new().family(Family::Name(name.trim())),
        _ => Attrs::new(),
    }
}

pub fn span_attrs<'a>(base: &Attrs<'a>, bold: bool, italic: bool) -> Attrs<'a> {
    let mut a = base.clone();
    if bold {
        a = a.weight(Weight::BOLD);
    }
    if italic {
        a = a.style(Style::Italic);
    }
    a
}

pub fn measure_rich_width(
    font_system: &mut FontSystem,
    spans: &[RichSpan],
    font_size: f32,
    line_height: f32,
    font_family: Option<&str>,
) -> f32 {
    let base = make_attrs(font_family);
    let mut buf = Buffer::new(font_system, Metrics::new(font_size, line_height));
    let mut b = buf.borrow_with(font_system);
    b.set_size(Some(5000.0), Some(line_height * 2.0));
    let pairs: Vec<(&str, Attrs<'_>)> = spans
        .iter()
        .map(|s| (s.text.as_str(), span_attrs(&base, s.bold, s.italic)))
        .collect();
    b.set_rich_text(pairs, &base, Shaping::Advanced, None);
    b.layout_runs().next().map(|r| r.line_w).unwrap_or(0.0)
}

struct RichToken {
    parts: Vec<RichSpan>,
}

fn same_style(a: &RichSpan, b: &RichSpan) -> bool {
    a.bold == b.bold && a.italic == b.italic && a.strikethrough == b.strikethrough
        && a.code == b.code && a.link == b.link
}

/// Set the base direction of each independently shaped line, including
/// continuation lines whose first strong character differs from the paragraph.
pub(crate) fn directional_spans(spans: &[RichSpan], rtl: bool) -> Vec<RichSpan> {
    if first_strong_direction(spans) == Some(rtl) {
        return spans.to_vec();
    }
    let mut directed = Vec::with_capacity(spans.len() + 1);
    directed.push(RichSpan::plain(if rtl { "\u{200f}" } else { "\u{200e}" }));
    directed.extend_from_slice(spans);
    directed
}

fn spans_to_tokens(spans: &[RichSpan]) -> Vec<RichToken> {
    let mut tokens = Vec::new();
    let mut current: Vec<RichSpan> = Vec::new();
    for sp in spans {
        for ch in sp.text.chars() {
            if ch.is_whitespace() {
                if !current.is_empty() {
                    tokens.push(RichToken { parts: std::mem::take(&mut current) });
                }
            } else if let Some(last) = current.last_mut() {
                if same_style(last, sp) {
                    last.text.push(ch);
                } else {
                    current.push(RichSpan { text: ch.to_string(), ..sp.clone() });
                }
            } else {
                current.push(RichSpan { text: ch.to_string(), ..sp.clone() });
            }
        }
    }
    if !current.is_empty() {
        tokens.push(RichToken { parts: current });
    }
    tokens
}

fn tokens_to_line_spans(tokens: &[RichToken]) -> Vec<RichSpan> {
    let mut out: Vec<RichSpan> = Vec::new();
    for (idx, tok) in tokens.iter().enumerate() {
        if idx > 0 {
            if let Some(last) = out.last_mut() {
                if same_style(last, &RichSpan::plain("")) {
                    last.text.push(' ');
                } else {
                    out.push(RichSpan { text: " ".to_string(), bold: false, italic: false, strikethrough: false, code: false, link: None });
                }
            }
        }
        for part in &tok.parts {
            if let Some(last) = out.last_mut() {
                if same_style(last, part) {
                    last.text.push_str(&part.text);
                    continue;
                }
            }
            out.push(part.clone());
        }
    }
    out
}

pub fn layout_pages(doc: &LoadedDoc, font_system: &mut FontSystem) -> Vec<Vec<DrawCmd>> {
    let theme = &doc.theme;
    let (page_w, page_h) = theme.page_dimensions();
    let font_family = theme.font_family.as_deref();
    let max_y = page_h - theme.margin;
    let mut pages: Vec<Vec<DrawCmd>> = Vec::new();
    
    let mut cmds: Vec<DrawCmd> = vec![DrawCmd::Rect {
        x: 0.0, y: 0.0, w: page_w, h: page_h, color: theme.page_bg,
    }];
    let mut cursor_y = theme.margin;
    let mut obstacles: Vec<CircleObstacle> = Vec::new();
    
    let push_new_page = |pages: &mut Vec<Vec<DrawCmd>>,
                         cmds: &mut Vec<DrawCmd>,
                         cursor_y: &mut f32,
                         obstacles: &mut Vec<CircleObstacle>| {
        pages.push(std::mem::take(cmds));
        cmds.push(DrawCmd::Rect { x: 0.0, y: 0.0, w: page_w, h: page_h, color: theme.page_bg });
        *cursor_y = theme.margin;
        obstacles.clear();
    };
    
    let mut layout_wrapped_spans = |spans: &[RichSpan],
                                    left_pad: f32,
                                    right_pad: f32,
                                    fsize: f32,
                                    lh: f32,
                                    col: [u8; 3],
                                    rtl: bool,
                                    after_gap: f32,
                                    pages: &mut Vec<Vec<DrawCmd>>,
                                    cmds: &mut Vec<DrawCmd>,
                                    cursor_y: &mut f32,
                                    obstacles: &mut Vec<CircleObstacle>| {
        let tokens = spans_to_tokens(spans);
        let mut idx = 0;
        while idx < tokens.len() {
            if *cursor_y + lh > max_y {
                push_new_page(pages, cmds, cursor_y, obstacles);
            }
            let (mut x_start, mut x_end) = (theme.margin + left_pad, page_w - theme.margin - right_pad);
            for obs in obstacles.iter() {
                let (s, e) = obs.available_span(*cursor_y, lh, theme.margin, page_w);
                x_start = x_start.max(s + left_pad);
                x_end = x_end.min(e - right_pad);
            }
            let avail_w = x_end - x_start;
            if avail_w < 20.0 && !obstacles.is_empty() {
                *cursor_y += lh;
                continue;
            }
            let mut end = idx + 1;
            while end <= tokens.len() {
                let candidate = tokens_to_line_spans(&tokens[idx..end]);
                let directed = directional_spans(&candidate, rtl);
                let w = measure_rich_width(font_system, &directed, fsize, lh, font_family);
                if w > avail_w && end > idx + 1 {
                    end -= 1;
                    break;
                }
                if end == tokens.len() {
                    break;
                }
                end += 1;
            }
            let line_spans = tokens_to_line_spans(&tokens[idx..end]);
            cmds.push(DrawCmd::RichLine {
                spans: line_spans,
                x_start,
                x_end,
                y: *cursor_y,
                font_size: fsize,
                line_height: lh,
                color: col,
                rtl,
            });
            *cursor_y += lh;
            idx = end;
        }
        *cursor_y += after_gap;
    };
    
    for block in &doc.blocks {
        match block {
            Block::PageBreak => {
                if cursor_y > theme.margin + 1.0 {
                    push_new_page(&mut pages, &mut cmds, &mut cursor_y, &mut obstacles);
                }
            }
            Block::Heading { level, spans } => {
                let (h_size, h_lh, col) = match level {
                    1 => (theme.font_size + 11.0, theme.line_height + 12.0, theme.accent_color),
                    2 => (theme.font_size + 7.0, theme.line_height + 8.0, theme.accent_color),
                    3 => (theme.font_size + 4.0, theme.line_height + 5.0, theme.text_color),
                    4 => (theme.font_size + 2.0, theme.line_height + 3.0, theme.text_color),
                    _ => (theme.font_size + 0.5, theme.line_height + 1.0, theme.accent_color),
                };
                if cursor_y + h_lh + 14.0 > max_y {
                    push_new_page(&mut pages, &mut cmds, &mut cursor_y, &mut obstacles);
                }
                let rtl = crate::parser::detect_rtl(spans, theme.dir.as_deref());
                let bold_spans: Vec<RichSpan> = spans
                    .iter()
                    .map(|s| RichSpan { text: s.text.clone(), bold: true, italic: s.italic, strikethrough: s.strikethrough, code: s.code, link: s.link.clone() })
                    .collect();
                layout_wrapped_spans(
                    &bold_spans, 0.0, 0.0, h_size, h_lh, col, rtl,
                    if *level == 1 { 4.0 } else { 6.0 },
                    &mut pages, &mut cmds, &mut cursor_y, &mut obstacles,
                );
                if *level == 1 {
                    cmds.push(DrawCmd::Rect {
                        x: theme.margin,
                        y: cursor_y,
                        w: page_w - 2.0 * theme.margin,
                        h: 2.0,
                        color: theme.accent_color,
                    });
                    cursor_y += 14.0;
                }
            }
            Block::Paragraph(spans) => {
                let rtl = crate::parser::detect_rtl(spans, theme.dir.as_deref());
                layout_wrapped_spans(
                    spans, 0.0, 0.0, theme.font_size, theme.line_height, theme.text_color, rtl, 9.0,
                    &mut pages, &mut cmds, &mut cursor_y, &mut obstacles,
                );
            }
            Block::ListItem { ordered, index, spans } => {
                if cursor_y + theme.line_height > max_y {
                    push_new_page(&mut pages, &mut cmds, &mut cursor_y, &mut obstacles);
                }
                let rtl = crate::parser::detect_rtl(spans, theme.dir.as_deref());
                let marker = if *ordered { format!("{index}.") } else { "•".to_string() };
                let (m_start, m_end) = if rtl {
                    (page_w - theme.margin - 22.0, page_w - theme.margin)
                } else {
                    (theme.margin, theme.margin + 22.0)
                };
                cmds.push(DrawCmd::RichLine {
                    spans: vec![RichSpan { text: marker, bold: true, italic: false, strikethrough: false, code: false, link: None }],
                    x_start: m_start,
                    x_end: m_end,
                    y: cursor_y,
                    font_size: theme.font_size,
                    line_height: theme.line_height,
                    color: theme.accent_color,
                    rtl,
                });
                let (l_pad, r_pad) = if rtl { (0.0, 24.0) } else { (24.0, 0.0) };
                layout_wrapped_spans(
                    spans, l_pad, r_pad, theme.font_size, theme.line_height, theme.text_color, rtl, 4.0,
                    &mut pages, &mut cmds, &mut cursor_y, &mut obstacles,
                );
            }
            Block::Circle { cx, cy, r, pad } => {
                let actual_cy = if *cy < 0.0 { cursor_y + *r + 10.0 } else { *cy };
                cmds.push(DrawCmd::Circle { cx: *cx, cy: actual_cy, r: *r, color: theme.shape_color });
                obstacles.push(CircleObstacle { cx: *cx, cy: actual_cy, r: *r, padding: *pad });
            }
            Block::StatBlock { id } => {
                if let Some(m) = doc.monsters.get(id) {
                    for obs in &obstacles {
                        if cursor_y < obs.cy + obs.r + obs.padding {
                            cursor_y = obs.cy + obs.r + obs.padding + 16.0;
                        }
                    }
                    let card_h = 152.0;
                    if cursor_y + card_h > max_y {
                        push_new_page(&mut pages, &mut cmds, &mut cursor_y, &mut obstacles);
                    }
                    let card_x = theme.margin;
                    let card_w = page_w - 2.0 * theme.margin;
                    let pad = 14.0;
                    cmds.push(DrawCmd::Rect { x: card_x, y: cursor_y, w: card_w, h: card_h, color: theme.card_bg });
                    cmds.push(DrawCmd::Rect { x: card_x, y: cursor_y, w: card_w, h: 3.5, color: theme.accent_color });
                    cmds.push(DrawCmd::Rect { x: card_x, y: cursor_y + card_h - 3.5, w: card_w, h: 3.5, color: theme.accent_color });
                    let mut cy = cursor_y + 14.0;
                    let rows = [
                        (m.name.clone(), true, false, theme.font_size + 4.0, theme.accent_color),
                        (m.kind.clone(), false, true, theme.font_size - 1.5, theme.text_color),
                        (format!("AC: {}   |   HP: {}", m.ac, m.hp), true, false, theme.font_size - 0.5, theme.accent_color),
                        (m.stats.clone(), false, false, theme.font_size - 2.0, theme.text_color),
                        (m.action.clone(), false, false, theme.font_size - 1.0, theme.text_color),
                    ];
                    for (txt, bold, italic, sz, col) in rows {
                        let sp = vec![RichSpan { text: txt, bold, italic, ..RichSpan::plain("") }];
                        let rtl = detect_rtl(&sp, theme.dir.as_deref());
                        cmds.push(DrawCmd::RichLine { spans: sp, x_start: card_x + pad, x_end: card_x + card_w - pad, y: cy, font_size: sz, line_height: theme.line_height, color: col, rtl });
                        cy += 24.0;
                    }
                    cursor_y += card_h + 18.0;
                }
            }
            Block::Image { path: _, alt: _, width: _, caption: _ } => {
                // TODO: Implement image rendering
                // For now, skip
            }
            Block::CodeBlock { lang: _, code: _ } => {
                // TODO: Implement code block rendering
                // For now, skip
            }
            Block::Table { headers: _, rows: _ } => {
                // TODO: Implement table rendering
                // For now, skip
            }
            Block::Blockquote(_inner) => {
                // TODO: Implement blockquote rendering
                // For now, skip
            }
            Block::HorizontalRule => {
                // TODO: Implement horizontal rule rendering
                // For now, skip
            }
            Block::PluginBlock { plugin_name: _, data: _ } => {
                // TODO: Implement plugin block rendering
                // For now, skip
            }
        }
    }
    pages.push(cmds);
    pages
}

use std::borrow::Cow;
use std::collections::HashMap;
use cosmic_text::{Align, Attrs, Buffer, Family, FontSystem, Metrics, Shaping, Style, Weight, Wrap};
use crate::parser::{RichSpan, first_strong_direction};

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


pub(super) struct RichToken {
    parts: Vec<RichSpan>,
}

fn same_style(a: &RichSpan, b: &RichSpan) -> bool {
    a.bold == b.bold && a.italic == b.italic && a.strikethrough == b.strikethrough
        && a.code == b.code && a.link == b.link && a.foreground == b.foreground
}

/// Set the base direction of each independently shaped line, including
/// continuation lines whose first strong character differs from the paragraph.
fn directional_spans(spans: &[RichSpan], rtl: bool) -> Cow<'_, [RichSpan]> {
    if first_strong_direction(spans) == Some(rtl) {
        return Cow::Borrowed(spans);
    }
    let mut directed = Vec::with_capacity(spans.len() + 1);
    directed.push(RichSpan::plain(if rtl { "\u{200f}" } else { "\u{200e}" }));
    directed.extend_from_slice(spans);
    Cow::Owned(directed)
}

pub(super) fn spans_to_tokens(spans: &[RichSpan]) -> Vec<RichToken> {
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
                    current.push(RichSpan { text: ch.to_string(), bold: sp.bold, italic: sp.italic, strikethrough: sp.strikethrough, code: sp.code, link: sp.link.clone(), foreground: sp.foreground });
                }
            } else {
                current.push(RichSpan { text: ch.to_string(), bold: sp.bold, italic: sp.italic, strikethrough: sp.strikethrough, code: sp.code, link: sp.link.clone(), foreground: sp.foreground });
            }
        }
    }
    if !current.is_empty() {
        tokens.push(RichToken { parts: current });
    }
    tokens
}

pub(super) fn tokens_to_line_spans(tokens: &[RichToken]) -> Vec<RichSpan> {
    let mut out: Vec<RichSpan> = Vec::new();
    for (idx, tok) in tokens.iter().enumerate() {
        if idx > 0 {
            if let Some(last) = out.last_mut() {
                if same_style(last, &RichSpan::plain("")) {
                    last.text.push(' ');
                } else {
                    let mut space = RichSpan::plain(" ");
                    if let Some(next) = tok.parts.first() {
                        if same_style(last, next) && (last.strikethrough || last.link.is_some() || last.code) {
                            space = RichSpan { text: " ".into(), ..last.clone() };
                        }
                    }
                    out.push(space);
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


/// Shape a single line without a second wrapping pass or artificial width cap.
/// Align left inside the buffer; the caller positions the line in page space.
pub(crate) fn prepare_line(
    buffer: &mut Buffer,
    font_system: &mut FontSystem,
    spans: &[RichSpan],
    font_size: f32,
    line_height: f32,
    font_family: Option<&str>,
    rtl: bool,
) {
    let directed = directional_spans(spans, rtl);
    let base = make_attrs(font_family);
    let mut b = buffer.borrow_with(font_system);
    b.set_wrap(Wrap::None);
    b.set_metrics_and_size(Metrics::new(font_size, line_height), None, None);
    b.set_rich_text(
        directed.iter().enumerate().map(|(index, span)| {
            let attrs = span_attrs(&base, span.bold, span.italic);
            let attrs = if span.code { attrs.family(Family::Monospace) } else { attrs };
            let attrs = if let Some([r, g, b]) = span.foreground {
                attrs.color(cosmic_text::Color::rgb(r, g, b))
            } else { attrs };
            let attrs = if span.strikethrough || span.link.is_some() {
                // Metadata 0 means no decoration. Preserve original span index
                // even when a leading directional mark was inserted.
                attrs.metadata(index + 1 - (directed.len() - spans.len()))
            } else { attrs };
            (span.text.as_str(), attrs)
        }),
        &base,
        Shaping::Advanced,
        Some(Align::Left),
    );
}

pub fn measure_rich_width(
    font_system: &mut FontSystem,
    spans: &[RichSpan],
    font_size: f32,
    line_height: f32,
    font_family: Option<&str>,
) -> f32 {
    let mut buffer = Buffer::new(font_system, Metrics::new(font_size, line_height));
    let rtl = first_strong_direction(spans).unwrap_or(false);
    prepare_line(&mut buffer, font_system, spans, font_size, line_height, font_family, rtl);
    width(&mut buffer, font_system)
}

fn width(buffer: &mut Buffer, font_system: &mut FontSystem) -> f32 {
    buffer.borrow_with(font_system).layout_runs().map(|run| run.line_w).fold(0.0, f32::max)
}

const MAX_CACHE_ENTRIES: usize = 4096;
const MAX_KEY_BYTES: usize = 1024;

#[derive(PartialEq, Eq, Hash)]
struct WidthKey {
    size: u32,
    height: u32,
    rtl: bool,
    spans: Vec<RichSpan>,
}

/// Per-document bounded cache. Font family is constant for this instance;
/// exact float bits, styles and base direction are included in every key.
pub(super) struct WidthMeasurer<'a> {
    buffer: Buffer,
    font_family: Option<&'a str>,
    cache: HashMap<WidthKey, f32>,
    #[cfg(test)]
    misses: usize,
}

impl<'a> WidthMeasurer<'a> {
    pub(super) fn new(font_system: &mut FontSystem, font_family: Option<&'a str>) -> Self {
        Self {
            buffer: Buffer::new(font_system, Metrics::new(12.0, 18.0)),
            font_family,
            cache: HashMap::new(),
            #[cfg(test)]
            misses: 0,
        }
    }

    pub(super) fn decorations(
        &mut self, font_system: &mut FontSystem, spans: &[RichSpan],
        size: f32, height: f32, rtl: bool, start: f32, end: f32, y: f32, color: [u8; 3],
    ) -> Vec<super::DrawCmd> {
        use super::DrawCmd;
        prepare_line(&mut self.buffer, font_system, spans, size, height, self.font_family, rtl);
        let mut decorations = Vec::new();
        for run in self.buffer.borrow_with(font_system).layout_runs() {
            let x = if rtl { end - run.line_w } else { start };
            let mut segments = Vec::<(usize, f32, f32)>::new();
            for glyph in run.glyphs {
                if glyph.metadata == 0 || glyph.w <= 0.0 { continue; }
                let a = (x + glyph.x).max(start);
                let b = (x + glyph.x + glyph.w).min(end);
                if b > a { segments.push((glyph.metadata - 1, a, b)); }
            }
            segments.sort_by(|a, b| a.1.total_cmp(&b.1));
            let mut merged: Vec<(usize, f32, f32)> = Vec::new();
            for (index, a, b) in segments {
                if let Some(last) = merged.last_mut() {
                    if last.0 == index && a <= last.2 + 0.5 {
                        last.2 = last.2.max(b);
                        continue;
                    }
                }
                merged.push((index, a, b));
            }
            for (index, a, b) in merged {
                let Some(span) = spans.get(index) else { continue; };
                let color=span.foreground.unwrap_or(color);
                let thickness = (size / 18.0).max(0.5);
                let baseline = y + run.line_y;
                if span.strikethrough {
                    decorations.push(DrawCmd::Rect {
                        x: a, y: (baseline - size * 0.3).max(y), w: b - a, h: thickness, color,
                    });
                }
                if let Some(url) = span.link.as_deref().filter(|url| super::safe_external_link(url) || url.starts_with('#')) {
                    decorations.push(DrawCmd::Rect {
                        x: a, y: (baseline + 1.0).min(y + height - thickness), w: b - a, h: thickness, color,
                    });
                    decorations.push(DrawCmd::Link { x: a, y, w: b - a, h: height, url: url.to_owned() });
                }
            }
        }
        decorations
    }

    pub(super) fn measure(
        &mut self, font_system: &mut FontSystem, spans: &[RichSpan],
        size: f32, height: f32, rtl: bool,
    ) -> f32 {
        let key = (spans.len() <= 32 && spans.iter().map(|s| s.text.len() + s.link.as_ref().map_or(0, String::len)).sum::<usize>() <= MAX_KEY_BYTES)
            .then(|| WidthKey { size: size.to_bits(), height: height.to_bits(), rtl, spans: spans.to_vec() });
        if let Some(value) = key.as_ref().and_then(|key| self.cache.get(key)) {
            return *value;
        }
        #[cfg(test)]
        { self.misses += 1; }
        prepare_line(&mut self.buffer, font_system, spans, size, height, self.font_family, rtl);
        let value = width(&mut self.buffer, font_system);
        if let Some(key) = key {
            if self.cache.len() < MAX_CACHE_ENTRIES {
                self.cache.insert(key, value);
            }
        }
        value
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cache_hits_preserve_metrics_and_direction() {
        let mut fonts = FontSystem::new();
        let mut measurer = WidthMeasurer::new(&mut fonts, None);
        let spans = [RichSpan::plain("Hello العربية")];
        let first = measurer.measure(&mut fonts, &spans, 12.0, 18.0, false);
        assert_eq!(first, measurer.measure(&mut fonts, &spans, 12.0, 18.0, false));
        assert_eq!(measurer.misses, 1);
        measurer.measure(&mut fonts, &spans, 12.0, 18.0, true);
        measurer.measure(&mut fonts, &spans, 14.0, 18.0, false);
        assert_eq!(measurer.misses, 3);
    }

    #[test]
    fn measurement_has_no_5000_point_truncation() {
        let mut fonts = FontSystem::new();
        let spans = [RichSpan::plain("W".repeat(2000))];
        let value = measure_rich_width(&mut fonts, &spans, 12.0, 18.0, None);
        assert!(value > 5000.0, "width: {value}");
    }
}

//! Paged toc implementation.
use std::collections::HashMap;
use crate::parser::{RichSpan,TocEntry};
use crate::layout::{DrawCmd,flow::{LineStyle,PageFlow},line_break::INITIAL_HINT,text::spans_to_tokens};

impl PageFlow<'_, '_> {
    pub(in crate::layout) fn toc(
        &mut self, title: &str, entries: &[TocEntry], pages: &HashMap<String, u64>, initial: u64,
    ) -> Result<(), String> {
        self.clear_floats();
        let title_spans = vec![RichSpan::plain(title)];
        self.heading(2, &title_spans)?;
        let rtl = self.paragraph_rtl(&title_spans);
        let number_style = LineStyle { size: self.theme.font_size, height: self.theme.line_height,
            color: self.theme.accent_color, rtl: false };
        for entry in entries {
            let number = vec![RichSpan::plain(pages.get(&entry.anchor).copied().unwrap_or(initial).to_string())];
            let number_width = self.measure.measure(self.fonts, &number, number_style.size, number_style.height, false);
            let indent = (entry.level.saturating_sub(1) as f32) * 12.0;
            let spans = vec![RichSpan::plain(&entry.title)];
            let style = self.line_style(&spans);
            let width = self.column_width() - indent - number_width - 14.0;
            if width <= 0.0 { return Err("TOC entry has insufficient width".into()); }
            let tokens = spans_to_tokens(&spans);
            let mut index = 0;
            let mut hint = INITIAL_HINT;
            let mut lines = Vec::new();
            while index < tokens.len() {
                let (next, line) = self.fit(&tokens, index, width, style, hint)
                    .ok_or("TOC contains an unbreakable heading wider than its text area")?;
                lines.push(line);
                hint = next - index;
                index = next;
            }
            self.ensure_room(lines.len().max(1) as f32 * style.height + 4.0)?;
            let (left, right) = self.column_bounds();
            let (a, b, number_x) = if rtl {
                (left + number_width + 14.0, right - indent, left)
            } else {
                (left + indent, right - number_width - 14.0, right - number_width)
            };
            let top = self.y;
            let height = lines.len().max(1) as f32 * style.height;
            self.emit(number, number_x, number_x + number_width, number_style);
            for line in lines {
                let line_width = self.measure.measure(self.fonts, &line, style.size, style.height, style.rtl);
                let (start, end) = if rtl { (b - line_width, b) } else { (a, a + line_width) };
                self.emit(line, start, end, style);
                self.y += style.height;
            }
            self.commands.push(DrawCmd::Link { x: left, y: top, w: right - left, h: height, url: format!("#{}", entry.anchor) });
            self.y += 4.0;
        }
        self.y += 9.0;
        Ok(())
    }

}

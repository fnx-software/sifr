//! Paged Markdown blocks. All measurements use the same shaper as text flow.
//! Keep table rows atomic and repeat the header on each continuation page.

use std::collections::HashMap;
use crate::parser::{detect_rtl, AccordionSpec, BarChart, Block, FloatSide, GridSpec, PlaceSpec, RichSpan, SideNoteSpec, TabSet, TocEntry};
use super::flow::{LineStyle, PageFlow};
use super::line_break::INITIAL_HINT;
use super::text::spans_to_tokens;
use super::DrawCmd;

struct Cell {
    lines: Vec<Vec<RichSpan>>,
    style: LineStyle,
}

struct Row {
    cells: Vec<Cell>,
    height: f32,
}

impl PageFlow<'_, '_> {
    pub(super) fn clear_floats(&mut self) {
        for obstacle in &self.obstacles {
            self.y = self.y.max(obstacle.bottom() + 8.0);
        }
        // These blocks are placed below the floats. No future content needs
        // to avoid a float that ended above the current flow cursor.
        self.obstacles.clear();
    }

    pub(super) fn rule(&mut self) -> Result<(), String> {
        self.clear_floats();
        self.ensure_room(15.0)?;
        let (left, right) = self.column_bounds();
        self.commands.push(DrawCmd::Rect {
            x: left, y: self.y + 6.0,
            w: right - left, h: 1.0,
            color: self.theme.accent_color,
        });
        self.y += 15.0;
        Ok(())
    }

    pub(super) fn quote(&mut self, blocks: &[Block]) -> Result<(), String> {
        self.clear_floats();
        for block in blocks {
            let Block::Paragraph(spans) = block else {
                return Err("Only paragraphs are supported inside paged blockquotes".into());
            };
            let style = self.line_style(spans);
            let tokens = spans_to_tokens(spans);
            let mut index = 0;
            let mut hint = INITIAL_HINT;
            while index < tokens.len() {
                self.ensure_room(style.height)?;
                let (start, end) = self.span(style, 12.0, 12.0);
                let (next, line) = self.fit(&tokens, index, end - start, style, hint)
                    .ok_or("Blockquote contains an unbreakable word wider than its text area")?;
                let x = if style.rtl { end + 8.0 } else { start - 10.0 };
                self.commands.push(DrawCmd::Rect {
                    x, y: self.y, w: 2.0, h: style.height, color: self.theme.accent_color,
                });
                self.emit(line, start, end, style);
                self.y += style.height;
                hint = next - index;
                index = next;
            }
            self.y += 4.0;
        }
        self.y += 5.0;
        Ok(())
    }

    pub(super) fn code_block(&mut self, lang: &str, code: &str) -> Result<(), String> {
        self.clear_floats();
        let size = self.theme.font_size * 0.85;
        let height = self.theme.line_height.max(size + 4.0);
        let style = LineStyle { size, height, color: self.theme.text_color, rtl: false };
        let available = self.column_width() - 16.0;
        // Preserve indentation and blank lines. Expand tabs to four spaces.
        // Long code lines are rejected rather than clipped or silently broken.
        for line in code.split('\n') {
            let spans = crate::parser::highlight::highlight_line(lang, &line.replace('\t', "    "));
            if self.measure.measure(self.fonts, &spans, size, height, false) > available {
                return Err("Code line exceeds the available width; break the line or reduce the font size".into());
            }
            self.ensure_room(height)?;
            let (left, right) = self.column_bounds();
            self.commands.push(DrawCmd::Rect {
                x: left, y: self.y, w: right - left,
                h: height, color: self.theme.card_bg,
            });
            self.emit(spans, left + 8.0, right - 8.0, style);
            self.y += height;
        }
        self.y += 9.0;
        Ok(())
    }

    fn measure_row(&mut self, row: &[Vec<RichSpan>], width: f32, header: bool) -> Result<Row, String> {
        let size = self.theme.font_size * 0.9;
        let height = self.theme.line_height.max(size + 3.0);
        let mut cells = Vec::with_capacity(row.len());
        let mut max_lines = 1;
        for spans in row {
            let spans: Vec<_> = spans.iter().map(|span| RichSpan {
                bold: header || span.bold,
                ..span.clone()
            }).collect();
            let style = LineStyle { size, height, color: self.theme.text_color,
                rtl: detect_rtl(&spans, self.theme.text_direction()) };
            let tokens = spans_to_tokens(&spans);
            let mut lines = Vec::new();
            let mut index = 0;
            let mut hint = INITIAL_HINT;
            while index < tokens.len() {
                let (next, line) = self.fit(&tokens, index, width - 12.0, style, hint)
                    .ok_or("Table cell contains an unbreakable word wider than its column")?;
                lines.push(line);
                hint = next - index;
                index = next;
            }
            max_lines = max_lines.max(lines.len());
            cells.push(Cell { lines, style });
        }
        Ok(Row { cells, height: max_lines as f32 * height + 12.0 })
    }

    fn draw_row(&mut self, row: &Row, width: f32, rtl: bool, header: bool) {
        let top = self.y;
        let (left, _) = self.column_bounds();
        let total = width * row.cells.len() as f32;
        if header {
            self.commands.push(DrawCmd::Rect { x: left, y: top, w: total, h: row.height, color: self.theme.card_bg });
        }
        for (index, cell) in row.cells.iter().enumerate() {
            let col = if rtl { row.cells.len() - 1 - index } else { index };
            let x = left + col as f32 * width;
            self.commands.push(DrawCmd::Rect {
                x, y: top, w: 0.6, h: row.height, color: self.theme.accent_color,
            });
            self.y = top + 6.0;
            for line in &cell.lines {
                self.emit(line.clone(), x + 6.0, x + width - 6.0, cell.style);
                self.y += cell.style.height;
            }
        }
        self.commands.push(DrawCmd::Rect {
            x: left + total - 0.6, y: top, w: 0.6, h: row.height,
            color: self.theme.accent_color,
        });
        self.commands.push(DrawCmd::Rect {
            x: left, y: top, w: total, h: 0.6, color: self.theme.accent_color,
        });
        self.commands.push(DrawCmd::Rect {
            x: left, y: top + row.height - 0.6, w: total, h: 0.6,
            color: self.theme.accent_color,
        });
        self.y = top + row.height;
    }

    pub(super) fn table(&mut self, headers: &[Vec<RichSpan>], rows: &[Vec<Vec<RichSpan>>]) -> Result<(), String> {
        self.clear_floats();
        if headers.is_empty() || rows.iter().any(|row| row.len() != headers.len()) {
            return Err("Every table row must have the same nonzero number of columns as its header".into());
        }
        let width = self.column_width() / headers.len() as f32;
        if width < 40.0 {
            return Err("Too many table columns for the page width".into());
        }
        let rtl = detect_rtl(&headers.iter().flatten().cloned().collect::<Vec<_>>(), self.theme.text_direction());
        let header = self.measure_row(headers, width, true)?;
        let capacity = self.height - 2.0 * self.theme.margin;
        if header.height > capacity {
            return Err("Table header is taller than the available page area".into());
        }
        if rows.is_empty() {
            self.ensure_room(header.height)?;
            self.draw_row(&header, width, rtl, true);
        } else {
            let mut header_drawn = false;
            for cells in rows {
                let row = self.measure_row(cells, width, false)?;
                if header.height + row.height > capacity {
                    return Err("Table row plus its repeated header is taller than the page area".into());
                }
                if !header_drawn {
                    self.ensure_room(header.height + row.height)?;
                    self.draw_row(&header, width, rtl, true);
                    header_drawn = true;
                } else if self.y + row.height > self.bottom() {
                    self.advance_flow()?;
                    self.draw_row(&header, width, rtl, true);
                }
                self.draw_row(&row, width, rtl, false);
            }
        }
        self.y += 9.0;
        Ok(())
    }

    fn box_lines(&mut self, spans: &[RichSpan], width: f32, style: LineStyle) -> Result<Vec<Vec<RichSpan>>, String> {
        let tokens = spans_to_tokens(spans);
        let mut lines = Vec::new();
        let mut index = 0;
        let mut hint = INITIAL_HINT;
        while index < tokens.len() {
            let (next, line) = self.fit(&tokens, index, width, style, hint)
                .ok_or("Box contains an unbreakable word wider than its text area")?;
            lines.push(line);
            hint = next - index;
            index = next;
        }
        Ok(lines)
    }

    pub(super) fn place_text(&mut self, spec: &PlaceSpec) -> Result<(), String> {
        spec.validate()?;
        if spec.x + spec.width > self.width || spec.y + spec.height > self.height {
            return Err("Positioned text box exceeds the physical page bounds".into());
        }
        const PAD: f32 = 8.0;
        let style = self.line_style(&spec.spans);
        let lines = self.box_lines(&spec.spans, spec.width - 2.0 * PAD, style)?;
        if lines.len() as f32 * style.height + 2.0 * PAD > spec.height {
            return Err("Positioned text does not fit its box".into());
        }
        // Explicit overlays do not reserve normal-flow space.
        let old_y = self.y;
        self.commands.push(DrawCmd::Rect { x: spec.x, y: spec.y, w: spec.width,
            h: spec.height, color: self.theme.card_bg });
        self.y = spec.y + PAD;
        for line in lines {
            self.emit(line, spec.x + PAD, spec.x + spec.width - PAD, style);
            self.y += style.height;
        }
        self.y = old_y;
        Ok(())
    }

    pub(super) fn side_note(&mut self, spec: &SideNoteSpec) -> Result<(), String> {
        spec.validate()?;
        if self.theme.margin < 64.0 {
            return Err("Side notes require a page margin of at least 64 points".into());
        }
        let side = usize::from(self.reading_order_rtl() == (spec.side == FloatSide::Start));
        let size = (self.theme.font_size * 0.7).max(8.0);
        let style = LineStyle { size, height: (size * 1.4).max(size + 2.0),
            color: self.theme.accent_color, rtl: detect_rtl(&spec.spans, self.theme.text_direction()) };
        let width = self.theme.margin - 16.0;
        let lines = self.box_lines(&spec.spans, width, style)?;
        let height = lines.len() as f32 * style.height;
        if height > self.height - 2.0 * self.theme.margin {
            return Err("Side note is taller than the available page area".into());
        }
        let mut top = self.y.max(self.note_bottom[side]);
        // Notes remain on the current page; do not silently detach them
        // from their source paragraph if the margin is full.
        if top + height > self.bottom() {
            return Err("Side note does not fit this page margin; move its directive earlier or add a page break".into());
        }
        top = top.max(self.theme.margin);
        let left = if side == 0 { 8.0 } else { self.width - self.theme.margin + 8.0 };
        let old_y = self.y;
        self.y = top;
        for line in lines {
            self.emit(line, left, left + width, style);
            self.y += style.height;
        }
        self.note_bottom[side] = self.y + 8.0;
        self.y = old_y;
        Ok(())
    }

    pub(super) fn accordion(&mut self, spec: &AccordionSpec) -> Result<(), String> {
        spec.validate()?;
        self.clear_floats();
        // Print and PNG expand every accordion; no hidden content.
        self.heading(3, &[RichSpan::plain(&spec.title)])?;
        self.wrap(&spec.spans, self.line_style(&spec.spans), 0.0, 0.0, 9.0, None)?;
        Ok(())
    }

    pub(super) fn tabs(&mut self, spec: &TabSet) -> Result<(), String> {
        spec.validate()?;
        self.clear_floats();
        self.heading(3, &[RichSpan::plain(&spec.title)])?;
        for panel in &spec.panels {
            self.heading(4, &[RichSpan::plain(&panel.title)])?;
            self.wrap(&panel.spans, self.line_style(&panel.spans), 0.0, 0.0, 9.0, None)?;
        }
        Ok(())
    }

    pub(super) fn bar_chart(&mut self, chart: &BarChart) -> Result<(), String> {
        chart.validate()?;
        self.clear_floats();
        self.heading(3, &[RichSpan::plain(&chart.title)])?;
        let maximum = chart.maximum() as f32;
        for row in &chart.rows {
            let spans = vec![RichSpan::plain(format!("{} — {}", row.label, chart.displayed_value(row.value)))];
            let style = self.line_style(&spans);
            let width = self.column_width();
            let lines = self.box_lines(&spans, width, style)?;
            let bar_height = 8.0;
            self.ensure_room(lines.len() as f32 * style.height + bar_height + 10.0)?;
            let (left, right) = self.column_bounds();
            for line in lines {
                self.emit(line, left, right, style);
                self.y += style.height;
            }
            self.commands.push(DrawCmd::Rect { x: left, y: self.y, w: width, h: bar_height, color: self.theme.card_bg });
            let bar = width * row.value as f32 / maximum;
            if bar > 0.0 {
                let x = if self.reading_order_rtl() { right - bar } else { left };
                self.commands.push(DrawCmd::Rect { x, y: self.y, w: bar, h: bar_height, color: self.theme.accent_color });
            }
            self.y += bar_height + 10.0;
        }
        Ok(())
    }

    pub(super) fn grid(&mut self, grid: &GridSpec) -> Result<(), String> {
        grid.validate()?;
        self.clear_floats();
        let columns = usize::from(grid.columns);
        let cell_width = (self.column_width() - grid.gap * (columns - 1) as f32) / columns as f32;
        const PAD: f32 = 10.0;
        if cell_width < 48.0 {
            return Err("Grid cells require at least 48 points of width".into());
        }
        let rtl = self.reading_order_rtl();
        let size = self.theme.font_size;
        let height = self.theme.line_height;
        for cells in grid.cells.chunks(columns) {
            let mut row = Vec::new();
            let mut max_lines = 1usize;
            for spans in cells {
                let style = self.line_style(spans);
                let tokens = spans_to_tokens(spans);
                let mut index = 0;
                let mut hint = INITIAL_HINT;
                let mut lines = Vec::new();
                while index < tokens.len() {
                    let (next, line) = self.fit(&tokens, index, cell_width - 2.0 * PAD, style, hint)
                        .ok_or("Grid cell contains an unbreakable word wider than its text area")?;
                    lines.push(line);
                    hint = next - index;
                    index = next;
                }
                max_lines = max_lines.max(lines.len());
                row.push((style, lines));
            }
            let row_height = max_lines as f32 * height + 2.0 * PAD;
            self.ensure_room(row_height)?;
            let (left, _) = self.column_bounds();
            let top = self.y;
            for (i, (style, lines)) in row.into_iter().enumerate() {
                let index = if rtl { columns - 1 - i } else { i };
                let x = left + index as f32 * (cell_width + grid.gap);
                self.commands.push(DrawCmd::Rect {
                    x, y: top, w: cell_width, h: row_height, color: self.theme.card_bg,
                });
                self.commands.push(DrawCmd::Rect {
                    x, y: top, w: cell_width, h: 1.5, color: self.theme.accent_color,
                });
                self.y = top + PAD;
                for line in lines {
                    self.emit(line, x + PAD, x + cell_width - PAD, style);
                    self.y += height;
                }
            }
            self.y = top + row_height + grid.gap;
        }
        self.y += size * 0.5;
        Ok(())
    }

    pub(super) fn toc(
        &mut self, title: &str, entries: &[TocEntry], pages: &HashMap<String, u64>, initial: u64,
    ) -> Result<(), String> {
        self.clear_floats();
        let title_spans = vec![RichSpan::plain(title)];
        self.heading(2, &title_spans)?;
        let rtl = detect_rtl(&title_spans, self.theme.text_direction());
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

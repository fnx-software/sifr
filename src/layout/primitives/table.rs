//! Paged table implementation.
use crate::parser::{RichSpan,detect_rtl};
use crate::layout::{DrawCmd,flow::{LineStyle,PageFlow},line_break::INITIAL_HINT,text::spans_to_tokens};
struct Cell {
    lines: Vec<Vec<RichSpan>>,
    style: LineStyle,
}

struct Row {
    cells: Vec<Cell>,
    height: f32,
}


impl PageFlow<'_, '_> {
    fn measure_row(&mut self, row: &[Vec<RichSpan>], width: f32, header: bool) -> Result<Row, String> {
        let p=self.theme.primitive("table");
        let base=self.theme.font_size*0.9;
        let (size,height)=p.metrics(base,self.theme.line_height.max(base+3.0));
        let pad=p.padding.unwrap_or(6.0).max(p.border_width.unwrap_or(0.6));
        if width<=2.0*pad {return Err("Table padding leaves no text area".into());}
        let mut cells = Vec::with_capacity(row.len());
        let mut max_lines = 1;
        for spans in row {
            let spans: Vec<_> = spans.iter().map(|span| if header {
                self.theme.primitives.automatic_bold(span,p.color.unwrap_or(self.theme.text_color))
            } else {span.clone()}).collect();
            let style = LineStyle { size, height, color:p.color.unwrap_or(self.theme.text_color),
                rtl: detect_rtl(&spans, self.theme.text_direction()) };
            let tokens = spans_to_tokens(&spans);
            let mut lines = Vec::new();
            let mut index = 0;
            let mut hint = INITIAL_HINT;
            while index < tokens.len() {
                let (next, line) = self.fit(&tokens, index, width-2.0*pad, style, hint)
                    .ok_or("Table cell contains an unbreakable word wider than its column")?;
                lines.push(line);
                hint = next - index;
                index = next;
            }
            max_lines = max_lines.max(lines.len());
            cells.push(Cell { lines, style });
        }
        Ok(Row { cells, height: max_lines as f32 * height+2.0*pad })
    }

    fn draw_row(&mut self, row: &Row, width: f32, rtl: bool, header: bool) {
        let p=self.theme.primitive("table");
        let border=p.border_width.unwrap_or(0.6);
        let pad=p.padding.unwrap_or(6.0).max(border);
        let top = self.y;
        let (left, _) = self.column_bounds();
        let total = width * row.cells.len() as f32;
        if header {
            self.commands.push(DrawCmd::Rect { x: left, y: top, w: total, h: row.height, color: p.background.unwrap_or(self.theme.card_bg) });
        }
        for (index, cell) in row.cells.iter().enumerate() {
            let col = if rtl { row.cells.len() - 1 - index } else { index };
            let x = left + col as f32 * width;
            if border>0.0 {self.commands.push(DrawCmd::Rect {
                x, y: top, w: border, h: row.height, color: p.border_color.unwrap_or(self.theme.accent_color),
            });}
            self.y = top+pad;
            for line in &cell.lines {
                self.emit(line.clone(), x+pad,x+width-pad, cell.style);
                self.y += cell.style.height;
            }
        }
        if border>0.0 {
        self.commands.push(DrawCmd::Rect {
            x: left + total - border, y: top, w: border, h: row.height,
            color: p.border_color.unwrap_or(self.theme.accent_color),
        });
        // Each physical table segment starts with its (possibly repeated)
        // header. Its top edge is drawn once; every row owns its bottom
        // edge. Body rows must not draw a second stroke at the seam.
        if header {
            self.commands.push(DrawCmd::Rect {
                x: left, y: top, w: total, h: border,
                color: p.border_color.unwrap_or(self.theme.accent_color),
            });
        }
        self.commands.push(DrawCmd::Rect {
            x: left, y: top + row.height - border, w: total, h: border,
            color: p.border_color.unwrap_or(self.theme.accent_color),
        });
        }
        self.y = top + row.height;
    }

    pub(in crate::layout) fn table(&mut self, headers: &[Vec<RichSpan>], rows: &[Vec<Vec<RichSpan>>]) -> Result<(), String> {
        self.clear_floats();
        if headers.is_empty() || rows.iter().any(|row| row.len() != headers.len()) {
            return Err("Every table row must have the same nonzero number of columns as its header".into());
        }
        let width = self.column_width() / headers.len() as f32;
        if width < 40.0 {
            return Err("Too many table columns for the page width".into());
        }
        let rtl = self.paragraph_rtl(&headers.iter().flatten().cloned().collect::<Vec<_>>());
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


}

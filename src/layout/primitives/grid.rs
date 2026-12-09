//! Paged grid implementation.
use crate::parser::GridSpec;
use crate::layout::{DrawCmd,flow::PageFlow,line_break::INITIAL_HINT,text::spans_to_tokens};

impl PageFlow<'_, '_> {
    pub(in crate::layout) fn grid(&mut self, grid: &GridSpec) -> Result<(), String> {
        grid.validate()?;
        self.clear_floats();
        let columns = usize::from(grid.columns);
        let cell_width = (self.column_width() - grid.gap * (columns - 1) as f32) / columns as f32;
        let p=self.theme.primitive("grid");
        let border=p.border_width.unwrap_or(1.5);
        let pad=p.padding.unwrap_or(10.0).max(border);
        if cell_width < 48.0 || cell_width <= 2.0*pad {
            return Err("Grid cells require at least 48 points of width".into());
        }
        let rtl = self.reading_order_rtl();
        let size = self.theme.font_size;
        let (_,height)=self.theme.primitive("paragraph").metrics(self.theme.font_size,self.theme.line_height);
        for cells in grid.cells.chunks(columns) {
            let mut row = Vec::new();
            let mut max_lines = 1usize;
            for spans in cells {
                let mut style=self.line_style(spans);
                style.color=p.color.unwrap_or(style.color);
                let tokens = spans_to_tokens(spans);
                let mut index = 0;
                let mut hint = INITIAL_HINT;
                let mut lines = Vec::new();
                while index < tokens.len() {
                    let (next, line) = self.fit(&tokens, index, cell_width - 2.0 * pad, style, hint)
                        .ok_or("Grid cell contains an unbreakable word wider than its text area")?;
                    lines.push(line);
                    hint = next - index;
                    index = next;
                }
                max_lines = max_lines.max(lines.len());
                row.push((style, lines));
            }
            let row_height = max_lines as f32 * height + 2.0 * pad;
            self.ensure_room(row_height)?;
            let (left, _) = self.column_bounds();
            let top = self.y;
            for (i, (style, lines)) in row.into_iter().enumerate() {
                let index = if rtl { columns - 1 - i } else { i };
                let x = left + index as f32 * (cell_width + grid.gap);
                self.draw_card_color(x,top,cell_width,row_height,p.background.unwrap_or(self.theme.card_bg));
                if border>0.0 {self.commands.push(DrawCmd::Rect {
                    x, y: top, w: cell_width, h:border, color:p.border_color.unwrap_or(self.theme.accent_color),
                });}
                self.y = top + pad;
                for line in lines {
                    self.emit(line, x + pad, x + cell_width - pad, style);
                    self.y += height;
                }
            }
            self.y = top + row_height + grid.gap;
        }
        self.y += size * 0.5;
        Ok(())
    }


}

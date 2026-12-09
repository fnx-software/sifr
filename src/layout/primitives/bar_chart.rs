//! Paged bar chart implementation.
use crate::parser::{BarChart,RichSpan};
use crate::layout::{DrawCmd,flow::PageFlow};

impl PageFlow<'_, '_> {
    pub(in crate::layout) fn bar_chart(&mut self, chart: &BarChart) -> Result<(), String> {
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
                let x = if style.rtl { right - bar } else { left };
                self.commands.push(DrawCmd::Rect { x, y: self.y, w: bar, h: bar_height, color: self.theme.accent_color });
            }
            self.y += bar_height + 10.0;
        }
        Ok(())
    }


}

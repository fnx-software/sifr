//! Paged code block implementation.
use crate::layout::{DrawCmd,flow::{LineStyle,PageFlow}};

impl PageFlow<'_, '_> {
    pub(in crate::layout) fn code_block(&mut self, lang: &str, code: &str) -> Result<(), String> {
        self.clear_floats();
        let p=self.theme.primitive("code_block");
        let base=self.theme.font_size*0.85;
        let (size,height)=p.metrics(base,self.theme.line_height.max(base+4.0));
        let pad=p.padding.unwrap_or(8.0);
        let style = LineStyle { size, height, color:p.color.unwrap_or(self.theme.text_color), rtl: false };
        let available = self.column_width()-2.0*pad;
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
                h: height, color:p.background.unwrap_or(self.theme.card_bg),
            });
            self.emit(spans, left+pad,right-pad, style);
            self.y += height;
        }
        self.y += 9.0;
        Ok(())
    }


}

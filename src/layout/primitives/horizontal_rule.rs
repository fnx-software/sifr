//! Paged horizontal rule implementation.
use crate::layout::{DrawCmd,flow::PageFlow};

impl PageFlow<'_, '_> {
    pub(in crate::layout) fn rule(&mut self) -> Result<(), String> {
        self.clear_floats();
        let p=self.theme.primitive("horizontal_rule");
        let thickness=p.border_width.unwrap_or(1.0);
        let total=14.0+thickness;
        self.ensure_room(total)?;
        let (left, right) = self.column_bounds();
        if thickness>0.0 {self.commands.push(DrawCmd::Rect {
            x: left, y: self.y + 6.0,
            w: right - left, h: thickness,
            color: p.border_color.unwrap_or(self.theme.accent_color),
        });}
        self.y += total;
        Ok(())
    }


}

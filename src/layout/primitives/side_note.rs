//! Paged side note implementation.
use crate::parser::{SideNoteSpec,FloatSide,detect_rtl};
use crate::layout::{flow::{LineStyle,PageFlow}};

impl PageFlow<'_, '_> {
    pub(in crate::layout) fn side_note(&mut self, spec: &SideNoteSpec) -> Result<(), String> {
        spec.validate()?;
        if self.theme.margin < 64.0 {
            return Err("Side notes require a page margin of at least 64 points".into());
        }
        let side = usize::from(self.reading_order_rtl() == (spec.side == FloatSide::Start));
        let size = (self.theme.font_size * 0.7).max(8.0);
        let style = LineStyle { size, height: (size * 1.4).max(size + 2.0),
            color:self.theme.primitive("side_note").color.unwrap_or(self.theme.accent_color), rtl: detect_rtl(&spec.spans, self.theme.text_direction()) };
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


}

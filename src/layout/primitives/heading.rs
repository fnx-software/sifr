//! Paged heading implementation.
use crate::parser::RichSpan;
use crate::layout::{DrawCmd,flow::PageFlow};

impl PageFlow<'_, '_> {
    pub(in crate::layout) fn heading(&mut self, level: u8, spans: &[RichSpan]) -> Result<Option<usize>, String> {
        let theme = self.theme;
        let defaults=crate::primitives::heading_defaults(level);
        let id=crate::primitives::heading_id(level);
        let p=theme.primitive(id);
        let color=if defaults.accent {theme.accent_color}else{theme.text_color};
        let style=self.primitive_line_style(id,spans,theme.font_size+defaults.size_delta,
            theme.line_height+defaults.height_delta,color);
        self.ensure_room(style.height + 14.0)?;
        let bold: Vec<_> = spans.iter().map(|span| theme.primitives.automatic_bold(span,style.color)).collect();
        let first_page = self.wrap(&bold, style, 0.0, 0.0, p.space_after.unwrap_or(defaults.space_after), None)?;
        if defaults.rule > 0.0 {
            // Avoid drawing the decoration below the page on a long heading.
            if self.y + defaults.rule <= self.bottom() {
                let (left, right) = self.span(style, 0.0, 0.0);
                if right > left {
                    self.commands.push(DrawCmd::Rect { x: left, y: self.y,
                        w: right - left, h: defaults.rule, color: p.color.unwrap_or(theme.accent_color) });
                }
            }
            self.y += 14.0;
        }
        Ok(first_page)
    }


}

//! Paged quotation implementation.
use crate::parser::Block;
use crate::layout::{DrawCmd,flow::PageFlow,line_break::INITIAL_HINT,text::spans_to_tokens};

impl PageFlow<'_, '_> {
    pub(in crate::layout) fn quote(&mut self, blocks: &[Block]) -> Result<(), String> {
        self.clear_floats();
        let p=self.theme.primitive("quotation");
        let border=p.border_width.unwrap_or(2.0);
        let pad=p.padding.unwrap_or(12.0).max(border+2.0);
        for block in blocks {
            let Block::Paragraph(spans) = block else {
                return Err("Only paragraphs are supported inside paged blockquotes".into());
            };
            let style=self.primitive_line_style("quotation",spans,self.theme.font_size,self.theme.line_height,self.theme.text_color);
            let tokens = spans_to_tokens(spans);
            let mut index = 0;
            let mut hint = INITIAL_HINT;
            while index < tokens.len() {
                self.ensure_room(style.height)?;
                let (start, end) = self.span(style, pad, pad);
                let (next, line) = self.fit(&tokens, index, end - start, style, hint)
                    .ok_or("Blockquote contains an unbreakable word wider than its text area")?;
                let x = if style.rtl { end + pad - border - 2.0 } else { start - pad + 2.0 };
                if border>0.0 {self.commands.push(DrawCmd::Rect {
                    x, y: self.y, w: border, h: style.height, color: p.border_color.unwrap_or(self.theme.accent_color),
                });}
                self.emit(line, start, end, style);
                self.y += style.height;
                hint = next - index;
                index = next;
            }
            self.y += 4.0;
        }
        self.y += p.space_after.unwrap_or(5.0);
        Ok(())
    }


}

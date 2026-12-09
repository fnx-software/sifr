//! Paged stat block implementation.
use crate::parser::{Monster,RichSpan};
use crate::layout::{DrawCmd,flow::{LineStyle,PageFlow},line_break::INITIAL_HINT,text::spans_to_tokens};

impl PageFlow<'_, '_> {
    pub(in crate::layout) fn statblock(&mut self, monster: &Monster) -> Result<(), String> {
        let theme = self.theme;
        for obstacle in &self.obstacles {
            self.y = self.y.max(obstacle.bottom() + 16.0);
        }
        let pad = 14.0;
        let width = self.column_width();
        let text_width = width - 2.0 * pad;
        let fields = [
            (monster.name.clone(), true, false, theme.font_size + 4.0, theme.accent_color),
            (monster.kind.clone(), false, true, theme.font_size - 1.5, theme.text_color),
            (format!("AC: {}   |   HP: {}", monster.ac, monster.hp), true, false, theme.font_size - 0.5, theme.accent_color),
            (monster.stats.clone(), false, false, theme.font_size - 2.0, theme.text_color),
            (monster.action.clone(), false, false, theme.font_size - 1.0, theme.text_color),
        ];
        let mut rows = Vec::new();
        let mut total = 28.0;
        for (text, bold, italic, size, color) in fields {
            let ink=theme.primitive("stat_block").color.unwrap_or(color);
            let spans = [RichSpan { bold, italic, foreground:(!theme.primitives.0.is_empty()).then_some(ink), ..RichSpan::plain(text) }];
            let style = LineStyle { size, height: theme.line_height.max(size + 2.0),
                color:theme.primitive("stat_block").color.unwrap_or(color), rtl: self.paragraph_rtl(&spans) };
            let tokens = spans_to_tokens(&spans);
            let mut i = 0;
            let mut hint = INITIAL_HINT;
            while i < tokens.len() {
                let Some((next, line)) = self.fit(&tokens, i, text_width, style, hint) else {
                    return Err("StatBlock contains text wider than its card".to_string());
                };
                total += style.height.max(24.0);
                rows.push((line, style));
                hint = next - i;
                i = next;
            }
        }
        let card_height = total.max(152.0);
        self.ensure_room(card_height)?;
        let top = self.y;
        let (left, right) = self.column_bounds();
        let (start, end) = (left + pad, right - pad);
        self.draw_card(left, top, width, card_height);
        for (y, h, color) in [(top, 3.5, theme.accent_color),
            (top + card_height - 3.5, 3.5, theme.accent_color)] {
            self.commands.push(DrawCmd::Rect { x: left, y, w: width, h, color });
        }
        self.y += pad;
        for (line, style) in rows {
            self.emit(line, start, end, style);
            self.y += style.height.max(24.0);
        }
        self.y = top + card_height + 18.0;
        Ok(())
    }


}

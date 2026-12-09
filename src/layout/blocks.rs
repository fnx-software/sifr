//! Shared box measurement and float clearing.
use crate::parser::RichSpan;
use super::flow::{LineStyle,PageFlow};
use super::line_break::INITIAL_HINT;
use super::text::spans_to_tokens;

impl PageFlow<'_, '_> {
    pub(super) fn clear_floats(&mut self) {
        for obstacle in &self.obstacles {
            self.y = self.y.max(obstacle.bottom() + 8.0);
        }
        // These blocks are placed below the floats. No future content needs
        // to avoid a float that ended above the current flow cursor.
        self.obstacles.clear();
    }

    pub(super) fn box_lines(&mut self, spans: &[RichSpan], width: f32, style: LineStyle) -> Result<Vec<Vec<RichSpan>>, String> {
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


}

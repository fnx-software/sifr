//! Paged circle implementation.
use crate::layout::{CircleObstacle,DrawCmd,flow::PageFlow,obstacles::Obstacle};

impl PageFlow<'_, '_> {
    pub(in crate::layout) fn circle(&mut self, cx: f32, cy: f32, r: f32, pad: f32) -> Result<(), String> {
        if self.theme.columns != 1 {
            return Err("Page-coordinate circle floats are not supported with multiple columns yet".into());
        }
        if !cx.is_finite() || !cy.is_finite() || !r.is_finite() || !pad.is_finite() || r <= 0.0 || pad < 0.0 {
            return Err("Invalid circle geometry".to_string());
        }
        if cy < 0.0 { self.ensure_room(2.0 * r + 10.0)?; }
        let actual = if cy < 0.0 { self.y + r + 10.0 } else { cy };
        self.commands.push(DrawCmd::Circle { cx, cy: actual, r, color: self.theme.primitive("circle").background.unwrap_or(self.theme.shape_color) });
        self.obstacles.push(Obstacle::Circle(CircleObstacle { cx, cy: actual, r, padding: pad }));
        Ok(())
    }


}

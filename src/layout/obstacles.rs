pub struct CircleObstacle {
    pub cx: f32,
    pub cy: f32,
    pub r: f32,
    pub padding: f32,
}

impl CircleObstacle {
    pub fn available_span(&self, y: f32, line_h: f32, margin: f32, page_w: f32) -> (f32, f32) {
        let eff_r = self.r + self.padding;
        let y_sample = self.cy.clamp(y, y + line_h);
        let dy = (y_sample - self.cy).abs();
        if dy >= eff_r {
            return (margin, page_w - margin);
        }
        let dx = (eff_r * eff_r - dy * dy).sqrt();
        let space_right = (page_w - margin) - (self.cx + dx);
        let space_left = (self.cx - dx) - margin;
        if space_right >= space_left && space_right >= 80.0 {
            ((self.cx + dx).max(margin), page_w - margin)
        } else if space_left >= 80.0 {
            (margin, (self.cx - dx).min(page_w - margin))
        } else {
            (margin, margin)
        }
    }
}

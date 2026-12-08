pub struct CircleObstacle {
    pub cx: f32,
    pub cy: f32,
    pub r: f32,
    pub padding: f32,
}

impl CircleObstacle {
    pub fn available_span(&self, y: f32, line_h: f32, margin: f32, page_w: f32) -> (f32, f32) {
        let Some((a, b)) = self.exclusion(y, line_h) else {
            return (margin, page_w - margin);
        };
        available_segment(margin, page_w - margin, a, b)
    }

    fn exclusion(&self, y: f32, line_h: f32) -> Option<(f32, f32)> {
        let eff_r = self.r + self.padding;
        let dy = (self.cy.clamp(y, y + line_h) - self.cy).abs();
        if dy >= eff_r { return None; }
        let dx = (eff_r * eff_r - dy * dy).sqrt();
        Some((self.cx - dx, self.cx + dx))
    }
}

fn available_segment(left: f32, right: f32, a: f32, b: f32) -> (f32, f32) {
    if b <= left || a >= right { return (left, right); }
    let a = a.clamp(left, right);
    let b = b.clamp(left, right);
    let left_space = a - left;
    let right_space = right - b;
    if right_space >= left_space && right_space >= 80.0 {
        (b, right)
    } else if left_space >= 80.0 {
        (left, a)
    } else { (left, left) }
}

pub(super) enum Obstacle {
    Circle(CircleObstacle),
    Rect { x: f32, y: f32, w: f32, h: f32, padding: f32 },
}

impl Obstacle {
    pub(super) fn bottom(&self) -> f32 {
        match self {
            Self::Circle(c) => c.cy + c.r + c.padding,
            Self::Rect { y, h, padding, .. } => y + h + padding,
        }
    }

    pub(super) fn available_span(&self, y: f32, line_h: f32, left: f32, right: f32) -> (f32, f32) {
        let exclusion = match self {
            Self::Circle(c) => c.exclusion(y, line_h),
            Self::Rect { x, y: top, w, h, padding } => {
                if y + line_h <= top - padding || y >= top + h + padding {
                    None
                } else { Some((x - padding, x + w + padding)) }
            }
        };
        exclusion.map_or((left, right), |(a, b)| available_segment(left, right, a, b))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rectangular_exclusion_is_local_to_column_and_line() {
        let o = Obstacle::Rect { x: 330.0, y: 60.0, w: 100.0, h: 80.0, padding: 10.0 };
        assert_eq!(o.available_span(60.0, 20.0, 320.0, 560.0), (440.0, 560.0));
        assert_eq!(o.available_span(150.0, 20.0, 320.0, 560.0), (320.0, 560.0));
        assert_eq!(o.available_span(60.0, 20.0, 40.0, 280.0), (40.0, 280.0));
        assert_eq!(o.bottom(), 150.0);
    }
}

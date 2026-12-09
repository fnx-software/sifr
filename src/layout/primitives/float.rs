//! Paged float implementation.
use crate::parser::{FloatSpec,FloatShape,FloatSide};
use crate::layout::{CircleObstacle,DrawCmd,flow::PageFlow,obstacles::Obstacle};

impl PageFlow<'_, '_> {
    pub(in crate::layout) fn place_float(&mut self, spec: &FloatSpec) -> Result<(), String> {
        spec.validate()?;
        let available = self.column_width();
        let width = spec.width;
        if width + spec.padding + 80.0 > available {
            return Err("Float must leave at least 80 points for flowing text".into());
        }
        let asset = spec.image.as_ref().map(|path| crate::assets::read_asset(std::path::Path::new(path))).transpose()?;
        let height = match &asset {
            Some(asset) => width * asset.height as f32 / asset.width as f32,
            None => spec.height.unwrap_or(width),
        };
        if !height.is_finite() || height <= 0.0 {
            return Err("Invalid float height".into());
        }
        // Serialize float placement rather than allowing overlapping floats.
        self.clear_floats();
        self.ensure_room(height + spec.padding)?;
        let (left, right) = self.column_bounds();
        let on_right = self.reading_order_rtl() == (spec.side == FloatSide::Start);
        let x = if on_right { right - width } else { left };
        let y = self.y;
        if spec.shape == FloatShape::Circle {
            let radius = width / 2.0;
            self.commands.push(DrawCmd::Circle {
                cx: x + radius, cy: y + radius, r: radius, color: self.theme.primitive("float").background.unwrap_or(self.theme.shape_color),
            });
            self.obstacles.push(Obstacle::Circle(CircleObstacle {
                cx: x + radius, cy: y + radius, r: radius, padding: spec.padding,
            }));
        } else {
            let command = if let Some(asset) = asset {
                DrawCmd::Image { asset, x, y, w: width, h: height }
            } else {
                DrawCmd::Rect { x, y, w: width, h: height, color: self.theme.primitive("float").background.unwrap_or(self.theme.shape_color) }
            };
            self.commands.push(command);
            self.obstacles.push(Obstacle::Rect { x, y, w: width, h: height, padding: spec.padding });
        }
        Ok(())
    }


}

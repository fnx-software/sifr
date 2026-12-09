//! Paged image implementation.
use crate::parser::RichSpan;
use crate::layout::{DrawCmd,flow::PageFlow};

impl PageFlow<'_, '_> {
    pub(in crate::layout) fn image(&mut self, path: &str, requested: Option<f32>, caption: Option<&str>) -> Result<(), String> {
        self.clear_floats();
        let asset = crate::assets::read_asset(std::path::Path::new(path))?;
        let available = self.column_width();
        let ratio = asset.height as f32 / asset.width as f32;
        let max_height = self.height - 2.0 * self.theme.margin - 12.0;
        let requested = requested.or(self.theme.primitive("image").width).unwrap_or(asset.width as f32);
        if !requested.is_finite() || requested <= 0.0 { return Err("Invalid image width".into()); }
        let width = requested.min(available).min(max_height / ratio);
        let height = width * ratio;
        self.ensure_room(height + 12.0)?;
        let (left, _) = self.column_bounds();
        self.commands.push(DrawCmd::Image {
            asset, x: left + (available - width) / 2.0, y: self.y, w: width, h: height,
        });
        self.y += height + 6.0;
        if let Some(caption) = caption.filter(|s| !s.is_empty()) {
            let spans = [RichSpan { italic: true, ..RichSpan::plain(caption) }];
            let mut style = self.line_style(&spans);
            style.size *= 0.85;
            style.color=self.theme.primitive("caption").color.unwrap_or(style.color);
            self.wrap(&spans, style, 0.0, 0.0, 6.0, None)?;
        } else {
            self.y += 6.0;
        }
        Ok(())
    }


}

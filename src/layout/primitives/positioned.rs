//! Paged positioned implementation.
use crate::parser::PlaceSpec;
use crate::layout::flow::PageFlow;

impl PageFlow<'_, '_> {
    pub(in crate::layout) fn place_text(&mut self, spec: &PlaceSpec) -> Result<(), String> {
        spec.validate()?;
        if spec.x + spec.width > self.width || spec.y + spec.height > self.height {
            return Err("Positioned text box exceeds the physical page bounds".into());
        }
        const PAD: f32 = 8.0;
        let mut style=self.line_style(&spec.spans);
        style.color=self.theme.primitive("positioned").color.unwrap_or(style.color);
        let lines = self.box_lines(&spec.spans, spec.width - 2.0 * PAD, style)?;
        if lines.len() as f32 * style.height + 2.0 * PAD > spec.height {
            return Err("Positioned text does not fit its box".into());
        }
        // Explicit overlays do not reserve normal-flow space.
        let old_y = self.y;
        self.draw_card(spec.x, spec.y, spec.width, spec.height);
        self.y = spec.y + PAD;
        for line in lines {
            self.emit(line, spec.x + PAD, spec.x + spec.width - PAD, style);
            self.y += style.height;
        }
        self.y = old_y;
        Ok(())
    }


}

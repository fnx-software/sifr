//! Paged tabs implementation.
use crate::parser::{TabSet,RichSpan};
use crate::layout::flow::PageFlow;

impl PageFlow<'_, '_> {
    pub(in crate::layout) fn tabs(&mut self, spec: &TabSet) -> Result<(), String> {
        spec.validate()?;
        self.clear_floats();
        self.heading(3, &[RichSpan::plain(&spec.title)])?;
        for panel in &spec.panels {
            self.heading(4, &[RichSpan::plain(&panel.title)])?;
            self.paragraph_block(&panel.spans)?;
        }
        Ok(())
    }


}

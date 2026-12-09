//! Paged accordion implementation.
use crate::parser::{AccordionSpec,RichSpan};
use crate::layout::flow::PageFlow;

impl PageFlow<'_, '_> {
    pub(in crate::layout) fn accordion(&mut self, spec: &AccordionSpec) -> Result<(), String> {
        spec.validate()?;
        self.clear_floats();
        // Print and PNG expand every accordion; no hidden content.
        self.heading(3, &[RichSpan::plain(&spec.title)])?;
        self.paragraph_block(&spec.spans)?;
        Ok(())
    }


}

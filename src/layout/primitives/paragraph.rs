//! Paged paragraph implementation.
use crate::parser::RichSpan;
use crate::layout::flow::PageFlow;

impl PageFlow<'_, '_> {
    pub(in crate::layout) fn paragraph_block(&mut self,spans:&[RichSpan])->Result<(),String>{
        self.wrap(spans,self.line_style(spans),0.0,0.0,self.theme.primitive("paragraph").space_after.unwrap_or(9.0),None)?;
        Ok(())
    }
}

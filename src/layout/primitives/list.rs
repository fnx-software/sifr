//! Paged list implementation.
use crate::parser::RichSpan;
use crate::layout::flow::PageFlow;

impl PageFlow<'_, '_> {
    pub(in crate::layout) fn list_item(&mut self,ordered:bool,index:usize,spans:&[RichSpan])->Result<(),String>{
        let marker=if ordered {format!("{index}.")}else{"•".to_owned()};
        let p=self.theme.primitive("list");
        let style=self.primitive_line_style("list",spans,self.theme.font_size,self.theme.line_height,self.theme.text_color);
        let pad=p.padding.unwrap_or(24.0);
        if pad<4.0 {return Err("List indentation must leave room for its marker".into());}
        let (left,right)=if style.rtl {(0.0,pad)}else{(pad,0.0)};
        self.wrap(spans,style,left,right,p.space_after.unwrap_or(4.0),Some(&marker))?;
        Ok(())
    }
}

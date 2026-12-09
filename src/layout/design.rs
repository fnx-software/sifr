//! Atomic component containers share the existing text shaper and page flow.
//! Measure once, then paint at the selected column/page origin.
use super::{DrawCmd, flow::{LineStyle,PageFlow}};
use crate::parser::{Block,FrameSpec,ObjectAlign,ObjectStyle,RichSpan,VectorSpec,styled_spans,resolve_direction};

struct Plan {
    height: f32,
    width: f32,
    kind: Content,
}

enum Content {
    Text { lines: Vec<Vec<RichSpan>>, style: LineStyle, align: ObjectAlign },
    Vector { spec: VectorSpec, scale: f32, x: f32 },
    Frame { style: ObjectStyle, children: Vec<(f32,f32,Plan)>, body_height: f32 },
}

impl PageFlow<'_, '_> {
    pub(super) fn design_block(&mut self, block: &Block) -> Result<(),String> {
        self.clear_floats();
        let plan=self.plan_design(block,self.column_width(),&ObjectStyle::default(),0)?;
        self.ensure_room(plan.height+6.0)?;
        let (left,_)=self.column_bounds();
        let top=self.y;
        self.paint_design(&plan,left,top);
        self.y=top+plan.height+6.0;
        Ok(())
    }

    fn plan_design(&mut self, block:&Block,width:f32,parent:&ObjectStyle,depth:usize)->Result<Plan,String>{
        if depth>8 || !width.is_finite() || width<12.0 { return Err("Component container is too deeply nested or too narrow".into()); }
        match block {
            Block::Paragraph(spans)|Block::Heading{spans,..}=>{
                let mut spans=styled_spans(spans,parent);
                let mut style=self.line_style(&spans);
                style.rtl = resolve_direction(&spans, parent.text_direction(self.theme.text_direction()), self.reading_order_rtl());
                if let Block::Heading{level,..}=block {
                    let factor=match level {1=>1.5,2=>1.35,3=>1.2,_=>1.1};
                    let base_size=self.theme.font_size*factor;
                    let base_height=self.theme.line_height*factor;
                    let p=self.theme.primitive(crate::primitives::heading_id(*level));
                    (style.size,style.height)=p.metrics(base_size,base_height);
                    style.color=p.color.unwrap_or(self.theme.text_color);
                    for span in &mut spans { *span=self.theme.primitives.automatic_bold(span,style.color); }
                }
                let lines=self.box_lines(&spans,width,style)?;
                let id=match block {Block::Heading{level,..}=>crate::primitives::heading_id(*level),_=>"paragraph"};
                let gap=self.theme.primitive(id).space_after.unwrap_or(0.0);
                Ok(Plan{width,height:lines.len() as f32*style.height+gap,kind:Content::Text{lines,style,align:parent.align}})
            }
            Block::Vector(spec)=>{
                spec.validate()?;
                let scale=spec.scale_for(width);
                let x=parent.align.offset(width-spec.width*scale,self.reading_order_rtl());
                Ok(Plan{width,height:spec.height*scale,kind:Content::Vector{spec:spec.clone(),scale,x}})
            }
            Block::Grid(grid)=>{
                grid.validate()?;
                let p=self.theme.primitive("grid");
                let border=p.border_width.unwrap_or(1.0);
                let style=ObjectStyle{fill:Some(p.background.unwrap_or(self.theme.card_bg)),border_color:(border>0.0).then_some(p.border_color.unwrap_or(self.theme.accent_color)),
                    border_width:border,padding:p.padding.unwrap_or(9.0),text_color:p.color,..ObjectStyle::default()};
                let children=grid.cells.iter().map(|spans|Block::Frame(FrameSpec{
                    style:style.clone(),columns:1,children:vec![Block::Paragraph(spans.clone())]
                })).collect();
                let frame=FrameSpec{style:ObjectStyle::transparent(grid.gap),columns:grid.columns,children};
                self.plan_frame(&frame,width,depth)
            }
            Block::Frame(frame)=>self.plan_frame(frame,width,depth),
            _=>Err("Unsupported component container child".into()),
        }
    }

    fn plan_frame(&mut self,frame:&FrameSpec,width:f32,depth:usize)->Result<Plan,String>{
        frame.validate(0)?;
        let style=&frame.style;
        let inset=style.inset();
        let columns=usize::from(frame.columns);
        let cell=(width-2.0*inset-style.gap*(columns-1) as f32)/columns as f32;
        if cell<12.0 { return Err("Component container cells are too narrow".into()); }
        let mut y=inset;
        let mut children=Vec::new();
        for (row_index,row) in frame.children.chunks(columns).enumerate(){
            if row_index>0 { y+=style.gap; }
            let mut row_height=0.0f32;
            let start=children.len();
            for (index,child) in row.iter().enumerate(){
                let plan=self.plan_design(child,cell,style,depth+1)?;
                row_height=row_height.max(plan.height);
                let col=if self.reading_order_rtl(){columns-1-index}else{index};
                children.push((inset+col as f32*(cell+style.gap),y,plan));
            }
            // Equal-height sibling frames; their text stays top-aligned.
            for (_,_,plan) in &mut children[start..] {
                if let Content::Frame{body_height,..}=&mut plan.kind {
                    *body_height+=row_height-plan.height;
                    plan.height=row_height;
                }
            }
            y+=row_height;
        }
        let body_height=y+inset;
        let height=style.margin_before+body_height+style.margin_after;
        if !height.is_finite() || height>self.height-2.0*self.theme.margin {
            return Err("Component container is taller than the available page area".into());
        }
        Ok(Plan{width,height,kind:Content::Frame{style:style.clone(),children,body_height}})
    }

    fn paint_design(&mut self,plan:&Plan,x:f32,y:f32){
        match &plan.kind {
            Content::Text{lines,style,align}=>{
                self.y=y;
                for line in lines {
                    let w=self.measure.measure(self.fonts,line,style.size,style.height,style.rtl).min(plan.width);
                    let start=x+align.offset((plan.width-w).max(0.0),style.rtl);
                    self.emit(line.clone(),start,start+w,*style);
                    self.y+=style.height;
                }
            }
            Content::Vector{spec,scale,x:offset}=>{
                self.commands.push(DrawCmd::Vector{spec:spec.clone(),x:x+offset,y,scale:*scale});
            }
            Content::Frame{style,children,body_height}=>{
                let top=y+style.margin_before;
                if let Some(spec)=VectorSpec::background(plan.width,*body_height,style){
                    self.commands.push(DrawCmd::Vector{spec,x,y:top,scale:1.0});
                }
                for (dx,dy,child) in children { self.paint_design(child,x+dx,top+dy); }
            }
        }
    }
}

use std::collections::HashMap;
use cosmic_text::FontSystem;
use crate::parser::{detect_rtl, resolve_direction, resolve_spans, validate_references, Block, LoadedDoc, Monster, RichSpan};
use crate::theme::{PageNumberAlign, Theme};
use super::DrawCmd;
use super::obstacles::Obstacle;
use super::line_break::{fit_prefix, INITIAL_HINT};
use super::text::{spans_to_tokens, tokens_to_line_spans, RichToken, WidthMeasurer};

#[derive(Clone, Copy)]
pub(super) struct LineStyle {
    pub(super) size: f32,
    pub(super) height: f32,
    pub(super) color: [u8; 3],
    pub(super) rtl: bool,
}

// A checkpoint is valid only between complete blocks and with no active
// page obstacles. It refers to a prefix of a finished layout, not a copy
// of the accumulated commands.
#[derive(Clone, Copy)]
pub(super) struct FlowCheckpoint {
    pub(super) blocks: usize,
    pub(super) finished_pages: usize,
    command_count: usize,
    y: f32,
    column: u8,
    note_bottom: [f32; 2],
}

pub(super) struct PageFlow<'a, 'f> {
    pub(super) theme: &'a Theme,
    pub(super) fonts: &'f mut FontSystem,
    pub(super) measure: WidthMeasurer<'a>,
    pub(super) width: f32,
    pub(super) height: f32,
    pub(super) pages: Vec<Vec<DrawCmd>>,
    pub(super) commands: Vec<DrawCmd>,
    pub(super) y: f32,
    pub(super) obstacles: Vec<Obstacle>,
    anchor_pages: HashMap<String, u64>,
    title: &'a str,
    column: u8,
    column_rtl: bool,
    pub(super) page_limit: usize,
    pub(super) note_bottom: [f32; 2],
}

impl<'a, 'f> PageFlow<'a, 'f> {
    pub(super) fn new(theme: &'a Theme, fonts: &'f mut FontSystem) -> Self {
        let (width, height) = theme.page_dimensions();
        let measure = WidthMeasurer::new(fonts, theme.font_family.as_deref());
        let mut flow = Self {
            theme, fonts, measure, width, height, pages: Vec::new(),
            commands: Vec::new(), y: theme.margin, obstacles: Vec::new(),
            anchor_pages: HashMap::new(), title: "", column: 0,
            column_rtl: theme.dir.as_deref().is_some_and(|d| d.eq_ignore_ascii_case("rtl")),
            note_bottom: [theme.margin; 2], page_limit: usize::MAX,
        };
        flow.background();
        flow
    }

    pub(super) fn for_document(doc: &'a LoadedDoc, fonts: &'f mut FontSystem) -> Self {
        let mut flow = Self::new(&doc.theme, fonts);
        flow.title = &doc.title;
        flow.column_rtl = crate::parser::document_is_rtl(doc);
        flow
    }

    fn background(&mut self) {
        self.commands.push(DrawCmd::Rect {
            x: 0.0, y: 0.0, w: self.width, h: self.height, color: self.theme.page_bg,
        });
    }

    pub(super) fn draw_card(&mut self, x: f32, y: f32, w: f32, h: f32) {
        self.draw_card_color(x,y,w,h,self.theme.card_bg);
    }

    pub(super) fn draw_card_color(&mut self,x:f32,y:f32,w:f32,h:f32,color:[u8;3]) {
        if self.theme.effects.box_shadow.is_some_and(|shadow| shadow.visible()) {
            self.commands.push(DrawCmd::BoxShadow { x, y, w, h });
        }
        self.commands.push(DrawCmd::Rect { x, y, w, h, color });
    }

    pub(super) fn reading_order_rtl(&self) -> bool { self.column_rtl }

    pub(super) fn column_width(&self) -> f32 {
        let count = f32::from(self.theme.columns);
        (self.width - 2.0 * self.theme.margin - (count - 1.0) * self.theme.column_gap) / count
    }

    pub(super) fn column_bounds(&self) -> (f32, f32) {
        let physical = if self.column_rtl { self.theme.columns - 1 - self.column } else { self.column };
        let width = self.column_width();
        let left = self.theme.margin + f32::from(physical) * (width + self.theme.column_gap);
        (left, left + width)
    }

    pub(super) fn bottom(&self) -> f32 {
        self.height - self.theme.margin
    }

    fn page_decoration(
        &mut self, text: String, align: PageNumberAlign, header: bool, rtl: bool,
    ) -> Result<(), String> {
        if text.is_empty() { return Ok(()); }
        const SIZE: f32 = 10.0;
        const HEIGHT: f32 = 14.0;
        let spans = vec![RichSpan::plain(text)];
        let width = self.measure.measure(self.fonts, &spans, SIZE, HEIGHT, rtl);
        if width > self.width - 2.0 * self.theme.margin {
            return Err("Header/footer text exceeds the available page width".into());
        }
        let x = match align {
            PageNumberAlign::Left => self.theme.margin,
            PageNumberAlign::Center => (self.width - width) / 2.0,
            PageNumberAlign::Right => self.width - self.theme.margin - width,
        };
        let y = if header { (self.theme.margin - HEIGHT) / 2.0 }
            else { self.height - (self.theme.margin + HEIGHT) / 2.0 };
        self.commands.push(DrawCmd::RichLine {
            spans, x_start: x, x_end: x + width, y,
            font_size: SIZE, line_height: HEIGHT, color: self.theme.text_color, rtl,
        });
        Ok(())
    }

    fn decoration_text(&self, template: &str, number: u64) -> String {
        // Expand placeholders once; a title containing "{page}" stays literal.
        let page = number.to_string();
        let mut out = String::new();
        let mut rest = template;
        while let Some(index) = rest.find('{') {
            out.push_str(&rest[..index]);
            rest = &rest[index..];
            if let Some(tail) = rest.strip_prefix("{page}") {
                out.push_str(&page);
                rest = tail;
            } else if let Some(tail) = rest.strip_prefix("{title}") {
                out.push_str(self.title);
                rest = tail;
            } else {
                out.push('{');
                rest = &rest[1..];
            }
        }
        out.push_str(rest);
        out
    }

    // Finalize exactly once per page. Checkpoints are taken before finalization,
    // so restoring a partial page never restores its decoration a second time.
    fn finish_page(&mut self) -> Result<(), String> {
        if self.pages.len() >= self.page_limit {
            return Err(format!("Document exceeds {} pages", self.page_limit));
        }
        let number = (if self.theme.page_numbers { u64::from(self.theme.page_number_start) } else { 1 })
            + self.pages.len() as u64;
        if let Some(template) = self.theme.page_header.as_deref() {
            let text = self.decoration_text(template, number);
            let rtl = detect_rtl(&[RichSpan::plain(&text)], None);
            self.page_decoration(text, self.theme.page_header_align, true, rtl)?;
        }
        if let Some(template) = self.theme.page_footer.as_deref() {
            let text = self.decoration_text(template, number);
            let rtl = detect_rtl(&[RichSpan::plain(&text)], None);
            self.page_decoration(text, self.theme.page_footer_align, false, rtl)?;
        } else if self.theme.page_numbers {
            self.page_decoration(number.to_string(), self.theme.page_number_align, false, false)?;
        }
        self.pages.push(std::mem::take(&mut self.commands));
        Ok(())
    }

    pub(super) fn next_page(&mut self) -> Result<(), String> {
        self.finish_page()?;
        self.column = 0;
        self.note_bottom = [self.theme.margin; 2];
        self.y = self.theme.margin;
        self.obstacles.clear();
        self.background();
        Ok(())
    }

    pub(super) fn advance_flow(&mut self) -> Result<(), String> {
        if self.column + 1 < self.theme.columns {
            self.column += 1;
            self.y = self.theme.margin;
            self.obstacles.clear();
            Ok(())
        } else {
            self.next_page()
        }
    }

    pub(super) fn ensure_room(&mut self, height: f32) -> Result<(), String> {
        if height > self.height - 2.0 * self.theme.margin {
            return Err("Content is taller than the available page area".to_string());
        }
        if self.y + height > self.bottom() {
            self.advance_flow()?;
        }
        Ok(())
    }

    pub(super) fn paragraph_rtl(&self, spans: &[RichSpan]) -> bool {
        resolve_direction(spans, self.theme.text_direction(), self.column_rtl)
    }

    pub(super) fn line_style(&self, spans: &[RichSpan]) -> LineStyle {
        self.primitive_line_style("paragraph",spans,self.theme.font_size,self.theme.line_height,self.theme.text_color)
    }

    pub(super) fn primitive_line_style(&self,id:&str,spans:&[RichSpan],size:f32,height:f32,color:[u8;3])->LineStyle{
        let p=self.theme.primitive(id);
        let (size,height)=p.metrics(size,height);
        LineStyle{size,height,color:p.color.unwrap_or(color),rtl:self.paragraph_rtl(spans)}
    }

    pub(super) fn span(&self, style: LineStyle, left_pad: f32, right_pad: f32) -> (f32, f32) {
        let (left, right) = self.column_bounds();
        let (mut start, mut end) = (left + left_pad, right - right_pad);
        for obstacle in &self.obstacles {
            let (s, e) = obstacle.available_span(self.y, style.height, left, right);
            start = start.max(s + left_pad);
            end = end.min(e - right_pad);
        }
        (start, end)
    }

    // Search near the last successful line length and bracket the boundary
    // with exact contextual measurements. Never emit an estimated-width line.
    pub(super) fn fit(&mut self, tokens: &[RichToken], start: usize, width: f32, style: LineStyle, hint: usize)
        -> Option<(usize, Vec<RichSpan>)>
    {
        let count = fit_prefix(tokens.len() - start, hint, |count| {
            let spans = tokens_to_line_spans(&tokens[start..start + count]);
            self.measure.measure(self.fonts, &spans, style.size, style.height, style.rtl) <= width
        })?;
        let end = start + count;
        Some((end, tokens_to_line_spans(&tokens[start..end])))
    }

    pub(super) fn emit(&mut self, mut spans: Vec<RichSpan>, start: f32, end: f32, style: LineStyle) {
        if !self.theme.primitives.0.is_empty() {
            for span in &mut spans { span.foreground=self.theme.primitives.inline_color(span); }
        }
        let decorations = if spans.iter().any(|span| span.strikethrough || span.link.is_some()) {
            self.measure.decorations(self.fonts, &spans, style.size, style.height, style.rtl, start, end, self.y, style.color)
        } else { Vec::new() };
        self.commands.push(DrawCmd::RichLine {
            spans, x_start: start, x_end: end, y: self.y, font_size: style.size,
            line_height: style.height, color: style.color, rtl: style.rtl,
        });
        self.commands.extend(decorations);
    }

    pub(super) fn wrap(
        &mut self, spans: &[RichSpan], style: LineStyle,
        left_pad: f32, right_pad: f32, after_gap: f32, marker: Option<&str>,
    ) -> Result<Option<usize>, String> {
        let mut first_page = None;
        let tokens = spans_to_tokens(spans);
        let mut index = 0;
        let mut hint = INITIAL_HINT;
        while index < tokens.len() {
            self.ensure_room(style.height)?;
            let (start, end) = self.span(style, left_pad, right_pad);
            let fit = if end > start { self.fit(&tokens, index, end - start, style, hint) } else { None };
            let Some((next, line)) = fit else {
                // If a float blocks the first word, advance to a usable line.
                // If it cannot fit on a clear page, fail rather than clip it.
                let full_width = self.column_width() - left_pad - right_pad;
                if self.obstacles.is_empty() || self.fit(&tokens[index..index + 1], 0, full_width, style, 1).is_none() {
                    return Err("Unbreakable text is wider than the available line; split the word or reduce the font size".to_string());
                }
                self.y += style.height;
                continue;
            };
            // Keep the first or final two lines together when possible.
            // Do not guess the next line width around an active float.
            if self.theme.widow_control && next < tokens.len()
                && self.y + 2.0 * style.height > self.bottom()
                && 2.0 * style.height <= self.height - 2.0 * self.theme.margin
                && self.obstacles.iter().all(|obstacle| obstacle.bottom() <= self.y)
            {
                let remaining_fits = self.fit(&tokens, next,
                    self.column_width() - left_pad - right_pad, style, next - index)
                    .is_some_and(|(end, _)| end == tokens.len());
                if index == 0 || remaining_fits {
                    self.advance_flow()?;
                    continue;
                }
            }
            if index == 0 {
                if let Some(marker) = marker {
                    let marker_style = LineStyle { color: self.theme.accent_color, ..style };
                    let (a, b) = if style.rtl { (end + 2.0, end + right_pad) } else { (start - left_pad, start - 2.0) };
                    let span=self.theme.primitives.automatic_bold(&RichSpan::plain(marker),marker_style.color);
                    if self.theme.primitive("list")!=Default::default() && (b<=a || self.measure.measure(self.fonts,std::slice::from_ref(&span),marker_style.size,marker_style.height,marker_style.rtl)>b-a) {
                        return Err("List marker does not fit its indentation; increase list padding".into());
                    }
                    self.emit(vec![span], a, b, marker_style);
                }
            }
            first_page.get_or_insert(self.pages.len());
            self.emit(line, start, end, style);
            self.y += style.height;
            hint = next - index;
            index = next;
        }
        self.y += after_gap;
        Ok(first_page)
    }

    pub(super) fn push_block(
        &mut self, block: &Block, monsters: &HashMap<String, Monster>,
    ) -> Result<(), String> {
        match block {
            Block::Component { .. } | Block::Callout(_) => return Err("Component must be expanded by load_document before layout".into()),
            Block::FullBleed { path, .. } => {
                if self.commands.len() != 1 || self.column != 0 || self.y != self.theme.margin {
                    return Err("Full-bleed artwork must begin an empty physical page; add @pagebreak before it".into());
                }
                let asset = crate::assets::read_asset(std::path::Path::new(path))?;
                self.commands.push(DrawCmd::FullBleed { asset });
            }
            Block::Float(spec) => self.place_float(spec)?,
            Block::Grid(spec) => self.grid(spec)?,
            Block::Frame(_) | Block::Vector(_) => self.design_block(block)?,
            Block::Accordion(spec) => self.accordion(spec)?,
            Block::Tabs(spec) => self.tabs(spec)?,
            Block::BarChart(chart) => self.bar_chart(chart)?,
            Block::Place(spec) => self.place_text(spec)?,
            Block::SideNote(spec) => self.side_note(spec)?,
            Block::NoteDefinition { .. } | Block::NotesPlaceholder { .. } => return Err("Notes must be expanded before layout".into()),
            Block::Toc { .. } | Block::Index { .. } => return Err("TOC/index requires pagination resolution".into()),
            Block::PageBreak => {
                if self.commands.len() > 1 { self.next_page()?; }
            }
            Block::Heading { level, spans, anchor } => {
                let start_page = self.pages.len();
                let start_command = self.commands.len();
                let first_page = self.heading(*level, spans)?;
                if let Some(page) = first_page {
                    let commands = if page == self.pages.len() { &mut self.commands } else { &mut self.pages[page] };
                    let offset = if page == start_page { start_command } else { 0 };
                    let location = commands.iter().skip(offset).find_map(|cmd| match cmd {
                        DrawCmd::RichLine { x_start, y, .. } => Some((*x_start, *y)),
                        _ => None,
                    });
                    if let Some((x, y)) = location {
                        commands.push(DrawCmd::Bookmark { anchor: anchor.clone(), title: crate::parser::plain_text(spans), level: *level, x, y });
                    }
                }
                if let Some(id) = anchor {
                    let page = first_page.ok_or_else(|| format!("Empty anchored heading: {id}"))?;
                    let initial = if self.theme.page_numbers { u64::from(self.theme.page_number_start) } else { 1 };
                    self.anchor_pages.insert(id.clone(), initial + page as u64);
                }
            }
            Block::Paragraph(spans) => {
                self.paragraph_block(spans)?;
            }
            Block::ListItem { ordered, index, spans } => {
                self.list_item(*ordered,*index,spans)?;
            }
            Block::Circle { cx, cy, r, pad } => self.circle(*cx, *cy, *r, *pad)?,
            Block::StatBlock { id } => {
                let monster = monsters.get(id).ok_or_else(|| format!("Unknown StatBlock ID: {id}"))?;
                self.statblock(monster)?;
            }
            Block::Image { path, width, caption, .. } => self.image(path, *width, caption.as_deref())?,
            Block::CodeBlock { lang, code } => self.code_block(lang, code)?,
            Block::Table { headers, rows } => self.table(headers, rows)?,
            Block::Blockquote(inner) => self.quote(inner)?,
            Block::HorizontalRule => self.rule()? ,
            Block::PluginBlock { .. } => return Err("Custom plugins are not supported in paged output yet".to_string()),
        }
        Ok(())
    }

    pub(super) fn checkpoint(&self, blocks: usize) -> Option<FlowCheckpoint> {
        if !self.obstacles.is_empty() {
            return None;
        }
        Some(FlowCheckpoint {
            blocks,
            finished_pages: self.pages.len(),
            command_count: self.commands.len(),
            y: self.y,
            column: self.column,
            note_bottom: self.note_bottom,
        })
    }

    pub(super) fn restore(&mut self, pages: &[Vec<DrawCmd>], checkpoint: FlowCheckpoint) {
        // Checkpoints are private and constructed from the same page list.
        self.pages = pages[..checkpoint.finished_pages].to_vec();
        self.commands = pages[checkpoint.finished_pages][..checkpoint.command_count].to_vec();
        self.y = checkpoint.y;
        self.column = checkpoint.column;
        self.note_bottom = checkpoint.note_bottom;
        self.obstacles.clear();
    }

    pub(super) fn finish(mut self) -> Result<Vec<Vec<DrawCmd>>, String> {
        self.finish_page()?;
        Ok(self.pages)
    }
}

pub fn layout_pages(doc: &LoadedDoc, font_system: &mut FontSystem) -> Result<Vec<Vec<DrawCmd>>, String> {
    layout_pages_bounded(doc, font_system, usize::MAX)
}

pub(super) fn layout_pages_bounded(doc: &LoadedDoc, font_system: &mut FontSystem, limit: usize) -> Result<Vec<Vec<DrawCmd>>, String> {
    doc.theme.validate()?;
    if !validate_references(&doc.blocks)? && !crate::parser::has_toc(&doc.blocks) {
        let mut flow = PageFlow::for_document(doc, font_system);
        flow.page_limit = limit;
        for block in &doc.blocks {
            flow.push_block(block, &doc.monsters)?;
        }
        return flow.finish();
    }

    // Forward references can change line widths and therefore pagination.
    // Resolve against the previous pass, then accept only a fixed point.
    // Bound the number of passes so an oscillating layout cannot hang watch.
    const MAX_REFERENCE_PASSES: usize = 8;
    let initial = if doc.theme.page_numbers { u64::from(doc.theme.page_number_start) } else { 1 };
    let mut known = HashMap::new();
    for _ in 0..MAX_REFERENCE_PASSES {
        let mut flow = PageFlow::for_document(doc, font_system);
        flow.page_limit = limit;
        for block in &doc.blocks {
            match block {
                Block::Toc { title, entries, .. } | Block::Index { title, entries } => flow.toc(title, entries, &known, initial)?,
                Block::Paragraph(spans) => {
                    let resolved = Block::Paragraph(resolve_spans(spans, &known, initial)?);
                    flow.push_block(&resolved, &doc.monsters)?;
                }
                Block::ListItem { ordered, index, spans } => {
                    let resolved = Block::ListItem {
                        ordered: *ordered, index: *index, spans: resolve_spans(spans, &known, initial)?,
                    };
                    flow.push_block(&resolved, &doc.monsters)?;
                }
                _ => flow.push_block(block, &doc.monsters)?,
            }
        }
        if flow.anchor_pages == known {
            return flow.finish();
        }
        known = std::mem::take(&mut flow.anchor_pages);
    }
    Err("Page references or TOC did not converge after 8 layout passes; simplify the layout".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn adaptive_breaks_match_greedy_on_bilingual_styled_text() {
        let mut fonts = FontSystem::new();
        let theme = Theme::default();
        let mut flow = PageFlow::new(&theme, &mut fonts);
        let fixtures = [
            vec![RichSpan::plain("The explorers read the manuscript near the ancient castle. Numbers 123 and punctuation: words.")],
            vec![RichSpan::plain("في أعماق المكتبة القديمة تتراكم المخطوطات والقصص. يقرأ الباحثون النص العربي مع الأرقام 123 والرموز.")],
            vec![
                RichSpan::plain("Arabic العربية "),
                RichSpan { bold: true, ..RichSpan::plain("كتاب bold نص") },
                RichSpan::plain(" -- 12.34: "),
                RichSpan { italic: true, ..RichSpan::plain("English and العربية.") },
                RichSpan::plain(" More words in mixed direction."),
            ],
        ];
        for spans in &fixtures {
            let tokens = spans_to_tokens(spans);
            for rtl in [false, true] {
                let style = LineStyle { size: 12.0, height: 18.0, color: [0; 3], rtl };
                for width in [85.0, 125.0, 220.0, 360.0, 480.0] {
                    let mut index = 0;
                    let mut hint = INITIAL_HINT;
                    while index < tokens.len() {
                        let mut expected = None;
                        for end in index + 1..=tokens.len() {
                            let candidate = tokens_to_line_spans(&tokens[index..end]);
                            let measured = flow.measure.measure(flow.fonts, &candidate, style.size, style.height, style.rtl);
                            if measured > width {
                                break;
                            }
                            expected = Some(end);
                        }
                        let actual = flow.fit(&tokens, index, width, style, hint);
                        assert_eq!(actual.as_ref().map(|(end, _)| *end), expected,
                            "rtl={rtl}, width={width}, index={index}");
                        let Some((end, line)) = actual else { break; };
                        assert!(flow.measure.measure(flow.fonts, &line, style.size, style.height, style.rtl) <= width);
                        hint = end - index;
                        index = end;
                    }
                }
            }
        }
    }
}

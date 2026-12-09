//! Editable reflowable Word documents. This is not a fixed-layout conversion.
//! Use a small explicit OOXML subset and fail for unsupported decorative
//! shapes rather than silently pretending to reproduce their print geometry.
use std::collections::HashMap;
use std::fmt::Write as _;
use std::io::Write as _;
use std::path::Path;
use zip::{CompressionMethod, ZipWriter};
use zip::write::SimpleFileOptions;
use crate::assets::{RasterAsset, read_asset};
use crate::parser::{Block, LoadedDoc, RichSpan, resolve_direction, first_strong_direction};
use super::html::{esc_xml, validate_semantic_blocks};
use super::output::StagedOutput;

const W: &str = "http://schemas.openxmlformats.org/wordprocessingml/2006/main";
const R: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
const REL: &str = "http://schemas.openxmlformats.org/package/2006/relationships";
const XML: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#;

pub struct DocxRenderer;

fn color(rgb: [u8; 3]) -> String { format!("{:02X}{:02X}{:02X}", rgb[0], rgb[1], rgb[2]) }
fn twip(points: f32) -> u32 { (points * 20.0).round() as u32 }
fn emu(points: f32) -> u32 { (points * 12700.0).round() as u32 }

fn ensure_xml(text: &str) -> Result<(), String> {
    if text.chars().any(|c| !matches!(c, '\t' | '\n' | '\r') && (c < '\u{20}' || c == '\u{fffe}' || c == '\u{ffff}')) {
        return Err("DOCX content contains a character forbidden in XML 1.0".into());
    }
    Ok(())
}

struct Builder<'a> {
    doc: &'a LoadedDoc,
    relationships: String,
    next_rel: usize,
    assets: Vec<(String, RasterAsset)>,
    anchors: HashMap<String, (usize, String)>,
    column_width: f32,
    rtl: bool,
}

impl<'a> Builder<'a> {
    fn new(doc: &'a LoadedDoc) -> Self {
        let mut anchors = HashMap::new();
        for block in &doc.blocks {
            if let Block::Heading { anchor: Some(id), .. } = block {
                let number = anchors.len() + 1;
                anchors.insert(id.clone(), (number, format!("sifr_{number}")));
            }
        }
        let (w, _) = doc.theme.page_dimensions();
        let columns = f32::from(doc.theme.columns);
        let column_width = (w - 2.0 * doc.theme.margin - (columns - 1.0) * doc.theme.column_gap) / columns;
        Self { doc, relationships: format!("{XML}<Relationships xmlns=\"{REL}\"><Relationship Id=\"rId1\" Type=\"{R}/styles\" Target=\"styles.xml\"/>"),
            next_rel: 2, assets: Vec::new(), anchors, column_width,
            rtl: crate::parser::document_is_rtl(doc) }
    }

    fn relation(&mut self, kind: &str, target: &str, external: bool) -> String {
        let id = format!("rId{}", self.next_rel);
        self.next_rel += 1;
        let mode = if external { " TargetMode=\"External\"" } else { "" };
        write!(self.relationships, "<Relationship Id=\"{id}\" Type=\"{R}/{kind}\" Target=\"{}\"{mode}/>", esc_xml(target)).unwrap();
        id
    }

    fn run(&mut self, span: &RichSpan) -> Result<String, String> {
        ensure_xml(&span.text)?;
        let mut props = String::new();
        if span.code {
            props.push_str("<w:rFonts w:ascii=\"Courier New\" w:hAnsi=\"Courier New\" w:cs=\"Courier New\"/>");
        }
        if span.bold { props.push_str("<w:b/><w:bCs/>"); }
        if span.italic { props.push_str("<w:i/><w:iCs/>"); }
        if span.strikethrough { props.push_str("<w:strike/>"); }
        if let Some(rgb) = self.doc.theme.primitives.inline_color(span).or(span.link.as_ref().map(|_| self.doc.theme.accent_color)) {
            write!(props, "<w:color w:val=\"{}\"/>", color(rgb)).unwrap();
        }
        if span.link.is_some() { props.push_str("<w:u w:val=\"single\"/>"); }
        if first_strong_direction(std::slice::from_ref(span)) == Some(true) {
            props.push_str("<w:rtl/>");
        }
        let mut body = String::new();
        // Word treats tabs and explicit line breaks as elements, not literal
        // XML whitespace. The ordinary parser already folds body lines.
        let text = span.text.replace("\r\n", "\n").replace('\r', "\n");
        for (i, line) in text.split('\n').enumerate() {
            if i != 0 { body.push_str("<w:br/>"); }
            for (j, part) in line.split('\t').enumerate() {
                if j != 0 { body.push_str("<w:tab/>"); }
                write!(body, "<w:t xml:space=\"preserve\">{}</w:t>", esc_xml(part)).unwrap();
            }
        }
        let run = format!("<w:r><w:rPr>{props}</w:rPr>{body}</w:r>");
        match span.link.as_deref() {
            Some(link) if link.starts_with('#') => {
                let (_, target) = self.anchors.get(&link[1..])
                    .ok_or_else(|| format!("Unknown DOCX internal link: {link}"))?;
                Ok(format!("<w:hyperlink w:anchor=\"{target}\">{run}</w:hyperlink>"))
            }
            Some(link) if crate::layout::safe_external_link(link) => {
                ensure_xml(link)?;
                let id = self.relation("hyperlink", link, true);
                Ok(format!("<w:hyperlink r:id=\"{id}\">{run}</w:hyperlink>"))
            }
            Some(link) => Err(format!("Unsupported DOCX link: {link}")),
            None => Ok(run),
        }
    }

    fn paragraph(&mut self, spans: &[RichSpan], style: &str, anchor: Option<&str>) -> Result<String, String> {
        let rtl = resolve_direction(spans, self.doc.theme.text_direction(), self.rtl);
        self.paragraph_aligned(spans, style, anchor, rtl, "start")
    }

    fn paragraph_aligned(&mut self, spans: &[RichSpan], style: &str, anchor: Option<&str>,
        rtl: bool, align: &str) -> Result<String, String> {
        // Logical alignment avoids left/right mirroring under w:bidi.
        let bidi = u8::from(rtl);
        let mut result = format!("<w:p><w:pPr><w:pStyle w:val=\"{style}\"/><w:bidi w:val=\"{bidi}\"/><w:jc w:val=\"{align}\"/></w:pPr>");
        let bookmark = anchor.and_then(|id| self.anchors.get(id)).cloned();
        if let Some((id, name)) = &bookmark {
            write!(result, "<w:bookmarkStart w:id=\"{id}\" w:name=\"{name}\"/>").unwrap();
        }
        for span in spans { result.push_str(&self.run(span)?); }
        if let Some((id, _)) = bookmark { write!(result, "<w:bookmarkEnd w:id=\"{id}\"/>").unwrap(); }
        result.push_str("</w:p>");
        Ok(result)
    }

    fn table(&mut self, rows: &[Vec<Vec<RichSpan>>], has_header: bool) -> Result<String, String> {
        let columns = rows.first().map_or(0, Vec::len);
        if columns == 0 || columns > 64 || rows.iter().any(|row| row.len() != columns) {
            return Err("Invalid DOCX table geometry".into());
        }
        let p=self.doc.theme.primitive(if has_header {"table"}else{"grid"});
        let width = twip(self.column_width / columns as f32).max(1);
        let table_rtl = if has_header {
            let header: Vec<_> = rows[0].iter().flatten().cloned().collect();
            resolve_direction(&header, self.doc.theme.text_direction(), self.rtl)
        } else { self.rtl };
        let bidi = if table_rtl { "<w:bidiVisual/>" } else { "<w:bidiVisual w:val=\"0\"/>" };
        let mut out = format!("<w:tbl><w:tblPr>{bidi}<w:tblW w:w=\"5000\" w:type=\"pct\"/><w:tblBorders>");
        for edge in ["top","left","bottom","right","insideH","insideV"] {
            let size=p.border_width.map(|v|(v*8.0).round() as u32).unwrap_or(4);
            let val=if size==0 {"nil"}else{"single"};
            write!(out,"<w:{edge} w:val=\"{val}\" w:sz=\"{size}\" w:color=\"{}\"/>",color(p.border_color.unwrap_or([208,208,208]))).unwrap();
        }
        out.push_str("</w:tblBorders><w:tblLayout w:type=\"fixed\"/></w:tblPr><w:tblGrid>");
        for _ in 0..columns { write!(out, "<w:gridCol w:w=\"{width}\"/>").unwrap(); }
        out.push_str("</w:tblGrid>");
        for (index, row) in rows.iter().enumerate() {
            let header = has_header && index == 0;
            out.push_str("<w:tr>");
            if header { out.push_str("<w:trPr><w:tblHeader/></w:trPr>"); }
            for cell in row {
                write!(out, "<w:tc><w:tcPr><w:tcW w:w=\"{width}\" w:type=\"dxa\"/>").unwrap();
                if header || (!has_header && p.background.is_some()) {
                    write!(out,"<w:shd w:fill=\"{}\" w:val=\"clear\"/>",color(p.background.unwrap_or(self.doc.theme.card_bg))).unwrap();
                }
                if let Some(padding)=p.padding {
                    out.push_str("<w:tcMar>");
                    for edge in ["top","left","bottom","right"]{write!(out,"<w:{edge} w:w=\"{}\" w:type=\"dxa\"/>",twip(padding)).unwrap();}
                    out.push_str("</w:tcMar>");
                }
                out.push_str("</w:tcPr>");
                let spans=cell.iter().map(|s| {
                    let mut span=if header {self.doc.theme.primitives.automatic_bold(s,p.color.unwrap_or(self.doc.theme.text_color))}else{s.clone()};
                    span.foreground=self.doc.theme.primitives.inline_color(&span).or(p.color);
                    span
                }).collect::<Vec<_>>();
                out.push_str(&self.paragraph(&spans,if has_header && (p.font_size.is_some() || p.line_height.is_some()) {"TableCell"}else{"Normal"},None)?);
                out.push_str("</w:tc>");
            }
            out.push_str("</w:tr>");
        }
        out.push_str("</w:tbl>");
        Ok(out)
    }

    fn image(&mut self, path: &str, alt: &str, width: Option<f32>, caption: Option<&str>) -> Result<String, String> {
        ensure_xml(alt)?;
        let asset = read_asset(Path::new(path))?;
        self.image_asset(asset,alt,width.or(self.doc.theme.primitive("image").width),caption)
    }

    fn image_asset(&mut self, asset:RasterAsset, alt:&str, width:Option<f32>, caption:Option<&str>)->Result<String,String>{
        ensure_xml(alt)?;
        let ratio = asset.height as f32 / asset.width as f32;
        let (_, page_height) = self.doc.theme.page_dimensions();
        let w = width.unwrap_or(asset.width as f32).min(self.column_width)
            .min((page_height - 2.0 * self.doc.theme.margin - 30.0) / ratio);
        if !w.is_finite() || w <= 0.0 { return Err("Invalid DOCX image size".into()); }
        let (cx, cy) = (emu(w).max(1), emu(w * ratio).max(1));
        let number = self.assets.len() + 1;
        let filename = format!("media/image{number}.{}", asset.kind.extension());
        let id = self.relation("image", &filename, false);
        let alt = esc_xml(alt);
        self.assets.push((filename, asset));
        let mut out = format!(r#"<w:p><w:pPr><w:jc w:val="center"/></w:pPr><w:r><w:drawing>
<wp:inline distT="0" distB="0" distL="0" distR="0"><wp:extent cx="{cx}" cy="{cy}"/>
<wp:docPr id="{number}" name="Image {number}" descr="{alt}"/>
<a:graphic><a:graphicData uri="http://schemas.openxmlformats.org/drawingml/2006/picture"><pic:pic>
<pic:nvPicPr><pic:cNvPr id="{number}" name="Image {number}" descr="{alt}"/><pic:cNvPicPr/></pic:nvPicPr>
<pic:blipFill><a:blip r:embed="{id}"/><a:stretch><a:fillRect/></a:stretch></pic:blipFill>
<pic:spPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="{cx}" cy="{cy}"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom></pic:spPr>
</pic:pic></a:graphicData></a:graphic></wp:inline></w:drawing></w:r></w:p>"#);
        if let Some(caption) = caption {
            out.push_str(&self.paragraph(&[RichSpan { italic: true, foreground:self.doc.theme.primitive("caption").color, ..RichSpan::plain(caption) }], "Normal", None)?);
        }
        Ok(out)
    }

    fn frame(&mut self, frame:&crate::parser::FrameSpec)->Result<String,String>{
        frame.validate(0)?;
        let style=&frame.style;
        let columns=usize::from(frame.columns);
        let inner=self.column_width-2.0*style.inset();
        let cell=(inner-style.gap*(columns-1) as f32)/columns as f32;
        if cell<12.0 { return Err("DOCX component container is too narrow".into()); }
        let original=self.column_width;
        let outer_width=twip(original);
        let padding=twip(style.padding);
        let blend=|rgb:[u8;3]|{
            let bg=self.doc.theme.page_bg;
            let mut out=[0;3];
            for i in 0..3 {out[i]=(rgb[i] as f32*style.opacity+bg[i] as f32*(1.0-style.opacity)).round() as u8;}
            color(out)
        };
        let mut props=String::new();
        if let Some(ink)=style.border_color {
            let size=(style.border_width*8.0).round().max(2.0) as u32;
            props.push_str("<w:tcBorders>");
            for edge in ["top","left","bottom","right"] {
                write!(props,"<w:{edge} w:val=\"single\" w:sz=\"{size}\" w:color=\"{}\"/>",blend(ink)).unwrap();
            }
            props.push_str("</w:tcBorders>");
        }
        if let Some(fill)=style.fill { write!(props,"<w:shd w:val=\"clear\" w:fill=\"{}\"/>",blend(fill)).unwrap(); }
        props.push_str("<w:tcMar>");
        for edge in ["top","left","bottom","right"] { write!(props,"<w:{edge} w:w=\"{padding}\" w:type=\"dxa\"/>").unwrap(); }
        props.push_str("</w:tcMar>");
        let bidi=if self.rtl {"<w:bidiVisual/>"}else{"<w:bidiVisual w:val=\"0\"/>"};
        let mut out=format!("<w:tbl><w:tblPr>{bidi}<w:tblW w:w=\"{outer_width}\" w:type=\"dxa\"/><w:tblLayout w:type=\"fixed\"/></w:tblPr><w:tblGrid><w:gridCol w:w=\"{outer_width}\"/></w:tblGrid><w:tr><w:tc><w:tcPr><w:tcW w:w=\"{outer_width}\" w:type=\"dxa\"/>{props}</w:tcPr>");
        let cell_width=twip(cell);
        let gap=twip(style.gap/2.0);
        write!(out,"<w:tbl><w:tblPr>{bidi}<w:tblW w:w=\"{}\" w:type=\"dxa\"/><w:tblCellSpacing w:w=\"{gap}\" w:type=\"dxa\"/><w:tblLayout w:type=\"fixed\"/></w:tblPr><w:tblGrid>",twip(inner)).unwrap();
        for _ in 0..columns {write!(out,"<w:gridCol w:w=\"{cell_width}\"/>").unwrap();}
        out.push_str("</w:tblGrid>");
        for row in frame.children.chunks(columns) {
            out.push_str("<w:tr><w:trPr><w:cantSplit/></w:trPr>");
            for i in 0..columns {
                write!(out,"<w:tc><w:tcPr><w:tcW w:w=\"{cell_width}\" w:type=\"dxa\"/></w:tcPr>").unwrap();
                if let Some(child)=row.get(i){
                    self.column_width=cell;
                    let result=match child {
                        Block::Paragraph(spans) => {
                            let rtl = resolve_direction(spans, style.text_direction(self.doc.theme.text_direction()), self.rtl);
                            self.paragraph_aligned(&crate::parser::styled_spans(spans,style), "Normal", None, rtl, style.align.as_str())
                        }
                        Block::Heading{spans,level,..} => {
                            let rtl = resolve_direction(spans, style.text_direction(self.doc.theme.text_direction()), self.rtl);
                            self.paragraph_aligned(&crate::parser::styled_spans(spans,style), &format!("Heading{}",level), None, rtl, style.align.as_str())
                        }
                        Block::Vector(spec)=>self.image_asset(super::vector::asset(spec)?,&spec.alt,Some(spec.width),None)
                            .map(|s|s.replace("<w:jc w:val=\"center\"/>",&format!("<w:jc w:val=\"{}\"/>",style.align.as_str()))),
                        other=>self.block(other),
                    };
                    self.column_width=original;
                    let result=result?;
                    let ends_with_paragraph=result.ends_with("</w:p>");
                    out.push_str(&result);
                    if !ends_with_paragraph { out.push_str("<w:p/>"); }
                } else { out.push_str("<w:p/>"); }
                out.push_str("</w:tc>");
            }
            out.push_str("</w:tr>");
        }
        out.push_str("</w:tbl><w:p><w:pPr><w:spacing w:before=\"0\" w:after=\"0\" w:line=\"20\" w:lineRule=\"exact\"/></w:pPr></w:p></w:tc></w:tr></w:tbl>");
        let spacer=|points:f32|if points>0.0 { format!("<w:p><w:pPr><w:spacing w:before=\"0\" w:after=\"0\" w:line=\"{}\" w:lineRule=\"exact\"/></w:pPr></w:p>",twip(points).max(1)) } else { String::new() };
        Ok(format!("{}{out}{}",spacer(style.margin_before),spacer(style.margin_after)))
    }

    fn block(&mut self, block: &Block) -> Result<String, String> {
        match block {
            Block::Heading { level, spans, anchor } =>
                self.paragraph(spans, &format!("Heading{}", (*level).clamp(1,6)), anchor.as_deref()),
            Block::Paragraph(spans) => self.paragraph(spans, "Normal", None),
            Block::ListItem { ordered, index, spans } => {
                let mut text = vec![RichSpan::plain(if *ordered { format!("{index}. ") } else { "• ".to_owned() })];
                text.extend_from_slice(spans);
                self.paragraph(&text, "ListParagraph", None)
            }
            Block::Table { headers, rows } => {
                let mut data = vec![headers.clone()];
                data.extend_from_slice(rows);
                self.table(&data, true)
            }
            Block::Frame(frame) => self.frame(frame),
            Block::Vector(spec) => self.image_asset(super::vector::asset(spec)?, &spec.alt, Some(spec.width), None),
            Block::Grid(grid) => {
                let columns = usize::from(grid.columns);
                let data: Vec<_> = grid.cells.chunks(columns).map(|row| {
                    let mut row = row.to_vec();
                    row.resize_with(columns, Vec::new);
                    row
                }).collect();
                self.table(&data, false)
            }
            Block::Image { path, alt, width, caption } => self.image(path, alt, *width, caption.as_deref()),
            Block::FullBleed { path, alt } => self.image(path, alt, Some(self.column_width), None),
            Block::Float(spec) if spec.image.is_some() =>
                self.image(spec.image.as_deref().unwrap(), &spec.alt, Some(spec.width), None),
            Block::Float(_) | Block::Circle { .. } => Err("DOCX does not reproduce decorative float shapes; remove the shape or use PDF".into()),
            Block::Place(spec) => self.paragraph(&paint_spans(&spec.spans,self.doc.theme.primitive("positioned").color), "Normal", None),
            Block::SideNote(spec) => self.paragraph(&paint_spans(&spec.spans,self.doc.theme.primitive("side_note").color), "Quote", None),
            Block::Accordion(spec) => {
                let mut result = self.paragraph(&[RichSpan::plain(&spec.title)], "Heading3", None)?;
                result.push_str(&self.paragraph(&spec.spans, "Normal", None)?);
                Ok(result)
            }
            Block::Tabs(spec) => {
                let mut result = self.paragraph(&[RichSpan::plain(&spec.title)], "Heading3", None)?;
                for panel in &spec.panels {
                    result.push_str(&self.paragraph(&[RichSpan::plain(&panel.title)], "Heading4", None)?);
                    result.push_str(&self.paragraph(&panel.spans, "Normal", None)?);
                }
                Ok(result)
            }
            Block::BarChart(chart) => {
                let mut rows = Vec::new();
                rows.push(vec![vec![RichSpan::plain(&chart.title)], vec![RichSpan::plain(&chart.unit)]]);
                for item in &chart.rows {
                    rows.push(vec![vec![RichSpan::plain(&item.label)], vec![RichSpan::plain(chart.displayed_value(item.value))]]);
                }
                self.table(&rows, true)
            }
            Block::StatBlock { id } => {
                let m = self.doc.monsters.get(id).ok_or_else(|| format!("Unknown StatBlock: {id}"))?.clone();
                let ink=self.doc.theme.primitive("stat_block").color;
                let mut out = self.paragraph(&[RichSpan{foreground:ink,..RichSpan::plain(m.name)}], "Heading3", None)?;
                for text in [m.kind, format!("AC: {} | HP: {}", m.ac, m.hp), m.stats, m.action] {
                    out.push_str(&self.paragraph(&[RichSpan{foreground:ink,..RichSpan::plain(text)}], "Normal", None)?);
                }
                Ok(out)
            }
            Block::Toc { title, entries, .. } | Block::Index { title, entries } => {
                let mut out = self.paragraph(&[RichSpan::plain(title)], "Heading2", None)?;
                for entry in entries {
                    let span = RichSpan { link: Some(format!("#{}", entry.anchor)), ..RichSpan::plain(&entry.title) };
                    out.push_str(&self.paragraph(&[span], "Normal", None)?);
                }
                Ok(out)
            }
            Block::Blockquote(inner) => {
                let mut out = String::new();
                for block in inner {
                    match block {
                        Block::Paragraph(spans) => out.push_str(&self.paragraph(spans, "Quote", None)?),
                        _ => return Err("Unsupported DOCX blockquote child".into()),
                    }
                }
                Ok(out)
            }
            Block::CodeBlock { code, .. } => {
                let mut out = String::new();
                for line in code.split('\n') {
                    out.push_str(&self.paragraph(&[RichSpan { code: true, ..RichSpan::plain(line) }], "Code", None)?);
                }
                Ok(out)
            }
            Block::PageBreak => Ok("<w:p><w:r><w:br w:type=\"page\"/></w:r></w:p>".into()),
            Block::HorizontalRule => {
                let p=self.doc.theme.primitive("horizontal_rule");
                let size=p.border_width.map(|v|(v*8.0).round() as u32).unwrap_or(6);
                let val=if size==0{"nil"}else{"single"};
                Ok(format!("<w:p><w:pPr><w:pBdr><w:bottom w:val=\"{val}\" w:sz=\"{size}\" w:color=\"{}\"/></w:pBdr></w:pPr></w:p>",color(p.border_color.unwrap_or([160,160,160]))))
            }
            Block::Component { .. } | Block::Callout(_) | Block::NoteDefinition { .. } | Block::NotesPlaceholder { .. } | Block::PluginBlock { .. } =>
                Err("Unexpanded or unsupported block in DOCX".into()),
        }
    }

    fn document(&mut self) -> Result<String, String> {
        let mut out = format!(r#"{XML}<w:document xmlns:w="{W}" xmlns:r="{R}" xmlns:wp="http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:pic="http://schemas.openxmlformats.org/drawingml/2006/picture"><w:body>"#);
        for block in &self.doc.blocks {
            out.push_str(&self.block(block)?);
        }
        let (w, h) = self.doc.theme.page_dimensions();
        let margin = twip(self.doc.theme.margin);
        let cols = self.doc.theme.columns;
        let gap = twip(self.doc.theme.column_gap);
        let bidi = if self.rtl { "<w:bidi/>" } else { "" };
        write!(out, r#"<w:sectPr><w:pgSz w:w="{}" w:h="{}"/><w:pgMar w:top="{margin}" w:right="{margin}" w:bottom="{margin}" w:left="{margin}" w:header="0" w:footer="0" w:gutter="0"/><w:cols w:num="{cols}" w:space="{gap}"/>{bidi}</w:sectPr></w:body></w:document>"#, twip(w), twip(h)).unwrap();
        Ok(out)
    }
}


fn paint_spans(spans:&[RichSpan],ink:Option<[u8;3]>)->Vec<RichSpan>{
    spans.iter().map(|s|RichSpan{foreground:s.foreground.or(ink),..s.clone()}).collect()
}

fn styles(doc: &LoadedDoc) -> Result<String, String> {
    let font=doc.theme.font_family.as_deref().unwrap_or("Arial");
    ensure_xml(font)?;
    let font=esc_xml(font);
    let lang=esc_xml(doc.publication.language(crate::parser::document_is_rtl(doc)));
    let theme=&doc.theme;
    let size=(theme.font_size*2.0).round() as u32;
    let mut out=format!(r#"{XML}<w:styles xmlns:w="{W}"><w:docDefaults><w:rPrDefault><w:rPr><w:rFonts w:ascii="{font}" w:hAnsi="{font}" w:cs="{font}" w:eastAsia="{font}"/><w:color w:val="{}"/><w:sz w:val="{size}"/><w:szCs w:val="{size}"/><w:lang w:val="{lang}" w:bidi="{lang}" w:eastAsia="{lang}"/></w:rPr></w:rPrDefault><w:pPrDefault><w:pPr><w:spacing w:after="120" w:line="{}" w:lineRule="atLeast"/></w:pPr></w:pPrDefault></w:docDefaults>"#,color(theme.text_color),twip(theme.line_height));
    let props=|p:crate::primitives::StyleOverride,default_size:Option<f32>,default_color:Option<[u8;3]>|{
        let mut r=String::new();
        if let Some(v)=p.font_size.or(default_size){let v=(v*2.0).round() as u32;write!(r,"<w:sz w:val=\"{v}\"/><w:szCs w:val=\"{v}\"/>").unwrap();}
        if let Some(v)=p.color.or(default_color){write!(r,"<w:color w:val=\"{}\"/>",color(v)).unwrap();}
        r
    };
    let spacing=|p:crate::primitives::StyleOverride,before:Option<u32>,after:Option<u32>|{
        let mut s=String::new();
        if let Some(v)=before{write!(s," w:before=\"{v}\"").unwrap();}
        if let Some(v)=p.space_after.map(twip).or(after){write!(s," w:after=\"{v}\"").unwrap();}
        if let Some(v)=p.line_height {write!(s," w:line=\"{}\" w:lineRule=\"atLeast\"",twip(v)).unwrap();}
        if s.is_empty(){s}else{format!("<w:spacing{s}/>")}
    };
    let normal=theme.primitive("paragraph");
    write!(out,r#"<w:style w:type="paragraph" w:default="1" w:styleId="Normal"><w:name w:val="Normal"/><w:pPr>{}</w:pPr><w:rPr>{}</w:rPr></w:style>"#,spacing(normal,None,None),props(normal,None,None)).unwrap();
    for level in 1..=6 {
        let defaults=crate::primitives::heading_defaults(level);
        let p=theme.primitive(crate::primitives::heading_id(level));
        let r=props(p,Some(theme.font_size+defaults.size_delta),Some(theme.accent_color));
        write!(out,r#"<w:style w:type="paragraph" w:styleId="Heading{level}"><w:name w:val="heading {level}"/><w:basedOn w:val="Normal"/><w:next w:val="Normal"/><w:qFormat/><w:pPr><w:keepNext/><w:keepLines/>{}<w:outlineLvl w:val="{}"/></w:pPr><w:rPr><w:b/><w:bCs/>{r}</w:rPr></w:style>"#,spacing(p,Some(200),Some(100)),level-1).unwrap();
    }
    let list=theme.primitive("list");
    let list_pad=list.padding.map(|v|format!("<w:ind w:start=\"{}\"/>",twip(v))).unwrap_or_default();
    write!(out,r#"<w:style w:type="paragraph" w:styleId="ListParagraph"><w:name w:val="List Paragraph"/><w:basedOn w:val="Normal"/><w:pPr>{}{list_pad}</w:pPr><w:rPr>{}</w:rPr></w:style>"#,spacing(list,None,None),props(list,None,None)).unwrap();
    let quote=theme.primitive("quotation");
    let mut border=String::new();
    if quote.border_color.is_some()||quote.border_width.is_some(){
        let size=(quote.border_width.unwrap_or(2.0)*8.0).round() as u32;
        let val=if size==0{"nil"}else{"single"};
        write!(border,"<w:pBdr><w:left w:val=\"{val}\" w:sz=\"{size}\" w:color=\"{}\"/></w:pBdr>",color(quote.border_color.unwrap_or(theme.accent_color))).unwrap();
    }
    let pad=twip(quote.padding.unwrap_or(12.0));
    write!(out,r#"<w:style w:type="paragraph" w:styleId="Quote"><w:name w:val="Quote"/><w:basedOn w:val="Normal"/><w:pPr>{border}{}<w:ind w:left="{pad}" w:right="{pad}"/></w:pPr><w:rPr><w:i/><w:iCs/>{}</w:rPr></w:style>"#,spacing(quote,None,None),props(quote,None,None)).unwrap();
    let code=theme.primitive("code_block");
    let shading=code.background.map(|c|format!("<w:shd w:val=\"clear\" w:fill=\"{}\"/>",color(c))).unwrap_or_default();
    let indent=code.padding.map(|v|format!("<w:ind w:left=\"{}\" w:right=\"{}\"/>",twip(v),twip(v))).unwrap_or_default();
    write!(out,r#"<w:style w:type="paragraph" w:styleId="Code"><w:name w:val="Code"/><w:basedOn w:val="Normal"/><w:pPr>{shading}{}{indent}</w:pPr><w:rPr><w:rFonts w:ascii="Courier New" w:hAnsi="Courier New"/>{}</w:rPr></w:style>"#,spacing(code,None,Some(0)),props(code,None,None)).unwrap();
    let table=theme.primitive("table");
    write!(out,r#"<w:style w:type="paragraph" w:styleId="TableCell"><w:name w:val="Table Cell"/><w:basedOn w:val="Normal"/><w:pPr>{}</w:pPr><w:rPr>{}</w:rPr></w:style></w:styles>"#,spacing(table,None,None),props(table,None,None)).unwrap();
    Ok(out)
}

impl DocxRenderer {
    pub fn render(doc: &LoadedDoc, path: &Path) -> Result<(), String> {
        doc.theme.validate()?;
        doc.publication.validate()?;
        validate_semantic_blocks(&doc.blocks, true)?;
        ensure_xml(&doc.title)?;
        let authors = doc.publication.authors.join("; ");
        let description = doc.publication.description.as_deref().unwrap_or("");
        ensure_xml(&authors)?;
        ensure_xml(description)?;
        let mut builder = Builder::new(doc);
        let document = builder.document()?;
        let styles = styles(doc)?;
        builder.relationships.push_str("</Relationships>");
        let core = format!(r#"{XML}<cp:coreProperties xmlns:cp="http://schemas.openxmlformats.org/package/2006/metadata/core-properties" xmlns:dc="http://purl.org/dc/elements/1.1/"><dc:title>{}</dc:title><dc:creator>{}</dc:creator><dc:description>{}</dc:description><dc:language>{}</dc:language></cp:coreProperties>"#, esc_xml(&doc.title), esc_xml(&authors), esc_xml(description), esc_xml(doc.publication.language(builder.rtl)));
        let types = format!(r#"{XML}<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Default Extension="png" ContentType="image/png"/><Default Extension="jpg" ContentType="image/jpeg"/><Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/><Override PartName="/word/styles.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.styles+xml"/><Override PartName="/docProps/core.xml" ContentType="application/vnd.openxmlformats-package.core-properties+xml"/></Types>"#);
        let roots = format!(r#"{XML}<Relationships xmlns="{REL}"><Relationship Id="rId1" Type="{R}/officeDocument" Target="word/document.xml"/><Relationship Id="rId2" Type="http://schemas.openxmlformats.org/package/2006/relationships/metadata/core-properties" Target="docProps/core.xml"/></Relationships>"#);
        let mut output = StagedOutput::new(path, &doc.watched_files)?;
        let mut zip = ZipWriter::new(output.file());
        let options = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
        for (name, xml) in [("[Content_Types].xml", types), ("_rels/.rels", roots),
            ("word/document.xml", document), ("word/styles.xml", styles),
            ("word/_rels/document.xml.rels", builder.relationships), ("docProps/core.xml", core)] {
            zip.start_file(name, options).map_err(|e| e.to_string())?;
            zip.write_all(xml.as_bytes()).map_err(|e| e.to_string())?;
        }
        for (name, asset) in builder.assets {
            zip.start_file(format!("word/{name}"), options).map_err(|e| e.to_string())?;
            zip.write_all(&asset.bytes).map_err(|e| e.to_string())?;
        }
        zip.finish().map_err(|e| e.to_string())?;
        output.commit(&doc.watched_files)
    }
}

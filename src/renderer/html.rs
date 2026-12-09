use std::collections::HashMap;
use std::path::Path;
use crate::parser::{Block, LoadedDoc, Monster, RichSpan, first_strong_direction};
use crate::theme::Theme;

pub struct HtmlRenderer;

impl HtmlRenderer {
    pub fn render(doc: &LoadedDoc, out_path: &Path) -> Result<(), String> {
        export_html(doc, out_path)
    }
}

pub(crate) fn esc_xml(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn spans_to_html(spans: &[RichSpan], anchor_paths: Option<&HashMap<String, String>>, theme:&Theme) -> String {
    let mut out = String::new();
    for sp in spans {
        let escaped = esc_xml(&sp.text);
        let mut s = escaped;
        if sp.code {
            s = format!("<code>{}</code>", s);
        }
        if sp.bold {
            s = format!("<strong>{}</strong>", s);
        }
        if sp.italic {
            s = format!("<em>{}</em>", s);
        }
        if sp.strikethrough {
            s = format!("<del>{}</del>", s);
        }
        if let Some(url) = sp.link.as_deref().filter(|url| safe_link(url)) {
            let mapped = url.strip_prefix('#').and_then(|id| anchor_paths.and_then(|paths| paths.get(id))).map(String::as_str).unwrap_or(url);
            s = format!("<a href=\"{}\">{}</a>", esc_xml(mapped), s);
        }
        if let Some(color) = theme.primitives.inline_color(sp) { s = format!("<span style=\"color:{}\">{s}</span>",rgb_hex(color)); }
        out.push_str(&s);
    }
    out
}

fn safe_link(url: &str) -> bool {
    if url.is_empty() || url.chars().any(|c| c.is_control() || c.is_whitespace()) {
        return false;
    }
    if let Some((scheme, _)) = url.split_once(':') {
        ["https", "http", "mailto"].iter().any(|allowed| scheme.eq_ignore_ascii_case(allowed))
    } else {
        true
    }
}

fn css_string(value: &str) -> String {
    let mut escaped = String::new();
    for c in value.chars() {
        if c == '"' || c == '\\' || c == '<' || c == '>' || c.is_control() {
            escaped.push_str(&format!("\\{:x} ", c as u32));
        } else {
            escaped.push(c);
        }
    }
    escaped
}

fn rgb_hex(c: [u8; 3]) -> String {
    format!("#{:02X}{:02X}{:02X}", c[0], c[1], c[2])
}

pub(crate) fn doc_is_rtl(doc: &LoadedDoc) -> bool {
    match doc.theme.dir.as_deref() {
        Some(d) if d.eq_ignore_ascii_case("rtl") => return true,
        Some(d) if d.eq_ignore_ascii_case("ltr") => return false,
        _ => {}
    }
    doc.blocks.iter().find_map(|b| match b {
        Block::Heading { spans, .. } | Block::Paragraph(spans) | Block::ListItem { spans, .. } =>
            first_strong_direction(spans),
        Block::StatBlock { id } => doc.monsters.get(id).and_then(|m| first_strong_direction(&[RichSpan::plain(&m.name)])),
        Block::Frame(_) => crate::parser::first_direction(b),
        _ => None,
    }).unwrap_or(false)
}

pub(crate) fn build_theme_css(theme: &Theme, rtl: bool) -> String {
    let font = css_string(theme.font_family.as_deref().unwrap_or("sans-serif"));
    let _ = rtl; // Direction is declared on the XHTML/HTML elements.
    let mut css=format!(
        r#"body {{
    font-family: "{font}", "Amiri", "Noto Naskh Arabic", sans-serif;
    background: {bg};
    color: {fg};
    margin: 0;
    padding: 2rem 1rem;
    line-height: 1.7;
}}
.book-page {{ max-width: 740px; margin: 0 auto; }}
.sifr-float-shape {{ background: {shape}; }}
.sifr-grid {{ clear: both; margin-block: 1em; }}
.sifr-frame {{ box-sizing:border-box; clear:both; min-width:0; overflow-wrap:anywhere; break-inside:avoid; }}
.sifr-frame > div {{ min-width:0; }}
.sifr-vector svg {{ vertical-align:top; max-width:100%; height:auto; }}
.sifr-frame > div > p, .sifr-frame > div > h1, .sifr-frame > div > h2, .sifr-frame > div > h3, .sifr-frame > div > h4, .sifr-frame > div > h5, .sifr-frame > div > h6 {{ margin:0; border:0; padding:0; }}
.sifr-accordion {{ clear: both; background: {card}; padding: 0.8em 1em; margin-block: 1em; }}
.sifr-accordion summary {{ cursor: pointer; font-weight: bold; }}
.sifr-accordion summary:focus-visible {{ outline: 2px solid {acc}; outline-offset: 4px; }}
.sifr-tabs {{ clear: both; margin-block: 1em; border: 1px solid {acc}; padding: 0.8em; min-width: 0; }}
.sifr-tab-row {{ display: flex; flex-wrap: wrap; gap: 0.35em; }}
.sifr-tab-choice {{ position: absolute; width: 1px; height: 1px; opacity: 0; }}
.sifr-tab-choice + label {{ background: {card}; color: {fg}; padding: 0.5em 0.8em; cursor: pointer; order: 0; }}
.sifr-tab-choice:checked + label {{ border-bottom: 3px solid {acc}; font-weight: bold; }}
.sifr-tab-choice:focus-visible + label {{ outline: 2px solid {acc}; outline-offset: 2px; }}
.sifr-tab-panel {{ flex: 0 0 100%; order: 1; overflow-wrap: anywhere; }}
.sifr-tab-choice:not(:checked) + label + .sifr-tab-panel {{ display: none; }}
.sifr-chart {{ clear: both; text-align: start; }}
.sifr-chart figcaption {{ color: {fg}; font-weight: bold; font-size: 1.05em; }}
.sifr-bar-track {{ background: {card}; height: 0.7em; margin-block-start: 0.3em; }}
.sifr-bar-value {{ background: {acc}; height: 100%; }}
.sifr-positioned, .sifr-sidenote {{ background: {card}; padding: 0.6em; margin-block: 0.75em; }}
.sifr-grid-cell {{ min-width: 0; overflow-wrap: anywhere; padding: 10pt; background: {card}; border-block-start: 1.5pt solid {acc}; }}
h1 {{ color: {acc}; border-bottom: 2px solid {acc}; padding-bottom: 0.35rem; }}
h2, h5 {{ color: {acc}; }}
.stat-block {{ background: {card}; border-block: 3.5px solid {acc}; padding: 1rem; margin: 1.5rem 0; clear: both; }}
.stat-block h3, .stat-meta {{ color: {acc}; }}
.stat-nums {{ text-align: left; }}
.shape-circle {{ float: inline-start; border-radius: 50%; background: {shape}; shape-outside: circle(50%); margin-inline-end: 1rem; }}
.page-break {{ break-before: page; }}
code {{
    background: rgba(0,0,0,0.06);
    padding: 0.15em 0.4em;
    border-radius: 3px;
    font-family: "JetBrains Mono", "Fira Code", monospace;
    font-size: 0.9em;
}}
pre {{
    background: #f4f2ed;
    color: #202124;
    padding: 1rem;
    border-radius: 6px;
    overflow-x: auto;
    text-align: left;
}}
pre code {{
    background: transparent;
    padding: 0;
    color: inherit;
}}
blockquote {{
    border-inline-start: 4px solid {acc};
    margin: 1rem 0;
    padding: 0.5rem 1rem;
    background: rgba(0,0,0,0.03);
    font-style: italic;
}}
hr {{
    border: 0;
    border-top: 1px solid {acc};
    margin: 2rem 0;
    opacity: 0.4;
}}
table {{
    border-collapse: collapse;
    margin: 1rem 0;
    width: 100%;
}}
th, td {{
    border: 1px solid rgba(0,0,0,0.15);
    padding: 0.5rem 0.75rem;
    text-align: start;
}}
th {{
    background: {card};
    font-weight: bold;
}}
figure {{
    margin: 1.5rem 0;
    text-align: center;
}}
figure img {{
    max-width: 100%;
    height: auto;
}}
figcaption {{
    font-size: 0.9em;
    color: #666;
    margin-top: 0.5rem;
}}
a {{
    color: {acc};
    text-decoration: underline;
}}
del {{
    opacity: 0.6;
}}
"#,
        bg = rgb_hex(theme.page_bg),
        fg = rgb_hex(theme.text_color),
        acc = rgb_hex(theme.accent_color),
        card = rgb_hex(theme.card_bg),
        shape = rgb_hex(theme.shape_color),
    );
    css.push_str(&primitive_css(theme));
    css
}


fn primitive_css(theme:&Theme)->String {
    use std::fmt::Write;
    let mut css=String::new();
    for d in crate::primitives::CATALOG {
        let Some(selector)=d.selector else {continue};
        let p=theme.primitive(d.id);
        if p==Default::default(){continue;}
        let mut declarations=String::new();
        if let Some(v)=p.font_size {write!(declarations,"font-size:{v}pt;").unwrap();}
        if let Some(v)=p.line_height {write!(declarations,"line-height:{v}pt;").unwrap();}
        if let Some(v)=p.color {write!(declarations,"color:{};",rgb_hex(v)).unwrap();if d.id=="heading1"{write!(declarations,"border-bottom-color:{};",rgb_hex(v)).unwrap();}}
        if let Some(v)=p.space_after {write!(declarations,"margin-bottom:{v}pt;").unwrap();}
        if let Some(v)=p.padding {if d.id=="list"{writeln!(css,"ol,ul{{padding-inline-start:{v}pt;}}").unwrap();}else if d.id!="table"{write!(declarations,"padding:{v}pt;").unwrap();}}
        if let Some(v)=p.background {if d.id!="table"{write!(declarations,"background:{};",rgb_hex(v)).unwrap();}}
        if let Some(v)=p.border_color {if d.id!="table"{write!(declarations,"border-color:{};",rgb_hex(v)).unwrap();}}
        if let Some(v)=p.border_width {if d.id!="table"{let property=match d.id{"quotation"=>"border-inline-start-width","grid"=>"border-block-start-width","horizontal_rule"=>"border-top-width",_=>"border-width"};write!(declarations,"{property}:{v}pt;").unwrap();}}
        if let Some(v)=p.width {write!(declarations,"width:{v}pt;").unwrap();}
        if !declarations.is_empty(){
            writeln!(css,"{selector}{{{declarations}}}").unwrap();
            if d.id=="quotation" {
                let mut text=String::new();
                if let Some(v)=p.color{write!(text,"color:{};",rgb_hex(v)).unwrap();}
                if let Some(v)=p.font_size{write!(text,"font-size:{v}pt;").unwrap();}
                if let Some(v)=p.line_height{write!(text,"line-height:{v}pt;").unwrap();}
                if !text.is_empty(){writeln!(css,"blockquote > p{{{text}}}").unwrap();}
            }
            if (d.heading.is_some()||d.id=="paragraph")&&p.space_after.is_some(){
                writeln!(css,".sifr-frame > div > {selector}{{margin-bottom:{}pt;}}",p.space_after.unwrap()).unwrap();
            }
        }
        if d.id=="table" {
            let mut cells=String::new();
            if let Some(v)=p.padding{write!(cells,"padding:{v}pt;").unwrap();}
            if let Some(v)=p.border_color{write!(cells,"border-color:{};",rgb_hex(v)).unwrap();}
            if let Some(v)=p.border_width{write!(cells,"border-width:{v}pt;").unwrap();}
            if !cells.is_empty(){writeln!(css,"table.sifr-table th,table.sifr-table td{{{cells}}}").unwrap();}
            if let Some(v)=p.background{writeln!(css,"table.sifr-table th{{background:{};}}",rgb_hex(v)).unwrap();}
        }
    }
    css
}

pub(crate) fn blocks_to_html_body(blocks: &[Block], monsters: &HashMap<String, Monster>, forced_dir: Option<&str>, anchor_paths: Option<&HashMap<String, String>>, interactive: bool, document_rtl: bool, theme:&Theme) -> String {
    let mut body = String::new();
    let mut active_list: Option<bool> = None;
    let mut tab_group = 0usize;
    
    let close_list = |active: &mut Option<bool>, out: &mut String| {
        if let Some(ordered) = active.take() {
            out.push_str(if ordered { "</ol>\n" } else { "</ul>\n" });
        }
    };
    
    for b in blocks {
        match b {
            Block::ListItem { ordered, spans, .. } => {
                if active_list != Some(*ordered) {
                    close_list(&mut active_list, &mut body);
                    body.push_str(if *ordered { "<ol>\n" } else { "<ul>\n" });
                    active_list = Some(*ordered);
                }
                let dir_attr = if crate::parser::resolve_direction(spans, forced_dir, document_rtl) { " dir=\"rtl\"" } else { " dir=\"ltr\"" };
                body.push_str(&format!("  <li{dir_attr}>{}</li>\n", spans_to_html(spans, anchor_paths, theme)));
            }
            _ => {
                close_list(&mut active_list, &mut body);
                match b {
                    Block::NoteDefinition { .. } | Block::NotesPlaceholder { .. } => unreachable!("semantic validation rejects unexpanded notes"),
                    Block::Toc { title, entries, .. } | Block::Index { title, entries } => {
                        let class = if matches!(b, Block::Index { .. }) { "sifr-index" } else { "sifr-toc" };
                        body.push_str(&format!("<nav class=\"{class}\" aria-label=\"{}\"><h2>{}</h2><ol>\n", esc_xml(title), esc_xml(title)));
                        for entry in entries {
                            let href = anchor_paths.and_then(|paths| paths.get(&entry.anchor).cloned())
                                .unwrap_or_else(|| format!("#{}", entry.anchor));
                            body.push_str(&format!(
                                "<li style=\"margin-inline-start:{}em\"><a href=\"{}\">{}</a></li>\n",
                                entry.level.saturating_sub(1), esc_xml(&href), esc_xml(&entry.title)
                            ));
                        }
                        body.push_str("</ol></nav>\n");
                    }
                    Block::Heading { level, spans, anchor } => {
                        let tag = format!("h{}", (*level).clamp(1, 6));
                        let dir_attr = if crate::parser::resolve_direction(spans, forced_dir, document_rtl) { " dir=\"rtl\"" } else { " dir=\"ltr\"" };
                        let id_attr = anchor.as_ref().map(|id| format!(" id=\"{}\"", esc_xml(id))).unwrap_or_default();
                        body.push_str(&format!("<{tag}{dir_attr}{id_attr}>{}</{tag}>\n", spans_to_html(spans, anchor_paths, theme)));
                    }
                    Block::Paragraph(spans) => {
                        let dir_attr = if crate::parser::resolve_direction(spans, forced_dir, document_rtl) { " dir=\"rtl\"" } else { " dir=\"ltr\"" };
                        body.push_str(&format!("<p{dir_attr}>{}</p>\n", spans_to_html(spans, anchor_paths, theme)));
                    }
                    Block::Component { .. } | Block::Callout(_) => unreachable!("semantic validation rejects unexpanded components"),
                    Block::Float(spec) => {
                        use crate::parser::{FloatShape, FloatSide};
                        let side = if spec.side == FloatSide::Start { "inline-start" } else { "inline-end" };
                        let opposite = if spec.side == FloatSide::Start { "end" } else { "start" };
                        let style = format!("float:{side};clear:both;width:{}pt;max-width:100%;margin-inline-{opposite}:{}pt;margin-bottom:{}pt;",
                            spec.width, spec.padding, spec.padding);
                        if let Some(path) = &spec.image {
                            body.push_str(&format!("<img class=\"sifr-float\" src=\"{}\" alt=\"{}\" style=\"{style}height:auto;\" />\n",
                                esc_xml(path), esc_xml(&spec.alt)));
                        } else {
                            let height = spec.height.unwrap_or(spec.width);
                            let radius = if spec.shape == FloatShape::Circle { "border-radius:50%;shape-outside:circle(50%);" } else { "" };
                            body.push_str(&format!("<div class=\"sifr-float-shape\" aria-hidden=\"true\" style=\"{style}height:{height}pt;{radius}\"></div>\n"));
                        }
                    }
                    Block::Place(spec) => {
                        body.push_str(&format!("<aside class=\"sifr-positioned\">{}</aside>\n", spans_to_html(&spec.spans, anchor_paths, theme)));
                    }
                    Block::SideNote(spec) => {
                        body.push_str(&format!("<aside class=\"sifr-sidenote\">{}</aside>\n", spans_to_html(&spec.spans, anchor_paths, theme)));
                    }
                    Block::Accordion(spec) => {
                        let title = esc_xml(&spec.title);
                        let body_text = spans_to_html(&spec.spans, anchor_paths, theme);
                        let title_dir = if crate::parser::resolve_direction(&[RichSpan::plain(&spec.title)], forced_dir, document_rtl) { "rtl" } else { "ltr" };
                        let text_dir = if crate::parser::resolve_direction(&spec.spans, forced_dir, document_rtl) { "rtl" } else { "ltr" };
                        if interactive {
                            let open = if spec.open { " open" } else { "" };
                            body.push_str(&format!("<details class=\"sifr-accordion\"{open}><summary dir=\"{title_dir}\">{title}</summary><p dir=\"{text_dir}\">{body_text}</p></details>\n"));
                        } else {
                            body.push_str(&format!("<section class=\"sifr-accordion\"><h3 dir=\"{title_dir}\">{title}</h3><p dir=\"{text_dir}\">{body_text}</p></section>\n"));
                        }
                    }
                    Block::Tabs(spec) => {
                        let title = esc_xml(&spec.title);
                        tab_group += 1;
                        // Use native radio semantics: no JavaScript or fake ARIA
                        // tab roles. IDs include a reserved prefix and are checked
                        // against author anchors below.
                        let mut group = format!("sifr-tabs-{tab_group}");
                        while blocks.iter().any(|block| matches!(block,
                            Block::Heading { anchor: Some(id), .. } if id.starts_with(&format!("{group}-")))) {
                            group.push_str("-x");
                        }
                        if interactive {
                            body.push_str(&format!("<fieldset class=\"sifr-tabs\"><legend>{title}</legend><div class=\"sifr-tab-row\">\n"));
                        } else {
                            body.push_str(&format!("<section class=\"sifr-tabs\"><h3>{title}</h3>\n"));
                        }
                        for (index, panel) in spec.panels.iter().enumerate() {
                            let label = esc_xml(&panel.title);
                            let text = spans_to_html(&panel.spans, anchor_paths, theme);
                            let dir = if crate::parser::resolve_direction(&panel.spans, forced_dir, document_rtl) { "rtl" } else { "ltr" };
                            if interactive {
                                let checked = if index == spec.selected { " checked" } else { "" };
                                let id = format!("{group}-{index}");
                                body.push_str(&format!("<input class=\"sifr-tab-choice\" type=\"radio\" id=\"{id}\" name=\"{group}\" aria-controls=\"{id}-panel\"{checked}/><label for=\"{id}\">{label}</label><div class=\"sifr-tab-panel\" id=\"{id}-panel\" dir=\"{dir}\"><p>{text}</p></div>\n"));
                            } else {
                                body.push_str(&format!("<h4>{label}</h4><p dir=\"{dir}\">{text}</p>\n"));
                            }
                        }
                        body.push_str(if interactive { "</div></fieldset>\n" } else { "</section>\n" });
                    }
                    Block::BarChart(chart) => {
                        let chart_dir = if crate::parser::resolve_direction(&[RichSpan::plain(&chart.title)], forced_dir, document_rtl) { "rtl" } else { "ltr" };
                        body.push_str(&format!("<figure class=\"sifr-chart\" dir=\"{chart_dir}\"><figcaption>{}</figcaption><table><tbody>\n", esc_xml(&chart.title)));
                        for row in &chart.rows {
                            let fraction = 100.0 * f64::from(row.value) / f64::from(chart.maximum());
                            let value = esc_xml(&chart.displayed_value(row.value));
                            let label = esc_xml(&row.label);
                            let row_dir = if crate::parser::resolve_direction(&[RichSpan::plain(format!("{} — {}", row.label, chart.displayed_value(row.value)))], forced_dir, document_rtl) { "rtl" } else { "ltr" };
                            body.push_str(&format!("<tr><th scope=\"row\" dir=\"{row_dir}\">{label}</th><td dir=\"{row_dir}\">{value}"));
                            if interactive {
                                body.push_str(&format!("<div class=\"sifr-bar-track\" aria-hidden=\"true\"><div class=\"sifr-bar-value\" style=\"width:{fraction:.4}%\"></div></div>"));
                            }
                            body.push_str("</td></tr>\n");
                        }
                        body.push_str("</tbody></table></figure>\n");
                    }
                    Block::Frame(frame) => {
                        let style=&frame.style;
                        let color=|c:[u8;3]|format!("rgba({},{},{},{})",c[0],c[1],c[2],style.opacity);
                        let fill=style.fill.map(color).unwrap_or_else(||"transparent".into());
                        let border=style.border_color.map(color).unwrap_or_else(||"transparent".into());
                        let direction=if document_rtl {"rtl"}else{"ltr"};
                        body.push_str(&format!("<div class=\"sifr-frame\" dir=\"{direction}\" style=\"display:grid;grid-template-columns:repeat({},minmax(0,1fr));gap:{}pt;padding:{}pt;border:{}pt solid {border};background:{fill};margin-top:{}pt;margin-bottom:{}pt;text-align:{}\">",
                            frame.columns,style.gap,style.padding,style.border_width,style.margin_before,style.margin_after,style.align.as_str()));
                        for child in &frame.children {
                            let child=match child {
                                Block::Paragraph(s)=>Block::Paragraph(crate::parser::styled_spans(s,style)),
                                Block::Heading{level,spans,anchor}=>Block::Heading{level:*level,spans:crate::parser::styled_spans(spans,style),anchor:anchor.clone()},
                                other=>other.clone()
                            };
                            body.push_str("<div>");
                            // Override direct text only. Nested frames retain their own styles and the document's grid order.
                            let child_dir = if matches!(&child, Block::Paragraph(_) | Block::Heading { .. }) {
                                style.text_direction(forced_dir)
                            } else { forced_dir };
                            body.push_str(&blocks_to_html_body(std::slice::from_ref(&child),monsters,child_dir,anchor_paths,interactive,document_rtl,theme));
                            body.push_str("</div>");
                        }
                        body.push_str("</div>\n");
                    }
                    Block::Vector(spec) => { body.push_str("<div class=\"sifr-vector\">"); body.push_str(&super::vector::svg(spec)); body.push_str("</div>\n"); }
                    Block::Grid(grid) => {
                        body.push_str(&format!("<div class=\"sifr-grid\" style=\"display:grid;grid-template-columns:repeat({},minmax(0,1fr));gap:{}pt;\">\n",
                            grid.columns, grid.gap));
                        for cell in &grid.cells {
                            let dir = if crate::parser::resolve_direction(cell, forced_dir, document_rtl) { "rtl" } else { "ltr" };
                            body.push_str(&format!("<div class=\"sifr-grid-cell\" dir=\"{dir}\">{}</div>\n", spans_to_html(cell, anchor_paths, theme)));
                        }
                        body.push_str("</div>\n");
                    }
                    Block::Circle { r, .. } => {
                        let d = (r * 2.0) as u32;
                        body.push_str(&format!(
                            "<div class=\"shape-circle\" style=\"width:{d}px;height:{d}px;\"></div>\n"
                        ));
                    }
                    Block::StatBlock { id } => {
                        if let Some(m) = monsters.get(id) {
                            body.push_str(&format!(
                                "<section class=\"stat-block\">\n<h3>{}</h3>\n<p><em>{}</em></p>\n<p class=\"stat-meta\" dir=\"ltr\">AC: {} | HP: {}</p>\n<p class=\"stat-nums\" dir=\"ltr\">{}</p>\n<p>{}</p>\n</section>\n",
                                esc_xml(&m.name), esc_xml(&m.kind), m.ac, m.hp, esc_xml(&m.stats), esc_xml(&m.action)
                            ));
                        }
                    }
                    Block::PageBreak => body.push_str("<hr class=\"page-break\" />\n"),
                    Block::FullBleed { path, alt } => {
                        body.push_str(&format!("<figure class=\"sifr-fullbleed\"><img src=\"{}\" alt=\"{}\" /></figure>\n",
                            esc_xml(path), esc_xml(alt)));
                    }
                    Block::Image { path, alt, width, caption } => {
                        let size = width.or(theme.primitive("image").width).filter(|v| v.is_finite() && *v > 0.0)
                            .map(|v| format!(" style=\"width:{v}pt\"")).unwrap_or_default();
                        body.push_str(&format!(
                            "<figure class=\"sifr-image\"><img src=\"{}\" alt=\"{}\"{size} />{}</figure>\n",
                            esc_xml(path),
                            esc_xml(alt),
                            caption.as_ref().map(|c| format!("<figcaption>{}</figcaption>", esc_xml(c))).unwrap_or_default()
                        ));
                    }
                    Block::CodeBlock { lang, code } => {
                        let highlighted = code.split('\n').map(|line| {
                            crate::parser::highlight::highlight_line(lang, line).iter().map(|span| {
                                let text = esc_xml(&span.text);
                                if let Some(color) = span.foreground {
                                    format!("<span style=\"color:{}\">{text}</span>", rgb_hex(color))
                                } else { text }
                            }).collect::<Vec<_>>().join("")
                        }).collect::<Vec<_>>().join("\n");
                        body.push_str(&format!(
                            "<pre dir=\"ltr\"><code class=\"language-{}\">{}</code></pre>\n",
                            esc_xml(lang), highlighted
                        ));
                    }
                    Block::Table { headers, rows } => {
                        body.push_str("<table class=\"sifr-table\">\n<thead><tr>\n");
                        for h in headers {
                            let dir = if crate::parser::resolve_direction(h, forced_dir, document_rtl) { "rtl" } else { "ltr" };
                            body.push_str(&format!("  <th dir=\"{dir}\">{}</th>\n", spans_to_html(h, anchor_paths, theme)));
                        }
                        body.push_str("</tr></thead>\n<tbody>\n");
                        for row in rows {
                            body.push_str("<tr>\n");
                            for cell in row {
                                let dir = if crate::parser::resolve_direction(cell, forced_dir, document_rtl) { "rtl" } else { "ltr" };
                                body.push_str(&format!("  <td dir=\"{dir}\">{}</td>\n", spans_to_html(cell, anchor_paths, theme)));
                            }
                            body.push_str("</tr>\n");
                        }
                        body.push_str("</tbody></table>\n");
                    }
                    Block::Blockquote(inner) => {
                        body.push_str("<blockquote>\n");
                        for b in inner {
                            if let Block::Paragraph(spans) = b {
                                let dir = if crate::parser::resolve_direction(spans, forced_dir, document_rtl) { "rtl" } else { "ltr" };
                                body.push_str(&format!("  <p dir=\"{dir}\">{}</p>\n", spans_to_html(spans, anchor_paths, theme)));
                            }
                        }
                        body.push_str("</blockquote>\n");
                    }
                    Block::HorizontalRule => {
                        body.push_str("<hr />\n");
                    }
                   Block::PluginBlock { plugin_name: _, data: _ } =>  {
                        // TODO: Implement plugin rendering
                    }
                    Block::ListItem { .. } => {}
                }
            }
        }
    }
    close_list(&mut active_list, &mut body);
    body
}

fn export_html(doc: &LoadedDoc, out_path: &Path) -> Result<(), String> {
    let html = render_document(doc)?;
    super::output::write_atomic(out_path, html.as_bytes(), &doc.watched_files)
}

pub(crate) fn render_document(doc: &LoadedDoc) -> Result<String, String> {
    validate_semantic_blocks(&doc.blocks, true)?;
    let rtl = doc_is_rtl(doc);
    doc.theme.effects.validate()?;
    let mut css = build_theme_css(&doc.theme, rtl);
    // HTML-only effects: semantic EPUB remains compatible with readers
    // that ignore or reject transparency/shadow CSS.
    let css_shadow = |s: crate::theme::Shadow| format!("{}pt {}pt {}pt rgba({},{},{},{})",
        s.offset_x, s.offset_y, s.blur, s.color[0], s.color[1], s.color[2], s.opacity);
    if let Some(shadow) = doc.theme.effects.text_shadow.filter(crate::theme::Shadow::visible) {
        css.push_str(&format!(".book-page {{ text-shadow: {}; }}\n", css_shadow(shadow)));
    }
    if let Some(shadow) = doc.theme.effects.box_shadow.filter(crate::theme::Shadow::visible) {
        css.push_str(&format!(".sifr-grid-cell, .sifr-positioned, .stat-block {{ box-shadow: {}; }}\n", css_shadow(shadow)));
    }
    use base64::Engine;
    let mut blocks = doc.blocks.clone();
    for block in &mut blocks {
        if let Some(path) = block.local_image_path_mut() {
            let asset = crate::assets::read_asset(Path::new(path))?;
            *path = format!("data:{};base64,{}", asset.kind.media_type(),
                base64::engine::general_purpose::STANDARD.encode(&asset.bytes));
        }
    }
    let body = blocks_to_html_body(&blocks, &doc.monsters, doc.theme.text_direction(), None, true, rtl,&doc.theme);
    doc.publication.validate()?;
    let lang = doc.publication.language(rtl);
    let mut metadata = String::new();
    for (name, value) in doc.publication.authors.iter().map(|v| ("author", v.as_str()))
        .chain([("description", doc.publication.description.as_deref()),
            ("publisher", doc.publication.publisher.as_deref()),
            ("identifier", doc.publication.identifier.as_deref())].into_iter()
            .filter_map(|(name, value)| value.map(|v| (name, v))))
    {
        metadata.push_str(&format!("<meta name=\"{name}\" content=\"{}\" />\n", esc_xml(value)));
    }
    let dir = if rtl { "rtl" } else { "ltr" };
    let html = format!(
        "<!DOCTYPE html>\n<html lang=\"{lang}\" dir=\"{dir}\">\n<head>\n<meta charset=\"utf-8\" />\n<title>{}</title>\n{metadata}<style>\n{css}</style>\n</head>\n<body>\n<main class=\"book-page\">\n{body}</main>\n</body>\n</html>\n",
        esc_xml(&doc.title)
    );
    Ok(html)
}

pub(crate) fn validate_semantic_blocks(blocks: &[Block], allow_images: bool) -> Result<(), String> {
    if crate::parser::validate_references(blocks)? {
        return Err("Page references require paginated PDF or PNG output; reflowable HTML and EPUB have no fixed page numbers".into());
    }
    for block in blocks {
        match block {
            Block::NoteDefinition { .. } | Block::NotesPlaceholder { .. } => return Err("Notes must be expanded by load_document before export".into()),
            Block::Component { .. } | Block::Callout(_) => return Err("Component must be expanded by load_document before export".into()),
            Block::Float(spec) => spec.validate()?,
            Block::Grid(spec) => spec.validate()?,
            Block::Frame(spec) => { spec.validate(0)?; validate_semantic_blocks(&spec.children,allow_images)?; }
            Block::Vector(spec) => spec.validate()?,
            Block::Place(spec) => spec.validate()?,
            Block::SideNote(spec) => spec.validate()?,
            Block::Accordion(spec) => spec.validate()?,
            Block::Tabs(spec) => spec.validate()?,
            Block::BarChart(chart) => chart.validate()?,
            Block::Image { .. } if !allow_images =>
                return Err("EPUB image packaging is not supported yet".to_string()),
            Block::PluginBlock { .. } =>
                return Err("Custom plugin rendering is not supported yet".to_string()),
            Block::Blockquote(inner) => validate_semantic_blocks(inner, allow_images)?,
            _ => {}
        }
    }
    Ok(())
}

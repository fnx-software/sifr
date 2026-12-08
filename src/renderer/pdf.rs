use std::collections::HashMap;
use std::f32::consts::TAU;
use std::fs;
use std::path::Path;
use cosmic_text::{fontdb, Attrs, Buffer, Family, FontSystem, Metrics, Shaping};
use krilla::color::rgb;
use krilla::geom::{PathBuilder as PdfPathBuilder, Point};
use krilla::num::NormalizedF32;
use krilla::page::PageSettings;
use krilla::paint::Fill;
use krilla::text::{Font as PdfFont, GlyphId, KrillaGlyph};
use krilla::Document;
use crate::layout::{DrawCmd, PositionedGlyph, measure_rich_width, span_attrs, directional_spans};
use crate::parser::LoadedDoc;
use super::Renderer;

pub struct PdfRenderer;

impl Renderer for PdfRenderer {
    fn render(
        doc: &LoadedDoc,
        pages: &[Vec<DrawCmd>],
        out_path: &Path,
        font_system: &mut FontSystem,
    ) -> Result<(), String> {
        let mut pdf_font_cache: HashMap<fontdb::ID, PdfFont> = HashMap::new();
        export_pdf(doc, pages, out_path, font_system, &mut pdf_font_cache)
    }
}

fn get_or_load_pdf_font(
    font_system: &FontSystem,
    cache: &mut HashMap<fontdb::ID, PdfFont>,
    font_id: fontdb::ID,
) -> Option<PdfFont> {
    if let Some(f) = cache.get(&font_id) {
        return Some(f.clone());
    }
    let font = font_system
        .db()
        .with_face_data(font_id, |data, index| PdfFont::new(data.to_vec().into(), index))
        .flatten()?;
    cache.insert(font_id, font.clone());
    Some(font)
}

fn export_pdf(
    doc: &LoadedDoc,
    pages: &[Vec<DrawCmd>],
    out_path: &Path,
    font_system: &mut FontSystem,
    pdf_font_cache: &mut HashMap<fontdb::ID, PdfFont>,
) -> Result<(), String> {
    let (page_w, page_h) = doc.theme.page_dimensions();
    let font_family = doc.theme.font_family.as_deref();
    let base_attrs = match font_family {
        Some(name) if !name.trim().is_empty() => Attrs::new().family(Family::Name(name.trim())),
        _ => Attrs::new(),
    };
    let mut document = Document::new();
    
    for page_cmds in pages {
        let settings = PageSettings::from_wh(page_w, page_h).ok_or("Invalid page dimensions")?;
        let mut pdf_page = document.start_page_with(settings);
        let mut surface = pdf_page.surface();
        
        for cmd in page_cmds {
            match cmd {
                DrawCmd::Rect { x, y, w, h, color } => {
                    let mut pb = PdfPathBuilder::new();
                    pb.move_to(*x, *y);
                    pb.line_to(x + w, *y);
                    pb.line_to(x + w, y + h);
                    pb.line_to(*x, y + h);
                    pb.close();
                    if let Some(path) = pb.finish() {
                        surface.set_fill(Some(Fill {
                            paint: rgb::Color::new(color[0], color[1], color[2]).into(),
                            opacity: NormalizedF32::ONE,
                            rule: Default::default(),
                        }));
                        surface.draw_path(&path);
                    }
                }
                DrawCmd::Circle { cx, cy, r, color } => {
                    let mut pb = PdfPathBuilder::new();
                    let steps = 48;
                    for i in 0..steps {
                        let angle = (i as f32 / steps as f32) * TAU;
                        let px = cx + r * angle.cos();
                        let py = cy + r * angle.sin();
                        if i == 0 { pb.move_to(px, py); } else { pb.line_to(px, py); }
                    }
                    pb.close();
                    if let Some(path) = pb.finish() {
                        surface.set_fill(Some(Fill {
                            paint: rgb::Color::new(color[0], color[1], color[2]).into(),
                            opacity: NormalizedF32::ONE,
                            rule: Default::default(),
                        }));
                        surface.draw_path(&path);
                    }
                }
                DrawCmd::RichLine { spans, x_start, x_end, y, font_size, line_height, color, rtl } => {
                    let directed = directional_spans(spans, *rtl);
                    let spans = &directed;
                    let line_w = measure_rich_width(font_system, spans, *font_size, *line_height, font_family);
                    let draw_x = if *rtl { x_end - line_w } else { *x_start };
                    let mut buf = Buffer::new(font_system, Metrics::new(*font_size, *line_height));
                    let (line_text_owned, positioned): (String, Vec<PositionedGlyph>) = {
                        let mut b = buf.borrow_with(font_system);
                        b.set_size(Some((line_w + 2.0).max(10.0)), Some(line_height * 1.5));
                        let pairs: Vec<(&str, Attrs<'_>)> = spans
                            .iter()
                            .map(|s| (s.text.as_str(), span_attrs(&base_attrs, s.bold, s.italic)))
                            .collect();
                        b.set_rich_text(pairs, &base_attrs, Shaping::Advanced, None);
                        let mut out = Vec::new();
                        let mut run_str = String::new();
                        for run in b.layout_runs() {
                            if run_str.is_empty() { run_str = run.text.to_string(); }
                            let baseline_y = y + run.line_y;
                            for g in run.glyphs {
                                let fsize = g.font_size.max(0.1);
                                let start = g.start.min(run.text.len());
                                let end = g.end.min(run.text.len()).max(start);
                                out.push(PositionedGlyph {
                                    font_id: g.font_id,
                                    font_size: fsize,
                                    x: draw_x + g.x + (fsize * g.x_offset),
                                    y: baseline_y - (fsize * g.y_offset),
                                    w: g.w,
                                    glyph_id: g.glyph_id,
                                    start,
                                    end,
                                });
                            }
                        }
                        (run_str, out)
                    };
                    surface.set_fill(Some(Fill {
                        paint: rgb::Color::new(color[0], color[1], color[2]).into(),
                        opacity: NormalizedF32::ONE,
                        rule: Default::default(),
                    }));
                    for pg in positioned {
                        if let Some(pdf_font) = get_or_load_pdf_font(font_system, pdf_font_cache, pg.font_id) {
                            let kg = KrillaGlyph::new(
                                GlyphId::new(pg.glyph_id as u32),
                                pg.w / pg.font_size, 0.0, 0.0, 0.0, pg.start..pg.end, None,
                            );
                            surface.draw_glyphs(
                                Point::from_xy(pg.x, pg.y),
                                &[kg],
                                pdf_font,
                                &line_text_owned,
                                pg.font_size,
                                false,
                            );
                        }
                    }
                }
            }
        }
        surface.finish();
        pdf_page.finish();
    }
    
    let pdf_bytes = document.finish().map_err(|e| format!("Failed to generate PDF: {e:?}"))?;
    let tmp = out_path.with_extension("tmp.pdf");
    fs::write(&tmp, pdf_bytes).map_err(|e| format!("Failed to write PDF: {e}"))?;
    fs::rename(&tmp, out_path).map_err(|e| format!("Failed to save PDF: {e}"))?;
    Ok(())
}

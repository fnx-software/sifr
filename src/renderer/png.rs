use std::fs;
use std::path::Path;
use cosmic_text::{Attrs, Buffer, Color as CosmicColor, Family, FontSystem, Metrics, Shaping, SwashCache};
use tiny_skia::{Color as SkiaColor, FillRule, Paint, PathBuilder as SkiaPathBuilder, Pixmap, Rect, Transform};
use crate::layout::{DrawCmd, measure_rich_width, span_attrs, directional_spans};
use crate::parser::LoadedDoc;

pub struct PngRenderer;

impl PngRenderer {
    pub fn render(
        doc: &LoadedDoc,
        pages: &[Vec<DrawCmd>],
        out_path: &Path,
        font_system: &mut FontSystem,
        swash_cache: &mut SwashCache,
    ) -> Result<(), String> {
        export_pngs(doc, pages, out_path, font_system, swash_cache)
    }
}

fn export_pngs(
    doc: &LoadedDoc,
    pages: &[Vec<DrawCmd>],
    out_path: &Path,
    font_system: &mut FontSystem,
    swash_cache: &mut SwashCache,
) -> Result<(), String> {
    let scale = 3.0_f32;
    let (page_w, page_h) = doc.theme.page_dimensions();
    let font_family = doc.theme.font_family.as_deref();
    let base_attrs = match font_family {
        Some(name) if !name.trim().is_empty() => Attrs::new().family(Family::Name(name.trim())),
        _ => Attrs::new(),
    };
    
    for (idx, page_cmds) in pages.iter().enumerate() {
        let mut pixmap = Pixmap::new((page_w * scale) as u32, (page_h * scale) as u32)
            .ok_or("Failed to create Pixmap")?;
        pixmap.fill(SkiaColor::WHITE);
        
        for cmd in page_cmds {
            match cmd {
                DrawCmd::Rect { x, y, w, h, color } => {
                    let mut paint = Paint::default();
                    paint.set_color_rgba8(color[0], color[1], color[2], 255);
                    if let Some(rect) = Rect::from_xywh(*x, *y, *w, *h) {
                        pixmap.fill_rect(rect, &paint, Transform::from_scale(scale, scale), None);
                    }
                }
                DrawCmd::Circle { cx, cy, r, color } => {
                    if let Some(path) = SkiaPathBuilder::from_circle(*cx, *cy, *r) {
                        let mut paint = Paint::default();
                        paint.anti_alias = true;
                        paint.set_color_rgba8(color[0], color[1], color[2], 255);
                        pixmap.fill_path(&path, &paint, FillRule::Winding, Transform::from_scale(scale, scale), None);
                    }
                }
                DrawCmd::RichLine { spans, x_start, x_end, y, font_size, line_height, color, rtl } => {
                    let directed = directional_spans(spans, *rtl);
                    let spans = &directed;
                    let fs_hi = font_size * scale;
                    let lh_hi = line_height * scale;
                    let line_w_hi = measure_rich_width(font_system, spans, fs_hi, lh_hi, font_family);
                    let draw_x_hi = if *rtl { (x_end * scale) - line_w_hi } else { x_start * scale };
                    let mut buf_hi = Buffer::new(font_system, Metrics::new(fs_hi, lh_hi));
                    let mut b_hi = buf_hi.borrow_with(font_system);
                    b_hi.set_size(Some((line_w_hi + 4.0).max(20.0)), Some(lh_hi * 1.5));
                    let pairs: Vec<(&str, Attrs<'_>)> = spans
                        .iter()
                        .map(|s| (s.text.as_str(), span_attrs(&base_attrs, s.bold, s.italic)))
                        .collect();
                    b_hi.set_rich_text(pairs, &base_attrs, Shaping::Advanced, None);
                    let mut paint = Paint::default();
                    b_hi.draw(swash_cache, CosmicColor::rgb(color[0], color[1], color[2]), |px, py, pw, ph, c| {
                        if c.a() == 0 { return; }
                        paint.set_color_rgba8(c.r(), c.g(), c.b(), c.a());
                        if let Some(rect) = Rect::from_xywh(draw_x_hi + px as f32, (y * scale) + py as f32, pw as f32, ph as f32) {
                            pixmap.fill_rect(rect, &paint, Transform::identity(), None);
                        }
                    });
                }
            }
        }
        
        let target = if pages.len() == 1 {
            out_path.to_path_buf()
        } else {
            let stem = out_path.file_stem().and_then(|s| s.to_str()).unwrap_or("page");
            out_path.with_file_name(format!("{stem}_p{}.png", idx + 1))
        };
        let tmp = target.with_extension("tmp.png");
        pixmap.save_png(&tmp).map_err(|e| format!("Failed to save PNG: {e}"))?;
        fs::rename(&tmp, &target).map_err(|e| format!("Failed to rename PNG: {e}"))?;
    }
    Ok(())
}

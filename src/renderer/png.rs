use std::io::Write;
use std::path::Path;
use cosmic_text::{Buffer, Color as CosmicColor, FontSystem, Metrics, SwashCache};
use tiny_skia::{Color as SkiaColor, FillRule, Paint, PathBuilder as SkiaPathBuilder, Pixmap, Rect, Transform};
use crate::layout::{DrawCmd, prepare_line};
use crate::parser::LoadedDoc;
use super::shadows;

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
    doc.theme.effects.validate()?;

    let targets: Vec<_> = (0..pages.len()).map(|idx| {
        if pages.len() == 1 {
            out_path.to_path_buf()
        } else {
            let stem = out_path.file_stem().and_then(|s| s.to_str()).unwrap_or("page");
            out_path.with_file_name(format!("{stem}_p{}.png", idx + 1))
        }
    }).collect();
    super::output::check_target(out_path, &doc.watched_files)?;
    for target in &targets { super::output::check_target(target, &doc.watched_files)?; }
    let mut staged = Vec::with_capacity(pages.len());
    for (idx, page_cmds) in pages.iter().enumerate() {
        let bytes = render_page_png(doc, page_cmds, font_system, swash_cache)?;
        let mut output = super::output::StagedOutput::new(&targets[idx], &doc.watched_files)?;
        output.file().write_all(&bytes).map_err(|e| format!("Failed to stage PNG: {e}"))?;
        output.seal()?;
        staged.push(output);
    }
    // Render every page before replacing any output. The final per-file
    // renames are atomic, but a multi-file set is not a filesystem transaction.
    for target in &targets { super::output::check_target(target, &doc.watched_files)?; }
    for output in staged { output.commit(&doc.watched_files)?; }
    Ok(())
}

/// Shared raster path for both PNG export and the isolated Studio preview.
pub(crate) fn render_page_png(doc: &LoadedDoc, page_cmds: &[DrawCmd], font_system: &mut FontSystem, swash_cache: &mut SwashCache) -> Result<Vec<u8>,String> {
    doc.theme.effects.validate()?;
    let scale = shadows::SCALE;
    let (page_w, page_h) = doc.theme.page_dimensions();
    let font_family = doc.theme.font_family.as_deref();
    let mut buf_hi = Buffer::new(font_system, Metrics::new(12.0 * scale, 18.0 * scale));
    let mut pixmap = Pixmap::new((page_w * scale) as u32, (page_h * scale) as u32)
        .ok_or("Failed to create Pixmap")?;
    pixmap.fill(SkiaColor::WHITE);
    
    for cmd in page_cmds {
        match cmd {
            DrawCmd::Link { .. } | DrawCmd::Bookmark { .. } => {}
            DrawCmd::FullBleed { asset } => {
                // Match the PDF crop relative to trim; the pixmap itself
                // clips the portions that extend beyond the trim.
                let bleed = doc.theme.bleed;
                let (x, y, w, h) = crate::assets::cover_geometry(asset, -bleed, -bleed,
                    page_w + 2.0 * bleed, page_h + 2.0 * bleed);
                let image = asset.pixmap()?;
                let transform = Transform::from_row(
                    w * scale / image.width() as f32, 0.0, 0.0,
                    h * scale / image.height() as f32, x * scale, y * scale);
                let mut paint = tiny_skia::PixmapPaint::default();
                paint.quality = tiny_skia::FilterQuality::Bilinear;
                pixmap.draw_pixmap(0, 0, image.as_ref(), &paint, transform, None);
            }
            DrawCmd::Image { asset, x, y, w, h } => {
                let image = asset.pixmap()?;
                let transform = Transform::from_row(
                    w * scale / image.width() as f32, 0.0, 0.0,
                    h * scale / image.height() as f32, x * scale, y * scale,
                );
                let mut paint = tiny_skia::PixmapPaint::default();
                paint.quality = tiny_skia::FilterQuality::Bilinear;
                pixmap.draw_pixmap(0, 0, image.as_ref(), &paint, transform, None);
            }
            DrawCmd::Vector { spec, x, y, scale: local } => super::vector::raster(&mut pixmap,spec,*x*scale,*y*scale,*local*scale)?,
            DrawCmd::BoxShadow { x, y, w, h } => {
                if let Some(image) = shadows::box_shadow(&doc.theme, *x, *y, *w, *h)? {
                    pixmap.draw_pixmap(image.x, image.y, image.pixmap.as_ref(), &tiny_skia::PixmapPaint::default(), Transform::identity(), None);
                }
            }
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
                let fs_hi = font_size * scale;
                let lh_hi = line_height * scale;
                if doc.theme.effects.text_shadow.is_some_and(|shadow| shadow.visible()) {
                    // The shared mask pass prepares this same high-resolution
                    // buffer, so the foreground can reuse it without reshaping.
                    if let Some(image) = shadows::text_shadow(cmd, &doc.theme, &mut buf_hi, font_system, swash_cache)? {
                        pixmap.draw_pixmap(image.x, image.y, image.pixmap.as_ref(), &tiny_skia::PixmapPaint::default(), Transform::identity(), None);
                    }
                } else {
                    prepare_line(&mut buf_hi, font_system, spans, fs_hi, lh_hi, font_family, *rtl);
                }
                let mut b_hi = buf_hi.borrow_with(font_system);
                let line_w_hi = b_hi.layout_runs().next().map(|run| run.line_w).unwrap_or(0.0);
                let draw_x_hi = if *rtl { (x_end * scale) - line_w_hi } else { x_start * scale };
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
    

    pixmap.encode_png().map_err(|e| format!("Failed to encode PNG: {e}"))
}

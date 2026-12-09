use std::collections::HashMap;
use std::f32::consts::TAU;
use std::path::Path;
use cosmic_text::{fontdb, Buffer, FontSystem, Metrics};
use krilla::color::rgb;
use krilla::action::LinkAction;
use krilla::destination::XyzDestination;
use krilla::outline::{Outline, OutlineNode};
use krilla::annotation::{LinkAnnotation, Target};
use krilla::geom::{PathBuilder as PdfPathBuilder, Point};
use krilla::num::NormalizedF32;
use krilla::page::PageSettings;
use krilla::paint::Fill;
use krilla::text::{Font as PdfFont, GlyphId, KrillaGlyph};
use krilla::Document;
use crate::layout::{DrawCmd, PositionedGlyph, prepare_line};
use crate::parser::LoadedDoc;
use super::Renderer;
use super::shadows;

pub struct PdfRenderer;

impl Renderer for PdfRenderer {
    fn render(
        doc: &LoadedDoc,
        pages: &[Vec<DrawCmd>],
        out_path: &Path,
        font_system: &mut FontSystem,
    ) -> Result<(), String> {
        let bytes = render_document(doc, pages, font_system)?;
        super::output::write_atomic(out_path, &bytes, &doc.watched_files)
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

// Only batch adjacent printable ASCII clusters with identical font and
// baseline. Complex clusters, ligatures, Arabic and reordered glyphs keep
// the original single-glyph path.
fn simple_cluster(glyph: &PositionedGlyph, text: &str) -> bool {
    glyph.font_size.is_finite()
        && glyph.font_size > 0.0
        && glyph.x.is_finite()
        && glyph.y.is_finite()
        && text.get(glyph.start..glyph.end).is_some_and(|cluster| {
            cluster.len() == 1 && (b' '..=b'~').contains(&cluster.as_bytes()[0])
        })
}

// Cosmic Text may enumerate an embedded Latin word from its right edge
// in an RTL line. Preserve absolute positions but serialize the word in
// logical LTR order so PDF readers can copy/search it as a word.
// Only reverse simple, contiguous ASCII alphanumeric clusters with
// identical paint/font/baseline; never reorder Arabic, marks or ligatures.
fn restore_ltr_word_order(glyphs: &mut [PositionedGlyph], text: &str) {
    let is_word = |glyph: &PositionedGlyph| {
        simple_cluster(glyph, text)
            && text.as_bytes()[glyph.start].is_ascii_alphanumeric()
    };
    let mut start = 0;
    while start < glyphs.len() {
        let mut end = start + 1;
        if is_word(&glyphs[start]) {
            while end < glyphs.len() {
                let prev = &glyphs[end - 1];
                let next = &glyphs[end];
                if !is_word(next) || prev.start != next.end || next.x >= prev.x
                    || prev.font_id != next.font_id || prev.font_size != next.font_size
                    || prev.color != next.color || prev.y != next.y {
                    break;
                }
                end += 1;
            }
        }
        if end - start > 1 {
            glyphs[start..end].reverse();
        }
        start = end;
    }
}

fn batch_end(glyphs: &[PositionedGlyph], text: &str, start: usize) -> usize {
    let mut end = start + 1;
    if !simple_cluster(&glyphs[start], text) {
        return end;
    }

    while end < glyphs.len() {
        let previous = &glyphs[end - 1];
        let next = &glyphs[end];
        if !simple_cluster(next, text)
            || previous.font_id != next.font_id
            || previous.font_size != next.font_size
            || previous.color != next.color
            || previous.y != next.y
            || previous.end != next.start
            || next.x < previous.x
        {
            break;
        }
        end += 1;
    }
    end
}

fn positioned_advance(glyph: &PositionedGlyph, next: Option<&PositionedGlyph>) -> f32 {
    // Use absolute shaping positions to preserve kerning and spacing, rather
    // than replacing the actual positions with the font's nominal advances.
    next.map_or(glyph.w, |next| next.x - glyph.x) / glyph.font_size
}

fn draw_shadow(surface: &mut krilla::surface::Surface<'_>, shadow: shadows::ShadowImage) -> Result<(), String> {
    use krilla::geom::{Size, Transform};
    let png = shadow.pixmap.encode_png().map_err(|e| format!("Cannot encode PDF shadow: {e}"))?;
    let image = krilla::image::Image::from_png(png.into(), true)?;
    let size = Size::from_wh(shadow.pixmap.width() as f32 / shadows::SCALE,
        shadow.pixmap.height() as f32 / shadows::SCALE).ok_or("Invalid PDF shadow size")?;
    surface.push_transform(&Transform::from_translate(shadow.x as f32 / shadows::SCALE,
        shadow.y as f32 / shadows::SCALE));
    surface.draw_image(image, size);
    surface.pop();
    Ok(())
}

fn draw_mark(surface: &mut krilla::surface::Surface<'_>, x: f32, y: f32, w: f32, h: f32) {
    let mut path = PdfPathBuilder::new();
    path.move_to(x, y);
    path.line_to(x + w, y);
    path.line_to(x + w, y + h);
    path.line_to(x, y + h);
    path.close();
    if let Some(path) = path.finish() {
        surface.set_fill(Some(Fill {
            paint: rgb::Color::new(0, 0, 0).into(), opacity: NormalizedF32::ONE,
            rule: Default::default(),
        }));
        surface.draw_path(&path);
    }
}

fn outline_node(entries: &[(u8, String, XyzDestination)], index: &mut usize) -> OutlineNode {
    let (level, title, destination) = &entries[*index];
    let level = *level;
    let mut node = OutlineNode::new(title.clone(), destination.clone());
    *index += 1;
    while *index < entries.len() && entries[*index].0 > level {
        node.push_child(outline_node(entries, index));
    }
    node
}

pub(crate) fn render_document(
    doc: &LoadedDoc,
    pages: &[Vec<DrawCmd>],
    font_system: &mut FontSystem,
) -> Result<Vec<u8>, String> {
    doc.theme.effects.validate()?;
    let mut shadow_text = doc.theme.effects.text_shadow.filter(|s| s.visible()).map(|_| (
        Buffer::new(font_system, Metrics::new(12.0 * shadows::SCALE, 18.0 * shadows::SCALE)),
        cosmic_text::SwashCache::new(),
    ));
    let mut fonts = HashMap::new();
    let pdf_font_cache = &mut fonts;
    let (page_w, page_h) = doc.theme.page_dimensions();
    let font_family = doc.theme.font_family.as_deref();
    let mut buf = Buffer::new(font_system, Metrics::new(12.0, 18.0));
    let mut document = Document::new();
    doc.publication.validate()?;
    let mut metadata = krilla::metadata::Metadata::new()
        .title(doc.title.clone())
        .language(doc.publication.language(crate::parser::document_is_rtl(doc)).to_owned())
        .authors(doc.publication.authors.clone())
        .creator("Sifr".to_owned());
    if let Some(description) = &doc.publication.description { metadata = metadata.description(description.clone()); }
    document.set_metadata(metadata);
    let bleed = doc.theme.bleed;
    let mark_space = doc.theme.mark_space();
    let inset = bleed + mark_space;
    let media_w = page_w + 2.0 * inset;
    let media_h = page_h + 2.0 * inset;
    let mut glyph_batch = Vec::new();
    let mut destinations = HashMap::new();
    let mut outline_entries = Vec::new();
    for (index, commands) in pages.iter().enumerate() {
        for command in commands {
            if let DrawCmd::Bookmark { anchor, title, level, x, y } = command {
                let destination = XyzDestination::new(index, Point::from_xy(*x + inset, *y + inset));
                if let Some(id) = anchor { destinations.insert(id.clone(), destination.clone()); }
                outline_entries.push((*level, title.clone(), destination));
            }
        }
    }
    let mut outline = Outline::new();
    let mut index = 0;
    while index < outline_entries.len() {
        outline.push_child(outline_node(&outline_entries, &mut index));
    }
    document.set_outline(outline);
    
    for page_cmds in pages {
        let mut settings = PageSettings::from_wh(media_w, media_h).ok_or("Invalid page dimensions")?;
        if inset > 0.0 || doc.theme.page_size.eq_ignore_ascii_case("custom") {
            let trim = krilla::geom::Rect::from_xywh(inset, inset, page_w, page_h).ok_or("Invalid trim box")?;
            let outer = krilla::geom::Rect::from_xywh(mark_space, mark_space, page_w + 2.0 * bleed, page_h + 2.0 * bleed).ok_or("Invalid bleed box")?;
            settings = settings.with_trim_box(Some(trim)).with_bleed_box(Some(outer));
        }
        let mut pdf_page = document.start_page_with(settings);
        let mut annotations = Vec::new();
        let mut surface = pdf_page.surface();
        if inset > 0.0 {
            // Extend only the page background through bleed. Layout remains
            // relative to the finished trim, not the enlarged media box.
            surface.push_transform(&krilla::geom::Transform::from_translate(inset, inset));
            let mut background = PdfPathBuilder::new();
            background.move_to(-bleed, -bleed);
            background.line_to(page_w + bleed, -bleed);
            background.line_to(page_w + bleed, page_h + bleed);
            background.line_to(-bleed, page_h + bleed);
            background.close();
            let color = doc.theme.page_bg;
            if let Some(path) = background.finish() {
                surface.set_fill(Some(Fill {
                    paint: rgb::Color::new(color[0], color[1], color[2]).into(),
                    opacity: NormalizedF32::ONE,
                    rule: Default::default(),
                }));
                surface.draw_path(&path);
            }
        }
        
        for cmd in page_cmds {
            match cmd {
                DrawCmd::Bookmark { .. } => {}
                DrawCmd::Link { x, y, w, h, url } => {
                    let target = if let Some(id) = url.strip_prefix('#') {
                        destinations.get(id).map(|dest| Target::Destination(dest.clone().into()))
                    } else if super::super::layout::safe_external_link(url) {
                        Some(Target::Action(LinkAction::new(url.clone()).into()))
                    } else { None };
                    if let (Some(target), Some(rect)) = (target, krilla::geom::Rect::from_xywh(*x + inset, *y + inset, *w, *h)) {
                        annotations.push(LinkAnnotation::new(rect, target));
                    }
                }
                DrawCmd::FullBleed { asset } => {
                    use krilla::geom::{Size, Transform};
                    use krilla::image::Image;
                    let w = page_w + 2.0 * bleed;
                    let h = page_h + 2.0 * bleed;
                    let (x, y, image_w, image_h) = crate::assets::cover_geometry(asset, -bleed, -bleed, w, h);
                    let mut clip = PdfPathBuilder::new();
                    clip.move_to(-bleed, -bleed);
                    clip.line_to(page_w + bleed, -bleed);
                    clip.line_to(page_w + bleed, page_h + bleed);
                    clip.line_to(-bleed, page_h + bleed);
                    clip.close();
                    let clip = clip.finish().ok_or("Invalid artwork clipping path")?;
                    let data = asset.bytes.to_vec().into();
                    let image = match asset.kind {
                        crate::assets::ImageKind::Png => Image::from_png(data, true),
                        crate::assets::ImageKind::Jpeg => Image::from_jpeg(data, true),
                    }?;
                    let size = Size::from_wh(image_w, image_h).ok_or("Invalid artwork size")?;
                    surface.push_clip_path(&clip, &krilla::paint::FillRule::default());
                    surface.push_transform(&Transform::from_translate(x, y));
                    surface.draw_image(image, size);
                    surface.pop();
                    surface.pop();
                }
                DrawCmd::Image { asset, x, y, w, h } => {
                    use krilla::geom::{Size, Transform};
                    use krilla::image::Image;
                    let data = asset.bytes.to_vec().into();
                    let image = match asset.kind {
                        crate::assets::ImageKind::Png => Image::from_png(data, true),
                        crate::assets::ImageKind::Jpeg => Image::from_jpeg(data, true),
                    }?;
                    let size = Size::from_wh(*w, *h).ok_or("Invalid image size")?;
                    surface.push_transform(&Transform::from_translate(*x, *y));
                    surface.draw_image(image, size);
                    surface.pop();
                }
                DrawCmd::Vector { spec, x, y, scale } => super::vector::pdf(&mut surface,spec,*x,*y,*scale)?,
                DrawCmd::BoxShadow { x, y, w, h } => {
                    if let Some(image) = shadows::box_shadow(&doc.theme, *x, *y, *w, *h)? {
                        draw_shadow(&mut surface, image)?;
                    }
                }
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
                    if let Some((buffer, cache)) = &mut shadow_text {
                        if let Some(image) = shadows::text_shadow(cmd, &doc.theme, buffer, font_system, cache)? {
                            draw_shadow(&mut surface, image)?;
                        }
                    }
                    prepare_line(&mut buf, font_system, spans, *font_size, *line_height, font_family, *rtl);
                    let (line_text_owned, mut positioned): (String, Vec<PositionedGlyph>) = {
                        let mut b = buf.borrow_with(font_system);
                        let mut out = Vec::new();
                        let mut run_str = String::new();
                        for run in b.layout_runs() {
                            if run_str.is_empty() { run_str = run.text.to_string(); }
                            let draw_x = if *rtl { x_end - run.line_w } else { *x_start };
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
                                    color: g.color_opt.map(|c| [c.r(), c.g(), c.b()]).unwrap_or(*color),
                                });
                            }
                        }
                        (run_str, out)
                    };
                    restore_ltr_word_order(&mut positioned, &line_text_owned);
                    surface.set_fill(Some(Fill {
                        paint: rgb::Color::new(color[0], color[1], color[2]).into(),
                        opacity: NormalizedF32::ONE,
                        rule: Default::default(),
                    }));
                    let mut active_color = *color;
                    let mut index = 0;
                    while index < positioned.len() {
                        let end = batch_end(&positioned, &line_text_owned, index);
                        let batch = &positioned[index..end];
                        let first = &batch[0];
                        if first.color != active_color {
                            active_color = first.color;
                            surface.set_fill(Some(Fill {
                                paint: rgb::Color::new(active_color[0], active_color[1], active_color[2]).into(),
                                opacity: NormalizedF32::ONE, rule: Default::default(),
                            }));
                        }
                        let pdf_font = get_or_load_pdf_font(font_system, pdf_font_cache, first.font_id)
                            .ok_or_else(|| format!("Unable to embed PDF font {:?}", first.font_id))?;

                        glyph_batch.clear();
                        if batch.len() == 1 {
                            // Preserve existing handling of complex clusters and bidi.
                            glyph_batch.push(KrillaGlyph::new(
                                GlyphId::new(first.glyph_id as u32),
                                first.w / first.font_size, 0.0, 0.0, 0.0,
                                first.start..first.end, None,
                            ));
                            surface.draw_glyphs(
                                Point::from_xy(first.x, first.y),
                                &glyph_batch, pdf_font, &line_text_owned,
                                first.font_size, false,
                            );
                        } else {
                            let text_start = first.start;
                            let text_end = batch[batch.len() - 1].end;
                            let batch_text = &line_text_owned[text_start..text_end];
                            for (i, pg) in batch.iter().enumerate() {
                                glyph_batch.push(KrillaGlyph::new(
                                    GlyphId::new(pg.glyph_id as u32),
                                    positioned_advance(pg, batch.get(i + 1)),
                                    0.0, 0.0, 0.0,
                                    (pg.start - text_start)..(pg.end - text_start), None,
                                ));
                            }
                            surface.draw_glyphs(
                                Point::from_xy(first.x, first.y),
                                &glyph_batch, pdf_font, batch_text,
                                first.font_size, false,
                            );
                        }
                        index = end;
                    }
                }
            }
        }
        if inset > 0.0 { surface.pop(); }
        if doc.theme.crop_marks {
            // Draw eight thin rectangles entirely outside the bleed area.
            // Marks use the existing RGB paint engine, not registration/CMYK ink.
            let length = 12.0;
            let thickness = 0.35;
            let outer_start = mark_space - 3.0 - length;
            for x in [inset, inset + page_w] {
                for y in [outer_start, media_h - mark_space + 3.0] {
                    draw_mark(&mut surface, x - thickness / 2.0, y, thickness, length);
                }
            }
            for y in [inset, inset + page_h] {
                for x in [outer_start, media_w - mark_space + 3.0] {
                    draw_mark(&mut surface, x, y - thickness / 2.0, length, thickness);
                }
            }
        }
        surface.finish();
        for annotation in annotations { pdf_page.add_annotation(annotation.into()); }
        pdf_page.finish();
    }
    
    document.finish().map_err(|e| format!("Failed to generate PDF: {e:?}"))
}


#[cfg(test)]
mod tests {
    use super::*;

    fn glyph(start: usize, end: usize, x: f32) -> PositionedGlyph {
        PositionedGlyph {
            font_id: fontdb::ID::dummy(),
            font_size: 10.0,
            x,
            y: 20.0,
            w: 5.0,
            glyph_id: 1,
            start,
            end,
            color: [0; 3],
        }
    }

    #[test]
    fn batch_preserves_shaped_positions() {
        let glyphs = [glyph(0, 1, 10.0), glyph(1, 2, 14.5), glyph(2, 3, 20.0)];
        assert_eq!(batch_end(&glyphs, "AVa", 0), 3);
        let first = positioned_advance(&glyphs[0], Some(&glyphs[1]));
        let second = positioned_advance(&glyphs[1], Some(&glyphs[2]));
        assert!((first * 10.0 + 10.0 - glyphs[1].x).abs() < 0.0001);
        assert!(((first + second) * 10.0 + 10.0 - glyphs[2].x).abs() < 0.0001);
        assert_eq!(positioned_advance(&glyphs[2], None), 0.5);
    }

    #[test]
    fn batch_stops_at_arabic_ligatures_and_reordering() {
        let mixed = "abعcd";
        let glyphs = [
            glyph(0, 1, 0.0), glyph(1, 2, 5.0), glyph(2, 4, 10.0),
            glyph(4, 5, 15.0), glyph(5, 6, 20.0),
        ];
        assert_eq!(batch_end(&glyphs, mixed, 0), 2);
        assert_eq!(batch_end(&glyphs, mixed, 2), 3);
        assert_eq!(batch_end(&glyphs, mixed, 3), 5);
        assert_eq!(batch_end(&[glyph(0, 2, 0.0), glyph(2, 3, 5.0)], "fix", 0), 1);
        assert_eq!(batch_end(&[glyph(1, 2, 0.0), glyph(0, 1, 5.0)], "ab", 0), 1);
    }

    #[test]
    fn embedded_latin_word_is_serialized_logically_at_original_positions() {
        let text = "عWordب";
        let mut glyphs = [
            glyph(0, 2, 35.0),
            glyph(5, 6, 30.0),
            glyph(4, 5, 25.0),
            glyph(3, 4, 20.0),
            glyph(2, 3, 15.0),
            glyph(6, 8, 10.0),
        ];
        restore_ltr_word_order(&mut glyphs, text);
        assert_eq!(glyphs.iter().map(|g| g.start).collect::<Vec<_>>(), vec![0, 2, 3, 4, 5, 6]);
        assert_eq!(glyphs.iter().map(|g| g.x).collect::<Vec<_>>(), vec![35.0, 15.0, 20.0, 25.0, 30.0, 10.0]);
        assert_eq!(batch_end(&glyphs, text, 1), 5);
    }

    #[test]
    fn batch_stops_at_baseline_or_size_change() {
        let mut second = glyph(1, 2, 5.0);
        second.y += 1.0;
        assert_eq!(batch_end(&[glyph(0, 1, 0.0), second], "ab", 0), 1);
        let mut second = glyph(1, 2, 5.0);
        second.font_size = 12.0;
        assert_eq!(batch_end(&[glyph(0, 1, 0.0), second], "ab", 0), 1);
    }
}

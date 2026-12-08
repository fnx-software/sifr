//! Shared bounded alpha-mask effects for PDF and PNG. Only the shadow is
//! rasterized; PDF foreground glyphs and shapes remain vector content.
use cosmic_text::{Buffer, Color, FontSystem, SwashCache};
use tiny_skia::{Paint, Pixmap, Rect, Transform};
use crate::layout::{DrawCmd, prepare_line};
use crate::theme::{Shadow, Theme};

pub(super) const SCALE: f32 = 3.0;

pub(super) struct ShadowImage {
    // Integer coordinates in the shared 3px/pt shadow space.
    pub x: i32,
    pub y: i32,
    pub pixmap: Pixmap,
}

fn blur_axis(input: &[u8], output: &mut [u8], w: usize, h: usize, r: usize, horizontal: bool) {
    let (lines, length, step, start_step) =
        if horizontal { (h, w, 1, w) } else { (w, h, w, 1) };
    let divisor = (2 * r + 1) as u32;
    for line in 0..lines {
        let base = line * start_step;
        let mut sum: u32 = (0..=r.min(length - 1))
            .map(|p| u32::from(input[base + p * step])).sum();
        for pos in 0..length {
            output[base + pos * step] = ((sum + divisor / 2) / divisor) as u8;
            if pos >= r {
                sum -= u32::from(input[base + (pos - r) * step]);
            }
            if pos + r + 1 < length {
                sum += u32::from(input[base + (pos + r + 1) * step]);
            }
        }
    }
}

// Three separable box blurs approximate a Gaussian in linear time.
// Allocate only the shadow region, clipped at the trim boundary. Very near
// that boundary the finite mask may differ from a browser's CSS filter.
fn raster(
    theme: &Theme, shadow: Shadow, bounds: (f32, f32, f32, f32),
    draw: impl FnOnce(&mut Pixmap, i32, i32),
) -> Result<Option<ShadowImage>, String> {
    if !shadow.visible() { return Ok(None); }
    let radius = (shadow.blur * SCALE / 2.0).ceil() as usize;
    let pad = (3 * radius + 1) as f32;
    let (left, top, right, bottom) = bounds;
    if ![left, top, right, bottom].iter().all(|v| v.is_finite()) {
        return Err("Invalid shadow geometry".into());
    }
    let (page_w, page_h) = theme.page_dimensions();
    let x = (left - pad).floor().max(0.0).min(page_w * SCALE) as i32;
    let y = (top - pad).floor().max(0.0).min(page_h * SCALE) as i32;
    let end_x = (right + pad).ceil().max(0.0).min((page_w * SCALE).floor()) as i32;
    let end_y = (bottom + pad).ceil().max(0.0).min((page_h * SCALE).floor()) as i32;
    if end_x <= x || end_y <= y { return Ok(None); }
    let w = (end_x - x) as usize;
    let h = (end_y - y) as usize;
    if w.checked_mul(h).is_none_or(|area| area > 16_000_000) {
        return Err("Shadow exceeds the raster pixel budget".into());
    }
    let mut pixmap = Pixmap::new(w as u32, h as u32).ok_or("Cannot allocate shadow mask")?;
    draw(&mut pixmap, x, y);
    let mut alpha: Vec<u8> = pixmap.data().chunks_exact(4).map(|p| p[3]).collect();
    if !alpha.iter().any(|&a| a != 0) { return Ok(None); }
    if radius > 0 {
        let mut scratch = vec![0; w * h];
        for _ in 0..3 {
            blur_axis(&alpha, &mut scratch, w, h, radius, true);
            blur_axis(&scratch, &mut alpha, w, h, radius, false);
        }
    }
    for (pixel, a) in pixmap.data_mut().chunks_exact_mut(4).zip(alpha) {
        let a = (f32::from(a) * shadow.opacity).round() as u8;
        // tiny-skia stores premultiplied RGBA.
        for (channel, color) in pixel[..3].iter_mut().zip(shadow.color) {
            *channel = ((u16::from(color) * u16::from(a) + 127) / 255) as u8;
        }
        pixel[3] = a;
    }
    Ok(Some(ShadowImage { x, y, pixmap }))
}

pub(super) fn box_shadow(
    theme: &Theme, x: f32, y: f32, w: f32, h: f32,
) -> Result<Option<ShadowImage>, String> {
    let Some(shadow) = theme.effects.box_shadow else { return Ok(None); };
    let x = (x + shadow.offset_x) * SCALE;
    let y = (y + shadow.offset_y) * SCALE;
    let w = w * SCALE;
    let h = h * SCALE;
    raster(theme, shadow, (x, y, x + w, y + h), |pixmap, ox, oy| {
        if let Some(rect) = Rect::from_xywh(x - ox as f32, y - oy as f32, w, h) {
            let mut paint = Paint::default();
            paint.anti_alias = true;
            paint.set_color_rgba8(255, 255, 255, 255);
            pixmap.fill_rect(rect, &paint, Transform::identity(), None);
        }
    })
}

pub(super) fn text_shadow(
    cmd: &DrawCmd, theme: &Theme, buffer: &mut Buffer,
    fonts: &mut FontSystem, cache: &mut SwashCache,
) -> Result<Option<ShadowImage>, String> {
    let Some(shadow) = theme.effects.text_shadow.filter(Shadow::visible) else { return Ok(None); };
    let DrawCmd::RichLine { spans, x_start, x_end, y, font_size, line_height, rtl, .. } = cmd
        else { return Ok(None); };
    prepare_line(buffer, fonts, spans, font_size * SCALE, line_height * SCALE,
        theme.font_family.as_deref(), *rtl);
    let mut shaped = buffer.borrow_with(fonts);
    let width = shaped.layout_runs().next().map_or(0.0, |run| run.line_w);
    let x = if *rtl { x_end * SCALE - width } else { x_start * SCALE };
    let x = x + shadow.offset_x * SCALE;
    let y = (y + shadow.offset_y) * SCALE;
    // Allow for ascenders, combining marks and glyph overhang. Render
    // the actual glyph alpha, not a rectangle or a second PDF text run.
    let overhang = font_size * SCALE * 2.0;
    let bounds = (x - overhang, y - overhang,
        x + width + overhang, y + line_height * SCALE + overhang);
    raster(theme, shadow, bounds, |pixmap, ox, oy| {
        let mut paint = Paint::default();
        shaped.draw(cache, Color::rgb(255, 255, 255), |px, py, pw, ph, c| {
            if c.a() == 0 { return; }
            paint.set_color_rgba8(255, 255, 255, c.a());
            if let Some(rect) = Rect::from_xywh(
                x + px as f32 - ox as f32, y + py as f32 - oy as f32, pw as f32, ph as f32,
            ) {
                pixmap.fill_rect(rect, &paint, Transform::identity(), None);
            }
        });
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blur_is_symmetric_and_softens_an_impulse() {
        let mut input = vec![0; 25];
        input[12] = 255;
        let mut scratch = vec![0; 25];
        let mut output = vec![0; 25];
        blur_axis(&input, &mut scratch, 5, 5, 1, true);
        blur_axis(&scratch, &mut output, 5, 5, 1, false);
        assert_eq!(output[11], output[13]);
        assert_eq!(output[7], output[17]);
        assert!(output[12] > 0 && output[12] < 255);
        assert_eq!(output[0], 0);
    }

    #[test]
    fn box_shadow_is_clipped_and_premultiplied() {
        let mut theme = Theme::default();
        theme.effects.box_shadow = Some(Shadow {
            offset_x: -3.0, offset_y: -3.0, blur: 2.0, opacity: 0.5,
            color: [20, 80, 200],
        });
        let image = box_shadow(&theme, 0.0, 0.0, 40.0, 40.0).unwrap().unwrap();
        assert_eq!((image.x, image.y), (0, 0));
        assert!(image.pixmap.data().chunks_exact(4).any(|p| p[3] > 0));
        assert!(image.pixmap.data().chunks_exact(4).all(|p|
            p[3] <= 128 && p[..3].iter().all(|c| *c <= p[3])));
    }
}

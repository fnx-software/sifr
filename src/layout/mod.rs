use cosmic_text::{Attrs, Buffer, FontSystem, Metrics, Shaping, Style, Weight};
use crate::parser::{Block, LoadedDoc, RichSpan};
use crate::theme::Theme;

pub enum DrawCmd {
    Rect { x: f32, y: f32, w: f32, h: f32, color: [u8; 3] },
    Circle { cx: f32, cy: f32, r: f32, color: [u8; 3] },
    RichLine {
        spans: Vec<RichSpan>,
        x_start: f32,
        x_end: f32,
        y: f32,
        font_size: f32,
        line_height: f32,
        color: [u8; 3],
        rtl: bool,
    },
}

pub fn layout_pages(doc: &LoadedDoc, font_system: &mut FontSystem) -> Vec<Vec<DrawCmd>> {
    // TODO: Implement full layout engine
    // This is a placeholder
    vec![vec![]]
}
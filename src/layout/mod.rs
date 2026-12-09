mod blocks;
mod primitives;
mod design;
mod flow;
mod incremental;
mod line_break;
mod obstacles;
mod text;

pub use flow::layout_pages;
pub(crate) use incremental::LayoutCache;
pub use obstacles::CircleObstacle;
pub use text::{measure_rich_width, span_attrs};
pub(crate) use text::prepare_line;

use crate::parser::RichSpan;

#[derive(Clone, Debug, PartialEq)]
pub enum DrawCmd {
    /// Decorative card shadow; geometry does not consume flow space.
    BoxShadow { x: f32, y: f32, w: f32, h: f32 },
    FullBleed { asset: crate::assets::RasterAsset },
    Bookmark { anchor: Option<String>, title: String, level: u8, x: f32, y: f32 },
    Link { x: f32, y: f32, w: f32, h: f32, url: String },
    Image { asset: crate::assets::RasterAsset, x: f32, y: f32, w: f32, h: f32 },
    Rect { x: f32, y: f32, w: f32, h: f32, color: [u8; 3] },
    Circle { cx: f32, cy: f32, r: f32, color: [u8; 3] },
    Vector { spec: crate::parser::VectorSpec, x: f32, y: f32, scale: f32 },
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

pub struct PositionedGlyph {
    pub font_id: cosmic_text::fontdb::ID,
    pub font_size: f32,
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub glyph_id: u16,
    pub start: usize,
    pub end: usize,
    pub color: [u8; 3],
}

pub(crate) fn safe_external_link(url: &str) -> bool {
    if url.chars().any(|c| c.is_control() || c.is_whitespace()) { return false; }
    let lower = url.to_ascii_lowercase();
    ["https://", "http://", "mailto:"].iter().any(|prefix| lower.strip_prefix(prefix).is_some_and(|rest| !rest.is_empty()))
}

mod output;
mod shadows;
mod vector;
pub(crate) use output::check_target;
mod pdf;
mod html;
mod epub;
mod docx;
mod png;

pub use pdf::PdfRenderer;
pub(crate) use pdf::render_document as render_pdf_document;
pub use html::HtmlRenderer;
pub(crate) use html::render_document as render_html_document;
pub use epub::EpubRenderer;
pub use docx::DocxRenderer;
pub use png::PngRenderer;
pub(crate) use png::render_page_png;
pub(crate) use output::write_atomic;

use std::path::Path;
use crate::parser::LoadedDoc;
use crate::layout::DrawCmd;

pub trait Renderer {
    fn render(
        doc: &LoadedDoc,
        pages: &[Vec<DrawCmd>],
        out_path: &Path,
        font_system: &mut cosmic_text::FontSystem,
    ) -> Result<(), String>;
}

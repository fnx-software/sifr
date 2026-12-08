use std::fs::{self, File};
use std::io::Write;
use std::path::Path;
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipWriter};
use crate::parser::{Block, LoadedDoc, RichSpan};
use super::html::{build_theme_css, blocks_to_html_body, doc_is_rtl, esc_xml};

pub struct EpubRenderer;

impl EpubRenderer {
    pub fn render(doc: &LoadedDoc, out_path: &Path) -> Result<(), String> {
        export_epub(doc, out_path)
    }
}

fn export_epub(doc: &LoadedDoc, out_path: &Path) -> Result<(), String> {
    let rtl = doc_is_rtl(doc);
    let lang = if rtl { "ar" } else { "en" };
    let dir = if rtl { "rtl" } else { "ltr" };
    
    let mut chapters: Vec<(String, Vec<Block>)> = Vec::new();
    let mut current_title = doc.title.clone();
    let mut current_blocks: Vec<Block> = Vec::new();
    
    for b in &doc.blocks {
        match b {
            Block::Heading { level: 1, spans } if !current_blocks.is_empty() => {
                chapters.push((current_title.clone(), std::mem::take(&mut current_blocks)));
                current_title = crate::parser::markdown::plain_text(spans);
                current_blocks.push(b.clone());
            }
            Block::Heading { level: 1, spans } => {
                current_title = crate::parser::markdown::plain_text(spans);
                current_blocks.push(b.clone());
            }
            Block::PageBreak if !current_blocks.is_empty() => {
                chapters.push((current_title.clone(), std::mem::take(&mut current_blocks)));
                current_title = format!("Section {}", chapters.len() + 1);
            }
            Block::PageBreak => {}
            _ => current_blocks.push(b.clone()),
        }
    }
    
    if !current_blocks.is_empty() || chapters.is_empty() {
        chapters.push((current_title, current_blocks));
    }
    
    let tmp = out_path.with_extension("tmp.epub");
    let file = File::create(&tmp).map_err(|e| format!("Failed to create EPUB: {e}"))?;
    let mut zip = ZipWriter::new(file);
    let stored = SimpleFileOptions::default().compression_method(CompressionMethod::Stored);
    let deflated = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
    
    zip.start_file("mimetype", stored).map_err(|e| e.to_string())?;
    zip.write_all(b"application/epub+zip").map_err(|e| e.to_string())?;
    
    zip.start_file("META-INF/container.xml", deflated).map_err(|e| e.to_string())?;
    zip.write_all(
        br#"<?xml version="1.0" encoding="UTF-8"?>
<container version="1.0" xmlns="urn:oasis:names:tc:opendocument:xmlns:container">
  <rootfiles>
    <rootfile full-path="OEBPS/content.opf" media-type="application/oebps-package+xml"/>
  </rootfiles>
</container>"#,
    ).map_err(|e| e.to_string())?;
    
    zip.start_file("OEBPS/style.css", deflated).map_err(|e| e.to_string())?;
    zip.write_all(build_theme_css(&doc.theme, rtl).as_bytes()).map_err(|e| e.to_string())?;
    
    let mut manifest_items = String::new();
    let mut spine_items = String::new();
    let mut nav_links = String::new();
    
    for (i, (title, cblocks)) in chapters.iter().enumerate() {
        let fname = format!("chapter_{}.xhtml", i + 1);
        let id = format!("ch{}", i + 1);
        let body = blocks_to_html_body(cblocks, doc.theme.dir.as_deref());
        let xhtml = format!(
            "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<!DOCTYPE html>\n<html xmlns=\"http://www.w3.org/1999/xhtml\" xml:lang=\"{lang}\" dir=\"{dir}\">\n<head>\n<meta charset=\"utf-8\"/>\n<title>{}</title>\n<link rel=\"stylesheet\" type=\"text/css\" href=\"style.css\"/>\n</head>\n<body>\n<section class=\"book-page\">\n{body}</section>\n</body>\n</html>\n",
            esc_xml(title)
        );
        zip.start_file(format!("OEBPS/{fname}"), deflated).map_err(|e| e.to_string())?;
        zip.write_all(xhtml.as_bytes()).map_err(|e| e.to_string())?;
        manifest_items.push_str(&format!("    <item id=\"{id}\" href=\"{fname}\" media-type=\"application/xhtml+xml\"/>\n"));
        spine_items.push_str(&format!("    <itemref idref=\"{id}\"/>\n"));
        nav_links.push_str(&format!("      <li><a href=\"{fname}\">{}</a></li>\n", esc_xml(title)));
    }
    
    let nav_xhtml = format!(
        "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<!DOCTYPE html>\n<html xmlns=\"http://www.w3.org/1999/xhtml\" xmlns:epub=\"http://www.idpf.org/2007/ops\" xml:lang=\"{lang}\" dir=\"{dir}\">\n<head><meta charset=\"utf-8\"/><title>Contents</title></head>\n<body>\n<nav epub:type=\"toc\">\n  <h1>Contents</h1>\n  <ol>\n{nav_links}  </ol>\n</nav>\n</body>\n</html>\n"
    );
    zip.start_file("OEBPS/nav.xhtml", deflated).map_err(|e| e.to_string())?;
    zip.write_all(nav_xhtml.as_bytes()).map_err(|e| e.to_string())?;
    
    let opf = format!(
        r#"<?xml version="1.0" encoding="utf-8"?>
<package xmlns="http://www.idpf.org/2007/opf" version="3.0" unique-identifier="bookid">
  <metadata xmlns:dc="http://purl.org/dc/elements/1.1/">
    <dc:identifier id="bookid">urn:uuid:sifr-book-001</dc:identifier>
    <dc:title>{}</dc:title>
    <dc:language>{lang}</dc:language>
    <meta property="dcterms:modified">2026-12-08T12:00:00Z</meta>
  </metadata>
  <manifest>
    <item id="nav" href="nav.xhtml" media-type="application/xhtml+xml" properties="nav"/>
    <item id="css" href="style.css" media-type="text/css"/>
{manifest_items}  </manifest>
  <spine page-progression-direction="{dir}">
{spine_items}  </spine>
</package>"#,
        esc_xml(&doc.title)
    );
    zip.start_file("OEBPS/content.opf", deflated).map_err(|e| e.to_string())?;
    zip.write_all(opf.as_bytes()).map_err(|e| e.to_string())?;
    
    zip.finish().map_err(|e| e.to_string())?;
    fs::rename(&tmp, out_path).map_err(|e| format!("Failed to save EPUB: {e}"))?;
    Ok(())
}
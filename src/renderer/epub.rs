use std::io::Write;
use std::path::Path;
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipWriter};
use crate::parser::{Block, LoadedDoc};
use super::html::{build_theme_css, blocks_to_html_body, doc_is_rtl, esc_xml, validate_semantic_blocks};

pub struct EpubRenderer;

impl EpubRenderer {
    pub fn render(doc: &LoadedDoc, out_path: &Path) -> Result<(), String> {
        export_epub(doc, out_path)
    }
}

fn export_epub(doc: &LoadedDoc, out_path: &Path) -> Result<(), String> {
    validate_semantic_blocks(&doc.blocks, true)?;
    let rtl = doc_is_rtl(doc);
    doc.publication.validate()?;
    let lang = doc.publication.language(rtl);
    let contents_title = esc_xml(doc.publication.contents_title.as_deref().unwrap_or("Contents"));
    let dir = if rtl { "rtl" } else { "ltr" };
    
    let mut chapters: Vec<(String, Vec<Block>)> = Vec::new();
    let mut current_title = doc.title.clone();
    let mut current_blocks: Vec<Block> = Vec::new();
    
    for b in &doc.blocks {
        match b {
            Block::Heading { level: 1, spans, .. } if !current_blocks.is_empty() => {
                chapters.push((current_title.clone(), std::mem::take(&mut current_blocks)));
                current_title = crate::parser::plain_text(spans);
                current_blocks.push(b.clone());
            }
            Block::Heading { level: 1, spans, .. } => {
                current_title = crate::parser::plain_text(spans);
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
    
    let mut anchor_paths = std::collections::HashMap::new();
    for (index, (_, blocks)) in chapters.iter().enumerate() {
        for block in blocks {
            if let Block::Heading { anchor: Some(anchor), .. } = block {
                anchor_paths.insert(anchor.clone(), format!("chapter_{}.xhtml#{anchor}", index + 1));
            }
        }
    }

    // Package each local asset once, using safe deterministic archive paths.
    let mut assets = Vec::<(String, crate::assets::RasterAsset)>::new();
    let mut asset_paths = std::collections::HashMap::<String, String>::new();
    for (_, blocks) in &mut chapters {
        for block in blocks {
            if let Some(path) = block.local_image_path_mut() {
                let target = if let Some(target) = asset_paths.get(path) {
                    target.clone()
                } else {
                    let asset = crate::assets::read_asset(Path::new(path))?;
                    let target = format!("images/image-{}.{}", assets.len() + 1, asset.kind.extension());
                    assets.push((target.clone(), asset));
                    asset_paths.insert(path.clone(), target.clone());
                    target
                };
                *path = target;
            }
        }
    }

    let mut output = super::output::StagedOutput::new(out_path, &doc.watched_files)?;
    let mut zip = ZipWriter::new(output.file());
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
    let mut publication_id = StablePublicationId::new();
    publication_id.add(doc.title.as_bytes());
    publication_id.add(lang.as_bytes());
    for (index, (name, asset)) in assets.iter().enumerate() {
        zip.start_file(format!("OEBPS/{name}"), deflated).map_err(|e| e.to_string())?;
        zip.write_all(&asset.bytes).map_err(|e| e.to_string())?;
        publication_id.add(&asset.bytes);
        manifest_items.push_str(&format!(
            "    <item id=\"image-{}\" href=\"{}\" media-type=\"{}\"/>\n",
            index + 1, name, asset.kind.media_type()
        ));
    }
    
    fn has_svg(blocks:&[Block])->bool {
        blocks.iter().any(|b| match b { Block::Vector(_)=>true,Block::Frame(f)=>has_svg(&f.children),_=>false })
    }
    for (i, (title, cblocks)) in chapters.iter().enumerate() {
        let fname = format!("chapter_{}.xhtml", i + 1);
        let id = format!("ch{}", i + 1);
        let body = blocks_to_html_body(cblocks, &doc.monsters, doc.theme.text_direction(), Some(&anchor_paths), false, rtl,&doc.theme);
        publication_id.add(title.as_bytes());
        publication_id.add(body.as_bytes());
        let xhtml = format!(
            "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<!DOCTYPE html>\n<html xmlns=\"http://www.w3.org/1999/xhtml\" xml:lang=\"{lang}\" lang=\"{lang}\" dir=\"{dir}\">\n<head>\n<meta charset=\"utf-8\"/>\n<title>{}</title>\n<link rel=\"stylesheet\" type=\"text/css\" href=\"style.css\"/>\n</head>\n<body>\n<section class=\"book-page\">\n{body}</section>\n</body>\n</html>\n",
            esc_xml(title)
        );
        zip.start_file(format!("OEBPS/{fname}"), deflated).map_err(|e| e.to_string())?;
        zip.write_all(xhtml.as_bytes()).map_err(|e| e.to_string())?;
        let properties = if has_svg(cblocks) { " properties=\"svg\"" } else { "" };
        manifest_items.push_str(&format!("    <item id=\"{id}\" href=\"{fname}\" media-type=\"application/xhtml+xml\"{properties}/>\n"));
        spine_items.push_str(&format!("    <itemref idref=\"{id}\"/>\n"));
        nav_links.push_str(&format!("      <li><a href=\"{fname}\">{}</a></li>\n", esc_xml(title)));
    }
    
    let nav_xhtml = format!(
        "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<!DOCTYPE html>\n<html xmlns=\"http://www.w3.org/1999/xhtml\" xmlns:epub=\"http://www.idpf.org/2007/ops\" xml:lang=\"{lang}\" lang=\"{lang}\" dir=\"{dir}\">\n<head><meta charset=\"utf-8\"/><title>{contents_title}</title></head>\n<body>\n<nav epub:type=\"toc\">\n  <h1>{contents_title}</h1>\n  <ol>\n{nav_links}  </ol>\n</nav>\n</body>\n</html>\n"
    );
    zip.start_file("OEBPS/nav.xhtml", deflated).map_err(|e| e.to_string())?;
    zip.write_all(nav_xhtml.as_bytes()).map_err(|e| e.to_string())?;
    
    let identifier = esc_xml(&doc.publication.identifier.clone().unwrap_or_else(|| publication_id.finish()));
    let mut publication_fields = String::new();
    for (element, value) in doc.publication.authors.iter().map(|v| ("creator", v.as_str()))
        .chain([("publisher", doc.publication.publisher.as_deref()),
            ("description", doc.publication.description.as_deref())].into_iter()
            .filter_map(|(name, value)| value.map(|v| (name, v))))
    {
        publication_fields.push_str(&format!("    <dc:{element}>{}</dc:{element}>\n", esc_xml(value)));
    }
    let modified = publication_modified()?;
    let opf = format!(
        r#"<?xml version="1.0" encoding="utf-8"?>
<package xmlns="http://www.idpf.org/2007/opf" version="3.0" unique-identifier="bookid">
  <metadata xmlns:dc="http://purl.org/dc/elements/1.1/">
    <dc:identifier id="bookid">{identifier}</dc:identifier>
    <dc:title>{}</dc:title>
    <dc:language>{lang}</dc:language>
{publication_fields}    <meta property="dcterms:modified">{modified}</meta>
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
    output.commit(&doc.watched_files)
}


// Non-cryptographic, content-derived fallback; not an ISBN or UUID.
struct StablePublicationId(u64);

impl StablePublicationId {
    fn new() -> Self {
        Self(0xcbf29ce484222325)
    }

    fn add(&mut self, bytes: &[u8]) {
        for byte in (bytes.len() as u64).to_le_bytes().iter().chain(bytes.iter()) {
            self.0 ^= u64::from(*byte);
            self.0 = self.0.wrapping_mul(0x100000001b3);
        }
    }

    fn finish(self) -> String {
        format!("urn:sifr:fnv1a64:{:016x}", self.0)
    }
}

fn publication_modified() -> Result<String, String> {
    let seconds = match std::env::var("SOURCE_DATE_EPOCH") {
        Ok(value) => value.parse::<u64>().map_err(|_| "Invalid SOURCE_DATE_EPOCH".to_string())?,
        Err(std::env::VarError::NotPresent) => std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_err(|_| "System clock predates UNIX epoch".to_string())?.as_secs(),
        Err(_) => return Err("Invalid SOURCE_DATE_EPOCH".to_string()),
    };
    timestamp_utc(seconds)
}

fn timestamp_utc(seconds: u64) -> Result<String, String> {
    if seconds > 253_402_300_799 {
        return Err("EPUB timestamp exceeds year 9999".to_string());
    }
    let mut days = seconds / 86_400;
    let leap = |year: u64| year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
    let mut year = 1970;
    loop {
        let year_days = if leap(year) { 366 } else { 365 };
        if days < year_days { break; }
        days -= year_days;
        year += 1;
    }
    let months = [31, if leap(year) { 29 } else { 28 }, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31];
    let mut month = 1;
    for count in months {
        if days < count { break; }
        days -= count;
        month += 1;
    }
    let day = days + 1;
    let hour = (seconds % 86_400) / 3_600;
    let minute = (seconds % 3_600) / 60;
    let second = seconds % 60;
    Ok(format!("{year:04}-{month:02}-{day:02}T{hour:02}:{minute:02}:{second:02}Z"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn timestamps_include_leap_days_and_epoch() {
        assert_eq!(timestamp_utc(0).unwrap(), "1970-01-01T00:00:00Z");
        assert_eq!(timestamp_utc(951782400).unwrap(), "2000-02-29T00:00:00Z");
        assert_eq!(timestamp_utc(253402300799).unwrap(), "9999-12-31T23:59:59Z");
        assert!(timestamp_utc(253402300800).is_err());
    }

    #[test]
    fn publication_fingerprint_is_stable_and_content_dependent() {
        fn id(text: &[u8]) -> String {
            let mut id = StablePublicationId::new();
            id.add(text);
            id.finish()
        }
        assert_eq!(id(b"Book"), id(b"Book"));
        assert_ne!(id(b"Book"), id(b"Another book"));
    }
}

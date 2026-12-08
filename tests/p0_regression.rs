use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};
use sifr::parser::{detect_rtl, load_document, parse_inline_spans, plain_text, Block, RichSpan};
use sifr::plugin::PluginRegistry;

static NEXT: AtomicU64 = AtomicU64::new(0);

struct Fixture(PathBuf);

impl Fixture {
    fn new() -> Self {
        let path = std::env::temp_dir().join(format!(
            "sifr-p0-{}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&path).unwrap();
        Self(path)
    }

    fn write(&self, name: &str, content: &str) -> PathBuf {
        let path = self.0.join(name);
        fs::write(&path, content).unwrap();
        path
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn rtl(text: &str, forced: Option<&str>) -> bool {
    detect_rtl(&[RichSpan::plain(text)], forced)
}

#[test]
fn unicode_first_strong_and_explicit_direction() {
    for text in ["123 العربية", "١٢٣ English", "، English", "؟ English", "é العربية", "漢字 العربية", "עברית English", "English العربية"] {
        let expected = text == "123 العربية" || text == "עברית English" || text == "؟ English";
        assert_eq!(rtl(text, None), expected, "{text}");
    }
    assert!(rtl("English", Some("RTL")));
    assert!(!rtl("العربية", Some("LTR")));
    assert!(rtl("123 العربية", Some("auto")));
    assert!(!rtl("١٢٣", None));
    assert!(detect_rtl(&[RichSpan::plain("123 "), RichSpan::plain("العربية")], None));
}

#[test]
fn legacy_and_double_marker_emphasis() {
    for (input, bold, italic) in [
        ("*strong*", true, false), ("**strong**", true, false),
        ("_strong_", false, true), ("_*strong*_", true, true),
    ] {
        let spans = parse_inline_spans(input);
        assert_eq!(plain_text(&spans), "strong");
        assert_eq!((spans[0].bold, spans[0].italic), (bold, italic));
    }
}

#[test]
fn load_includes_data_and_lorem_through_shared_parser() {
    let f = Fixture::new();
    f.write("chapter.sifr", "## الفصل\n\n@lorem(5, ar)\n");
    f.write("theme.toml", "page_size = \"a5\"\nmargin = 30.0\n");
    f.write("monsters.toml", "[monsters.dragon]\nname = \"تنين\"\nkind = \"Dragon\"\nac = 19\nhp = 256\nstats = \"STR 27\"\naction = \"Fire\"\n");
    let entry = f.write("book.sifr", "@theme(theme.toml)\n@data(monsters.toml)\n# Book\n@include(chapter.sifr)\n@StatBlock(id=\"dragon\")\n");
    let doc = load_document(&entry, &PluginRegistry::new()).unwrap();
    assert_eq!(doc.title, "Book");
    assert_eq!(doc.theme.page_size, "a5");
    assert_eq!(doc.watched_files.len(), 4);
    assert_eq!(doc.monsters["dragon"].hp, 256);
    assert!(doc.blocks.iter().any(|b| matches!(b, Block::StatBlock { id } if id == "dragon")));
    assert!(doc.blocks.iter().any(|b| matches!(b, Block::Paragraph(s) if plain_text(s).split_whitespace().count() == 5)));
}

#[test]
fn circular_include_and_missing_statblock_fail() {
    let f = Fixture::new();
    let a = f.write("a.sifr", "@include(b.sifr)\n");
    f.write("b.sifr", "@include(a.sifr)\n");
    assert!(load_document(&a, &PluginRegistry::new()).is_err());
    let missing = f.write("missing.sifr", "@StatBlock(id=\"missing\")\n");
    assert!(load_document(&missing, &PluginRegistry::new()).is_err());
    let invalid = f.write("invalid.sifr", "@page[margin = 500]\nHello\n");
    assert!(load_document(&invalid, &PluginRegistry::new()).is_err());
}

fn compile(input: &Path, format: &str, output: &Path) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_sifr"))
        .args(["compile"]).arg(input).args(["-f", format, "-o"]).arg(output)
        .output().unwrap()
}

#[test]
fn four_cli_outputs_and_html_direction() {
    let f = Fixture::new();
    let input = f.write("book.sifr", "# Sifr\n\n١٢٣ English & test\n\nمرحبا Rust 123\n");
    for (format, magic) in [("pdf", &b"%PDF-"[..]), ("png", &b"\x89PNG\r\n\x1a\n"[..]), ("epub", &b"PK"[..]), ("html", &b"<!DOCTYPE html>"[..])] {
        let target = f.0.join(format!("book.{format}"));
        let result = compile(&input, format, &target);
        assert!(result.status.success(), "{format}: {}", String::from_utf8_lossy(&result.stderr));
        let bytes = fs::read(&target).unwrap();
        assert!(bytes.starts_with(magic), "Invalid {format} header");
        if format == "html" {
            let text = String::from_utf8(bytes).unwrap();
            assert!(text.contains("dir=\"ltr\">١٢٣ English &amp; test"));
            assert!(text.contains("dir=\"rtl\">مرحبا Rust 123"));
        } else if format == "epub" {
            let mut zip = zip::ZipArchive::new(fs::File::open(&target).unwrap()).unwrap();
            assert!(zip.by_name("META-INF/container.xml").is_ok());
            assert!(zip.by_name("OEBPS/content.opf").is_ok());
            assert!(zip.by_name("OEBPS/nav.xhtml").is_ok());
        }
    }
}

#[test]
fn paged_export_rejects_missing_image() {
    let f = Fixture::new();
    let input = f.write("book.sifr", "# Example\n\n![Missing](missing.png)\n");
    let output = f.0.join("book.pdf");
    let result = compile(&input, "pdf", &output);
    assert!(!result.status.success());
    assert!(!output.exists());
    assert!(String::from_utf8_lossy(&result.stderr).contains("Cannot find image"));
}

#[test]
fn mixed_direction_layout_and_geometry() {
    use cosmic_text::FontSystem;
    use sifr::layout::{layout_pages, DrawCmd};
    let f = Fixture::new();
    let input = f.write("book.sifr", "@page[size = a5, margin = 40]\n# Sifr\n\n١٢٣ English\n\nالعربية Rust 123\n");
    let doc = load_document(&input, &PluginRegistry::new()).unwrap();
    let pages = layout_pages(&doc, &mut FontSystem::new()).unwrap();
    let (width, height) = doc.theme.page_dimensions();
    let mut saw_rtl = false;
    let mut saw_ltr = false;
    for page in pages {
        for cmd in page {
            if let DrawCmd::RichLine { spans, rtl, x_start, x_end, y, line_height, .. } = cmd {
                assert!(x_start >= doc.theme.margin && x_end <= width - doc.theme.margin);
                assert!(x_start < x_end && y >= doc.theme.margin && y + line_height <= height - doc.theme.margin);
                let text = plain_text(&spans);
                if text.contains("English") { assert!(!rtl); saw_ltr = true; }
                if text.contains("العربية") { assert!(rtl); saw_rtl = true; }
            }
        }
    }
    assert!(saw_rtl && saw_ltr);
}

#[test]
fn semantic_export_rejects_unsafe_links() {
    let f = Fixture::new();
    let input = f.write("book.sifr", "# Book\n\n[unsafe](javascript:alert)\n\n[web](https://example.org)\n");
    let output = f.0.join("book.html");
    let result = compile(&input, "html", &output);
    assert!(result.status.success(), "{}", String::from_utf8_lossy(&result.stderr));
    let html = fs::read_to_string(output).unwrap();
    assert!(!html.contains("href=\"javascript:"));
    assert!(html.contains("href=\"https://example.org\""));
}

#[test]
fn epub_metadata_is_not_hardcoded() {
    use std::io::Read;
    let f = Fixture::new();
    let mut ids = Vec::new();
    for (name, body) in [("one", "# Book One\n\nText\n"), ("two", "# Book Two\n\nOther\n")] {
        let input = f.write(&format!("{name}.sifr"), body);
        let output = f.0.join(format!("{name}.epub"));
        let result = Command::new(env!("CARGO_BIN_EXE_sifr"))
            .args(["compile"]).arg(&input).args(["-f", "epub", "-o"]).arg(&output)
            .env("SOURCE_DATE_EPOCH", "0").output().unwrap();
        assert!(result.status.success(), "{}", String::from_utf8_lossy(&result.stderr));
        let mut zip = zip::ZipArchive::new(fs::File::open(output).unwrap()).unwrap();
        let mut opf = String::new();
        zip.by_name("OEBPS/content.opf").unwrap().read_to_string(&mut opf).unwrap();
        assert!(opf.contains("1970-01-01T00:00:00Z"));
        let (_, rest) = opf.split_once("urn:sifr:fnv1a64:").unwrap();
        ids.push(rest.split('<').next().unwrap().to_string());
    }
    assert_ne!(ids[0], ids[1]);
}


#[test]
fn unbreakable_text_fails_instead_of_overflowing() {
    use cosmic_text::FontSystem;
    use sifr::layout::layout_pages;
    let f = Fixture::new();
    let input = f.write("long.sifr", &format!("# Long\n\n{}\n", "W".repeat(1000)));
    let doc = load_document(&input, &PluginRegistry::new()).unwrap();
    let result = layout_pages(&doc, &mut FontSystem::new());
    assert!(matches!(result, Err(message) if message.contains("Unbreakable text")));
}

#[test]
fn output_cannot_overwrite_source_or_included_file() {
    let f = Fixture::new();
    let included = f.write("chapter.sifr", "Chapter\n");
    let entry = f.write("book.sifr", "@include(chapter.sifr)\n");
    for target in [&entry, &included] {
        let original = fs::read(target).unwrap();
        let result = compile(&entry, "html", target);
        assert!(!result.status.success());
        assert_eq!(fs::read(target).unwrap(), original);
    }
}

#[test]
fn long_statblock_wraps_inside_card() {
    use cosmic_text::FontSystem;
    use sifr::layout::{layout_pages, DrawCmd};
    let f = Fixture::new();
    let action = "Dragon breath and magic. ".repeat(20);
    f.write("data.toml", &format!("[monsters.dragon]\nname = \"Dragon\"\nkind = \"Monster\"\nac = 10\nhp = 20\nstats = \"STR 10\"\naction = \"{action}\"\n"));
    let entry = f.write("book.sifr", "@data(data.toml)\n@StatBlock(id=\"dragon\")\n");
    let doc = load_document(&entry, &PluginRegistry::new()).unwrap();
    let pages = layout_pages(&doc, &mut FontSystem::new()).unwrap();
    let lines: Vec<_> = pages.iter().flat_map(|page| page.iter()).filter_map(|cmd| {
        if let DrawCmd::RichLine { spans, .. } = cmd { Some(plain_text(spans)) } else { None }
    }).collect();
    assert!(lines.len() > 5);
    assert_eq!(lines.join(" ").matches("Dragon breath and magic.").count(), 20);
}

#[test]
fn circle_only_page_break_is_preserved() {
    use cosmic_text::FontSystem;
    use sifr::layout::layout_pages;
    let f = Fixture::new();
    let entry = f.write("book.sifr", "@circle(cx=100, cy=100, r=30)\n@pagebreak\n# Next\n");
    let doc = load_document(&entry, &PluginRegistry::new()).unwrap();
    let pages = layout_pages(&doc, &mut FontSystem::new()).unwrap();
    assert_eq!(pages.len(), 2);
}


#[test]
fn opt_in_timings_report_startup_and_compile_stages() {
    let fixture = Fixture::new();
    let source = fixture.write("timings.sifr", "# Timings\n\nHello world\n");
    let target = fixture.0.join("timings.html");
    let result = Command::new(env!("CARGO_BIN_EXE_sifr"))
        .arg("compile")
        .arg(&source)
        .args(["-f", "html", "-o"])
        .arg(&target)
        .arg("--timings")
        .output()
        .unwrap();
    assert!(result.status.success(), "{}", String::from_utf8_lossy(&result.stderr));
    let stderr = String::from_utf8_lossy(&result.stderr);
    let stages: Vec<_> = stderr.lines().filter(|line| line.starts_with("sifr-timings ")).collect();
    assert_eq!(stages.len(), 2);
    assert!(stages[0].contains("startup_ms="));
    for key in ["parse_ms=", "layout_ms=0.000", "render_ms=", "compile_ms="] {
        assert!(stages[1].contains(key), "missing {key}: {}", stages[1]);
    }
}

#[test]
fn checked_in_quickstart_compiles_in_all_supported_formats() {
    let fixture = Fixture::new();
    let source_text = include_str!("../example/book.sifr");
    let theme_text = include_str!("../example/theme.toml");
    let data_text = include_str!("../example/monsters.toml");
    let readme = include_str!("../README.md");
    assert!(!source_text.contains(r"\ref{"));
    // Keep the three actual quickstart files synchronized with the README.
    for contents in [source_text, theme_text, data_text] {
        assert!(readme.contains(contents.trim()), "quickstart drift");
    }
    fixture.write("theme.toml", theme_text);
    fixture.write("monsters.toml", data_text);
    let source = fixture.write("book.sifr", source_text);
    let doc = load_document(&source, &PluginRegistry::new()).unwrap();
    assert!(doc.blocks.iter().any(|block| matches!(block,
        Block::StatBlock { id } if id == "red_dragon")));
    assert_eq!(doc.watched_files.len(), 3);
    for (format, magic) in [
        ("pdf", &b"%PDF-"[..]),
        ("html", &b"<!DOCTYPE html>"[..]),
        ("epub", &b"PK"[..]),
        ("png", &b"\x89PNG\r\n\x1a\n"[..]),
    ] {
        let target = fixture.0.join(format!("quickstart.{format}"));
        let result = compile(&source, format, &target);
        assert!(result.status.success(), "{format}: {}", String::from_utf8_lossy(&result.stderr));
        let actual = if format == "png" && !target.exists() {
            fixture.0.join("quickstart_p1.png")
        } else {
            target
        };
        let bytes = fs::read(actual).unwrap();
        assert!(bytes.starts_with(magic), "invalid {format} file");
        if format == "html" {
            let html = String::from_utf8(bytes).unwrap();
            assert!(html.contains("التنين الأحمر البالغ"));
            assert!(!html.contains(r"\ref{"));
        }
    }
}

#[test]
fn page_numbers_are_opt_in_sequential_and_in_the_footer() {
    use cosmic_text::FontSystem;
    use sifr::layout::{layout_pages, DrawCmd};
    use sifr::theme::PageNumberAlign;
    let f = Fixture::new();
    let source = f.write("pages.sifr", "# First\n\n@pagebreak\n\n# Second\n\n@pagebreak\n\n# Third\n");
    let mut doc = load_document(&source, &PluginRegistry::new()).unwrap();
    let mut fonts = FontSystem::new();
    let initial = layout_pages(&doc, &mut fonts).unwrap();
    assert_eq!(initial.len(), 3);
    doc.theme.page_numbers = true;
    doc.theme.page_number_start = 10;
    let (w, h) = doc.theme.page_dimensions();
    for align in [PageNumberAlign::Left, PageNumberAlign::Center, PageNumberAlign::Right] {
        doc.theme.page_number_align = align;
        let pages = layout_pages(&doc, &mut fonts).unwrap();
        assert_eq!(pages.len(), 3);
        for (index, page) in pages.iter().enumerate() {
            assert_eq!(&page[..page.len()-1], initial[index].as_slice());
            let DrawCmd::RichLine { spans, x_start, x_end, y, line_height, rtl, .. } = page.last().unwrap() else {
                panic!("expected footer");
            };
            assert_eq!(plain_text(spans), (10 + index).to_string());
            assert!(!rtl);
            assert!(*y >= h - doc.theme.margin);
            assert!(*y + *line_height <= h);
            let expected = match align {
                PageNumberAlign::Left => doc.theme.margin,
                PageNumberAlign::Center => w / 2.0,
                PageNumberAlign::Right => w - doc.theme.margin,
            };
            let actual = match align {
                PageNumberAlign::Left => *x_start,
                PageNumberAlign::Center => (*x_start + *x_end) / 2.0,
                PageNumberAlign::Right => *x_end,
            };
            assert!((actual - expected).abs() < 0.01);
        }
    }
}

#[test]
fn page_number_settings_validate_and_override_theme() {
    use sifr::theme::PageNumberAlign;
    let f = Fixture::new();
    f.write("theme.toml", "page_numbers = true\npage_number_start = 4\npage_number_align = \"left\"\n");
    let path = f.write("book.sifr", "@theme(theme.toml)\n@page[page_number_start = 20, page_number_align = right]\n\n# Book\n");
    let doc = load_document(&path, &PluginRegistry::new()).unwrap();
    assert!(doc.theme.page_numbers);
    assert_eq!(doc.theme.page_number_start, 20);
    assert_eq!(doc.theme.page_number_align, PageNumberAlign::Right);
    let invalid = f.write("invalid.sifr", "@theme(theme.toml)\n# Book\n");
    for settings in [
        "page_number_start = 0",
        "page_number_align = \"unknown\"",
        "page_numbers = true\nmargin = 10.0",
    ] {
        f.write("theme.toml", settings);
        assert!(load_document(&invalid, &PluginRegistry::new()).is_err(), "{settings}");
    }
}

#[test]
fn forward_and_backward_page_references_resolve_to_actual_numbers() {
    use cosmic_text::FontSystem;
    use sifr::layout::{layout_pages, DrawCmd};
    let f = Fixture::new();
    let source = f.write("references.sifr", r"@page[page_numbers = true, page_number_start = 10]
# Introduction {#intro}

See page \ref{dragon-details}.

@pagebreak

## Dragon details {#dragon-details}

- Return to page \ref{intro}.
");
    let doc = load_document(&source, &PluginRegistry::new()).unwrap();
    assert_eq!(doc.title, "Introduction");
    let pages = layout_pages(&doc, &mut FontSystem::new()).unwrap();
    let text = |page: &[DrawCmd]| page.iter().filter_map(|cmd| match cmd {
        DrawCmd::RichLine { spans, .. } => Some(plain_text(spans)),
        _ => None,
    }).collect::<Vec<_>>().join("\n");
    assert_eq!(pages.len(), 2);
    assert!(text(&pages[0]).contains("See page 11."));
    assert!(text(&pages[1]).contains("Return to page 10."));
    assert!(!text(&pages[0]).contains(r"\ref{"));
    assert!(!text(&pages[1]).contains("{#"));
    for format in ["pdf", "png"] {
        let target = f.0.join(format!("references.{format}"));
        let output = compile(&source, format, &target);
        assert!(output.status.success(), "{format}: {}", String::from_utf8_lossy(&output.stderr));
    }
    for format in ["html", "epub"] {
        let target = f.0.join(format!("references.{format}"));
        let output = compile(&source, format, &target);
        assert!(!output.status.success());
        assert!(!target.exists());
        assert!(String::from_utf8_lossy(&output.stderr).contains("no fixed page numbers"));
    }
}

#[test]
fn reference_target_uses_heading_page_after_automatic_pagination() {
    use cosmic_text::FontSystem;
    use sifr::layout::{layout_pages, DrawCmd};
    let f = Fixture::new();
    let mut source = String::from("@page[size = a5]\n# Introduction\n\nSee page \\ref{target}.\n\n");
    for i in 0..120 {
        source.push_str(&format!("Paragraph {i}. A short paragraph with words.\n\n"));
    }
    source.push_str("## Target heading {#target}\n");
    let path = f.write("flow.sifr", &source);
    let doc = load_document(&path, &PluginRegistry::new()).unwrap();
    let pages = layout_pages(&doc, &mut FontSystem::new()).unwrap();
    let target_page = pages.iter().position(|page| page.iter().any(|cmd|
        matches!(cmd, DrawCmd::RichLine { spans, .. } if plain_text(spans) == "Target heading")
    )).expect("target heading must exist") + 1;
    assert!(target_page > 1);
    assert!(pages[0].iter().any(|cmd| matches!(cmd, DrawCmd::RichLine { spans, .. }
        if plain_text(spans) == format!("See page {target_page}."))));
}

#[test]
fn references_validate_across_includes_and_reject_invalid_targets() {
    let f = Fixture::new();
    f.write("chapter.sifr", "# Chapter {#chapter}\n");
    let path = f.write("book.sifr", "See page \\ref{chapter}.\n\n@include(chapter.sifr)\n");
    assert!(load_document(&path, &PluginRegistry::new()).is_ok());
    for source in [
        "# A {#dup}\n\n## B {#dup}\n",
        "See page \\ref{missing}.\n",
        "See page \\ref{missing.\n",
        "# A {#bad id}\n",
        "# Title \\ref{title} {#title}\n",
    ] {
        let path = f.write("invalid.sifr", source);
        assert!(load_document(&path, &PluginRegistry::new()).is_err(), "{source}");
    }
}

#[test]
fn anchors_without_page_references_are_semantic_ids() {
    use std::io::Read;
    let f = Fixture::new();
    let path = f.write("anchor.sifr", "# Chapter {#chapter-one}\n\nLiteral: \x60\\ref{not-a-reference}\x60.\n");
    let html = f.0.join("anchor.html");
    assert!(compile(&path, "html", &html).status.success());
    let html = fs::read_to_string(html).unwrap();
    assert!(html.contains("id=\"chapter-one\""));
    assert!(!html.contains("{#chapter-one}"));
    let epub = f.0.join("anchor.epub");
    assert!(compile(&path, "epub", &epub).status.success());
    let mut zip = zip::ZipArchive::new(fs::File::open(epub).unwrap()).unwrap();
    let mut chapter = String::new();
    zip.by_name("OEBPS/chapter_1.xhtml").unwrap().read_to_string(&mut chapter).unwrap();
    assert!(chapter.contains("id=\"chapter-one\""));
}
#[test]
fn advanced_markdown_example_exports_all_formats() {
    use cosmic_text::FontSystem;
    use sifr::layout::{layout_pages, DrawCmd};
    let f = Fixture::new();
    f.write("theme.toml", include_str!("../example/theme.toml"));
    let path = f.write("markdown.sifr", include_str!("../example/markdown.sifr"));
    let doc = load_document(&path, &PluginRegistry::new()).unwrap();
    let pages = layout_pages(&doc, &mut FontSystem::new()).unwrap();
    let lines: Vec<String> = pages.iter().flatten().filter_map(|cmd| match cmd {
        DrawCmd::RichLine { spans, .. } => Some(plain_text(spans)),
        _ => None,
    }).collect();
    assert!(lines.iter().any(|line| line == "    println!(\"Hello Sifr\");"));
    assert!(lines.iter().any(|line| line == "Dragon"));
    assert!(lines.iter().any(|line| line.contains("فقرة مقتبسة")));
    for format in ["pdf", "png", "html", "epub"] {
        let target = f.0.join(format!("markdown.{format}"));
        let output = compile(&path, format, &target);
        assert!(output.status.success(), "{format}: {}", String::from_utf8_lossy(&output.stderr));
    }
}

#[test]
fn paged_tables_repeat_header_after_automatic_breaks() {
    use cosmic_text::FontSystem;
    use sifr::layout::{layout_pages, DrawCmd};
    let f = Fixture::new();
    let mut text = String::from("@page[size = a5]\n| Column A | Column B |\n| --- | --- |\n");
    for i in 0..100 {
        text.push_str(&format!("| Entry {i} | Value {i} |\n"));
    }
    let path = f.write("table.sifr", &text);
    let doc = load_document(&path, &PluginRegistry::new()).unwrap();
    let pages = layout_pages(&doc, &mut FontSystem::new()).unwrap();
    assert!(pages.len() > 3);
    let mut entries = 0;
    for page in &pages {
        let lines: Vec<_> = page.iter().filter_map(|cmd| match cmd {
            DrawCmd::RichLine { spans, .. } => Some(plain_text(spans)),
            _ => None,
        }).collect();
        assert_eq!(lines.iter().filter(|line| *line == "Column A").count(), 1);
        entries += lines.iter().filter(|line| line.starts_with("Entry ")).count();
    }
    assert_eq!(entries, 100);
}

#[test]
fn invalid_advanced_markdown_fails_before_export() {
    let f = Fixture::new();
    for source in ["| A | B |\n| --- | --- |\n| A |\n", "\x60\x60\x60rust\nlet a = 1;\n"] {
        let path = f.write("invalid.sifr", source);
        assert!(load_document(&path, &PluginRegistry::new()).is_err());
    }
}


#[test]
fn png_images_export_in_all_formats_with_caption_and_packaging() {
    use cosmic_text::FontSystem;
    use sifr::layout::{layout_pages, DrawCmd};
    use std::io::Read;
    let f = Fixture::new();
    let image_path = f.0.join("picture.png");
    let mut image = tiny_skia::Pixmap::new(80, 40).unwrap();
    image.fill(tiny_skia::Color::from_rgba8(200, 30, 20, 255));
    image.save_png(&image_path).unwrap();
    let path = f.write("images.sifr", "# Image\n\n![Example](picture.png \"160\") {caption=\"Illustration\"}\n");
    let doc = load_document(&path, &PluginRegistry::new()).unwrap();
    assert_eq!(doc.watched_files.len(), 2);
    let pages = layout_pages(&doc, &mut FontSystem::new()).unwrap();
    assert!(pages[0].iter().any(|cmd| matches!(cmd, DrawCmd::Image { w, h, .. } if *w == 160.0 && *h == 80.0)));
    for format in ["pdf", "png", "html", "epub"] {
        let target = f.0.join(format!("images.{format}"));
        let result = compile(&path, format, &target);
        assert!(result.status.success(), "{format}: {}", String::from_utf8_lossy(&result.stderr));
        if format == "html" {
            let html = fs::read_to_string(target).unwrap();
            assert!(html.contains("data:image/png;base64,"));
            assert!(html.contains("<figcaption>Illustration</figcaption>"));
        } else if format == "epub" {
            let mut zip = zip::ZipArchive::new(fs::File::open(target).unwrap()).unwrap();
            let mut bytes = Vec::new();
            zip.by_name("OEBPS/images/image-1.png").unwrap().read_to_end(&mut bytes).unwrap();
            assert_eq!(bytes, fs::read(&image_path).unwrap());
            let mut opf = String::new();
            zip.by_name("OEBPS/content.opf").unwrap().read_to_string(&mut opf).unwrap();
            assert!(opf.contains("media-type=\"image/png\""));
        }
    }
}

#[test]
fn invalid_images_fail_instead_of_exporting_broken_content() {
    let f = Fixture::new();
    f.write("bad.png", "not an image");
    let source = f.write("bad.sifr", "![Broken](bad.png)\n");
    for format in ["pdf", "png", "html", "epub"] {
        let output = f.0.join(format!("invalid-output.{format}"));
        assert!(!compile(&source, format, &output).status.success());
        assert!(!output.exists());
    }
}


#[test]
fn external_links_and_strike_emit_geometry_without_unsafe_pdf_actions() {
    use cosmic_text::FontSystem;
    use sifr::layout::{layout_pages, DrawCmd};
    let f = Fixture::new();
    let path = f.write("links.sifr", "Visit [Example](https://example.com) and ~~old text~~.\n\n[Unsafe](javascript:alert)\n");
    let doc = load_document(&path, &PluginRegistry::new()).unwrap();
    let pages = layout_pages(&doc, &mut FontSystem::new()).unwrap();
    assert!(pages.iter().flatten().any(|cmd| matches!(cmd, DrawCmd::Link { url, w, h, .. }
        if url == "https://example.com" && *w > 0.0 && *h > 0.0)));
    assert!(!pages.iter().flatten().any(|cmd| matches!(cmd, DrawCmd::Link { url, .. }
        if url.starts_with("javascript:"))));
    assert!(pages.iter().flatten().filter(|cmd| matches!(cmd, DrawCmd::Rect { h, .. } if *h < 2.0)).count() >= 2);
    let pdf = f.0.join("links.pdf");
    let output = compile(&path, "pdf", &pdf);
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
    assert!(fs::metadata(pdf).unwrap().len() > 0);
}

#[test]
fn automatic_toc_resolves_pages_and_semantic_links() {
    use cosmic_text::FontSystem;
    use sifr::layout::{layout_pages, DrawCmd};
    use std::io::Read;
    let f = Fixture::new();
    let path = f.write("toc.sifr", "@page[page_numbers = true, page_number_start = 5]\n@toc[depth = 2, title = Contents]\n\n@pagebreak\n# First {#first}\n\n## Subheading\n\n@pagebreak\n# Second {#second}\n");
    let doc = load_document(&path, &PluginRegistry::new()).unwrap();
    let Block::Toc { entries, .. } = &doc.blocks[0] else { panic!("missing TOC") };
    assert_eq!(entries.len(), 3);
    assert_eq!(entries[1].anchor, "sifr-heading-1");
    let pages = layout_pages(&doc, &mut FontSystem::new()).unwrap();
    assert_eq!(pages.len(), 3);
    let toc_text: Vec<_> = pages[0].iter().filter_map(|cmd| match cmd {
        DrawCmd::RichLine { spans, .. } => Some(plain_text(spans)),
        _ => None,
    }).collect();
    assert!(toc_text.windows(2).any(|pair| pair[0] == "6" && pair[1] == "First"));
    assert!(toc_text.windows(2).any(|pair| pair[0] == "7" && pair[1] == "Second"));
    for format in ["pdf", "png", "html", "epub"] {
        let target = f.0.join(format!("toc.{format}"));
        let result = compile(&path, format, &target);
        assert!(result.status.success(), "{format}: {}", String::from_utf8_lossy(&result.stderr));
        if format == "html" {
            let html = fs::read_to_string(target).unwrap();
            assert!(html.contains("href=\"#sifr-heading-1\""));
            assert!(html.contains("id=\"sifr-heading-1\""));
        } else if format == "epub" {
            let mut zip = zip::ZipArchive::new(fs::File::open(target).unwrap()).unwrap();
            let mut xhtml = String::new();
            zip.by_name("OEBPS/chapter_1.xhtml").unwrap().read_to_string(&mut xhtml).unwrap();
            assert!(xhtml.contains("chapter_2.xhtml#first"));
            assert!(xhtml.contains("chapter_3.xhtml#second"));
        }
    }
}

#[test]
fn toc_generated_anchors_do_not_collide_with_explicit_ids() {
    let f = Fixture::new();
    let path = f.write("toc.sifr", "@toc\n\n# Explicit {#sifr-heading-1}\n\n# Automatic\n");
    let doc = load_document(&path, &PluginRegistry::new()).unwrap();
    let Block::Toc { entries, .. } = &doc.blocks[0] else { panic!("missing TOC") };
    assert_eq!(entries[0].anchor, "sifr-heading-1");
    assert_eq!(entries[1].anchor, "sifr-heading-2");
    let invalid = f.write("invalid.sifr", "@toc[depth = 9]\n# Chapter\n");
    assert!(load_document(&invalid, &PluginRegistry::new()).is_err());
}

#[test]
fn page_header_and_footer_templates_expand_and_stay_in_margins() {
    use cosmic_text::FontSystem;
    use sifr::layout::{layout_pages, DrawCmd};
    let f = Fixture::new();
    f.write("theme.toml", "page_numbers = true\npage_number_start = 8\npage_header = \"{title}\"\npage_footer = \"Page {page}\"\npage_header_align = \"right\"\npage_footer_align = \"left\"\n");
    let path = f.write("book.sifr", "@theme(theme.toml)\n# Book title\n\n@pagebreak\n\n## Chapter\n");
    let doc = load_document(&path, &PluginRegistry::new()).unwrap();
    let pages = layout_pages(&doc, &mut FontSystem::new()).unwrap();
    assert_eq!(pages.len(), 2);
    let (_, h) = doc.theme.page_dimensions();
    for (index, page) in pages.iter().enumerate() {
        let header = page.iter().filter_map(|cmd| match cmd {
            DrawCmd::RichLine { spans, y, .. } if *y < doc.theme.margin => Some(plain_text(spans)),
            _ => None,
        }).collect::<Vec<_>>();
        let footer = page.iter().filter_map(|cmd| match cmd {
            DrawCmd::RichLine { spans, y, .. } if *y >= h - doc.theme.margin => Some(plain_text(spans)),
            _ => None,
        }).collect::<Vec<_>>();
        assert_eq!(header, vec!["Book title".to_string()]);
        assert_eq!(footer, vec![format!("Page {}", 8 + index)]);
    }
}

#[test]
fn too_wide_page_decoration_is_not_silently_clipped() {
    use cosmic_text::FontSystem;
    let f = Fixture::new();
    let path = f.write("book.sifr", "# Book\n");
    let mut doc = load_document(&path, &PluginRegistry::new()).unwrap();
    doc.theme.page_header = Some("W".repeat(400));
    let result = sifr::layout::layout_pages(&doc, &mut FontSystem::new());
    assert!(result.is_err());
}

#[test]
fn columns_flow_in_reading_order_with_one_footer_per_page() {
    use cosmic_text::FontSystem;
    use sifr::layout::{layout_pages, DrawCmd};
    let fixture = Fixture::new();
    for (dir, rtl) in [("ltr", false), ("rtl", true), ("auto", true)] {
        let first = if rtl { "مرحبا" } else { "Start" };
        let mut source = format!("@page[columns = 2, column_gap = 20, dir = {dir}, page_numbers = true]\n{first}\n\n");
        for i in 0..80 { source.push_str(&format!("Entry {i:03}\n\n")); }
        let path = fixture.write("columns.sifr", &source);
        let doc = load_document(&path, &PluginRegistry::new()).unwrap();
        let (w, h) = doc.theme.page_dimensions();
        let pages = layout_pages(&doc, &mut FontSystem::new()).unwrap();
        assert!(pages.len() >= 2);
        let mut expected = 0;
        for page in &pages {
            let mut footer = 0;
            for cmd in page {
                if let DrawCmd::RichLine { spans, x_start, x_end, y, .. } = cmd {
                    if *y >= h - doc.theme.margin { footer += 1; continue; }
                    assert!((*x_end <= w / 2.0 - 9.9 && *x_start >= doc.theme.margin - 0.1)
                        || (*x_start >= w / 2.0 + 9.9 && *x_end <= w - doc.theme.margin + 0.1));
                    let text = plain_text(spans);
                    if text.starts_with("Entry ") {
                        assert_eq!(text, format!("Entry {expected:03}"));
                        expected += 1;
                    }
                }
            }
            assert_eq!(footer, 1);
        }
        let body: Vec<_> = pages[0].iter().filter_map(|cmd| match cmd {
            DrawCmd::RichLine { x_start, y, .. } if *y < h - doc.theme.margin => Some(*x_start),
            _ => None,
        }).collect();
        assert_eq!(body[0] > w / 2.0, rtl);
        assert!(body.iter().any(|x| *x < w / 2.0) && body.iter().any(|x| *x > w / 2.0));
        assert_eq!(expected, 80);
    }
}

#[test]
fn columns_validate_and_explicit_break_advances_physical_page() {
    use cosmic_text::FontSystem;
    use sifr::layout::{layout_pages, DrawCmd};
    let f = Fixture::new();
    for settings in ["columns = 0", "columns = 5", "columns = 2, column_gap = 999", "column_gap = -1"] {
        let path = f.write("invalid.sifr", &format!("@page[{settings}]\nText\n"));
        assert!(load_document(&path, &PluginRegistry::new()).is_err());
    }
    let path = f.write("explicit.sifr", "@page[columns = 2]\nFirst\n\n@pagebreak\nSecond\n");
    let doc = load_document(&path, &PluginRegistry::new()).unwrap();
    let pages = layout_pages(&doc, &mut FontSystem::new()).unwrap();
    assert_eq!(pages.len(), 2);
    assert!(pages[1].iter().any(|cmd| matches!(cmd, DrawCmd::RichLine { spans, x_start, .. }
        if plain_text(spans) == "Second" && *x_start == doc.theme.margin)));
    let path = f.write("circle.sifr", "@page[columns = 2]\n@circle(cx=150,r=30)\nText\n");
    let doc = load_document(&path, &PluginRegistry::new()).unwrap();
    assert!(layout_pages(&doc, &mut FontSystem::new()).is_err());
}

#[test]
fn columns_repeat_table_header_after_column_transition() {
    use cosmic_text::FontSystem;
    use sifr::layout::{layout_pages, DrawCmd};
    let f = Fixture::new();
    let mut input = String::from("@page[columns = 2, column_gap = 20]\n| Name | Qty |\n|---|---|\n");
    for i in 0..45 { input.push_str(&format!("| Item {i} | 1 |\n")); }
    let path = f.write("table.sifr", &input);
    let doc = load_document(&path, &PluginRegistry::new()).unwrap();
    let (w, _) = doc.theme.page_dimensions();
    let pages = layout_pages(&doc, &mut FontSystem::new()).unwrap();
    let headers: Vec<_> = pages[0].iter().filter_map(|cmd| match cmd {
        DrawCmd::RichLine { spans, x_start, .. } if plain_text(spans) == "Name" => Some(*x_start),
        _ => None,
    }).collect();
    assert_eq!(headers.len(), 2);
    assert!(headers[0] < w / 2.0 && headers[1] > w / 2.0);
    let rows = pages.iter().flatten().filter(|cmd| matches!(cmd, DrawCmd::RichLine { spans, .. } if plain_text(spans).starts_with("Item "))).count();
    assert_eq!(rows, 45);
}

#[test]
fn float_shapes_and_images_stay_inside_columns_and_wrap_text() {
    use cosmic_text::FontSystem;
    use sifr::layout::{layout_pages, DrawCmd};
    let f = Fixture::new();
    let mut image = tiny_skia::Pixmap::new(80, 40).unwrap();
    image.fill(tiny_skia::Color::from_rgba8(200, 30, 20, 255));
    image.save_png(f.0.join("picture.png")).unwrap();
    let source = "@page[columns=2, column_gap=20, dir=rtl]\n@float[side=start,width=90,height=100,pad=10]\n@lorem(80, ar)\n\n@float[shape=circle,side=end,width=70,pad=10]\n@lorem(60, ar)\n\n@float[image=picture.png,alt=Picture,side=start,width=80]\n@lorem(50, ar)\n";
    let path = f.write("floats.sifr", source);
    let doc = load_document(&path, &PluginRegistry::new()).unwrap();
    assert_eq!(doc.watched_files.len(), 2);
    let pages = layout_pages(&doc, &mut FontSystem::new()).unwrap();
    let (w, _) = doc.theme.page_dimensions();
    let right = w - doc.theme.margin;
    let x = right - 90.0;
    assert!(pages[0].iter().any(|c| matches!(c, DrawCmd::Rect { x: a, w, h, .. }
        if (*a - x).abs() < 0.01 && *w == 90.0 && *h == 100.0)));
    for c in &pages[0] {
        if let DrawCmd::RichLine { x_start, x_end, y, .. } = c {
            if *x_start >= w / 2.0 && *y < doc.theme.margin + 110.0 {
                assert!(*x_end <= x - 10.0 + 0.01);
            }
        }
    }
    assert!(pages.iter().flatten().any(|c| matches!(c, DrawCmd::Circle { .. })));
    assert!(pages.iter().flatten().any(|c| matches!(c, DrawCmd::Image { w, h, .. } if *w == 80.0 && *h == 40.0)));
    for format in ["pdf", "png", "html", "epub"] {
        let result = compile(&path, format, &f.0.join(format!("floats.{format}")));
        assert!(result.status.success(), "{format}: {}", String::from_utf8_lossy(&result.stderr));
    }
}

#[test]
fn grid_rows_have_equal_card_height_and_keep_rtl_reading_order() {
    use cosmic_text::FontSystem;
    use sifr::layout::{layout_pages, DrawCmd};
    let f = Fixture::new();
    let path = f.write("grid.sifr", "@page[dir=rtl]\n@grid[columns=2,gap=12]\n@cell First cell\n@cell Second cell has many words and wraps when the column needs additional space in the document.\n@cell Third cell\n@endgrid\n");
    let doc = load_document(&path, &PluginRegistry::new()).unwrap();
    let pages = layout_pages(&doc, &mut FontSystem::new()).unwrap();
    let cards: Vec<_> = pages[0].iter().filter_map(|c| match c {
        DrawCmd::Rect { x, y, w, h, color } if *color == doc.theme.card_bg => Some((*x,*y,*w,*h)),
        _ => None,
    }).collect();
    assert_eq!(cards.len(), 3);
    assert!(cards[0].0 > cards[1].0);
    assert_eq!(cards[0].1, cards[1].1);
    assert_eq!(cards[0].3, cards[1].3);
    assert!((cards[1].0 + cards[1].2 + 12.0 - cards[0].0).abs() < 0.01);
    assert!(cards[2].1 > cards[0].1 + cards[0].3);
    for format in ["pdf", "png", "html", "epub"] {
        let result = compile(&path, format, &f.0.join(format!("grid.{format}")));
        assert!(result.status.success(), "{format}: {}", String::from_utf8_lossy(&result.stderr));
    }
}

#[test]
fn invalid_layout_directives_fail_explicitly() {
    let f = Fixture::new();
    for input in [
        "@float[height=20,width=NaN]\nText",
        "@float[height=20,side=left]\nText",
        "@float[shape=circle,height=20]\nText",
        "@float[height=20,height=30]\nText",
        "@grid[columns=0]\n@cell A\n@endgrid\n",
        "@grid[columns=2]\n@cell A\n",
        "@grid[columns=2]\nText\n@endgrid\n",
        "@grid[columns=2]\n@cell See \\ref{missing}\n@endgrid\n",
        "@endgrid\n",
    ] {
        let p = f.write("invalid.sifr", input);
        assert!(load_document(&p, &PluginRegistry::new()).is_err(), "{input}");
    }
}

#[test]
fn mixed_direction_toc_titles_share_logical_alignment() {
    use cosmic_text::FontSystem;
    use sifr::layout::{layout_pages, DrawCmd};
    let f = Fixture::new();
    let p = f.write("toc.sifr", "@toc[title=المحتويات]\n@pagebreak\n# الفصل الأول\n@pagebreak\n# Chapter Two\n");
    let doc = load_document(&p, &PluginRegistry::new()).unwrap();
    let pages = layout_pages(&doc, &mut FontSystem::new()).unwrap();
    let (width, _) = doc.theme.page_dimensions();
    for title in ["الفصل الأول", "Chapter Two"] {
        assert!(pages[0].iter().any(|cmd| matches!(cmd, DrawCmd::RichLine { spans, x_end, .. }
            if plain_text(spans) == title && (*x_end - (width - doc.theme.margin)).abs() < 0.1)));
    }
}


#[test]
fn explicit_paragraph_direction_does_not_reverse_column_reading_order() {
    use cosmic_text::FontSystem;
    use sifr::layout::{layout_pages, DrawCmd};
    let f = Fixture::new();
    let p = f.write("direction.sifr", "@page[columns=2,dir=rtl,paragraph_dir=auto]\nArabic and English.\n\nمرحبا بالعالم.\n");
    let doc = load_document(&p, &PluginRegistry::new()).unwrap();
    let pages = layout_pages(&doc, &mut FontSystem::new()).unwrap();
    let (w, _) = doc.theme.page_dimensions();
    let lines: Vec<_> = pages[0].iter().filter_map(|c| match c {
        DrawCmd::RichLine { spans, rtl, x_start, .. } => Some((plain_text(spans), *rtl, *x_start)),
        _ => None,
    }).collect();
    assert!(lines.iter().any(|(s, rtl, x)| s == "Arabic and English." && !rtl && *x > w/2.0));
    assert!(lines.iter().any(|(s, rtl, x)| s == "مرحبا بالعالم." && *rtl && *x > w/2.0));
}
#[test]
fn widow_control_avoids_single_trailing_line_when_space_allows() {
    use cosmic_text::FontSystem;
    use sifr::layout::{layout_pages, DrawCmd};
    let f = Fixture::new();
    let p = f.write("widow.sifr", "# Chapter\n");
    let mut doc = load_document(&p, &PluginRegistry::new()).unwrap();
    doc.theme.page_size = "a5".into();
    doc.theme.page_numbers = false;
    doc.theme.font_size = 14.0;
    doc.theme.line_height = 23.0;
    doc.blocks.clear();
    let mut fonts = FontSystem::new();
    // Select a fixture by its real measured pagination, independent of fonts.
    let mut found = false;
    for words in 80..=700 {
        doc.blocks = vec![Block::Paragraph(vec![sifr::parser::RichSpan::plain("word ".repeat(words))])];
        let count = |pages: &[Vec<DrawCmd>]| pages.iter().map(|p| p.iter()
            .filter(|c| matches!(c, DrawCmd::RichLine { .. })).count()).collect::<Vec<_>>();
        let before = count(&layout_pages(&doc, &mut fonts).unwrap());
        if before.len() == 2 && before[1] == 1 {
            doc.theme.widow_control = true;
            let after = count(&layout_pages(&doc, &mut fonts).unwrap());
            assert_eq!(after.iter().sum::<usize>(), before.iter().sum::<usize>());
            assert_eq!(after, vec![before[0]-1, 2]);
            found = true;
            break;
        }
    }
    assert!(found, "No two-page widow fixture found");
}
#[test]
fn positioned_boxes_and_sidenotes_validate_and_preserve_body_flow() {
    use cosmic_text::FontSystem;
    use sifr::layout::{layout_pages, DrawCmd};
    let f = Fixture::new();
    let p = f.write("boxes.sifr", "@page[margin=96,dir=rtl,paragraph_dir=auto]\n@place[x=20,y=650,width=120,height=70,text=Overlay]\n@sidenote[side=start,text=First note]\n@sidenote[side=start,text=Next note]\nBody text.\n");
    let doc = load_document(&p, &PluginRegistry::new()).unwrap();
    let pages = layout_pages(&doc, &mut FontSystem::new()).unwrap();
    let (w, _) = doc.theme.page_dimensions();
    let line = |needle: &str| pages[0].iter().find_map(|c| match c {
        DrawCmd::RichLine { spans, x_start, y, .. } if plain_text(spans) == needle => Some((*x_start,*y)),
        _ => None
    }).unwrap();
    assert_eq!(line("Overlay"), (28.0, 658.0));
    assert!(line("First note").0 > w - doc.theme.margin);
    assert!(line("Next note").1 > line("First note").1);
    assert_eq!(line("Body text.").1, doc.theme.margin);
    for format in ["pdf", "png", "html", "epub"] {
        let result = compile(&p, format, &f.0.join(format!("boxes.{format}")));
        assert!(result.status.success(), "{format}: {}", String::from_utf8_lossy(&result.stderr));
    }
    for source in [
        "@place[x=900,y=10,width=100,height=80,text=Overflow]\n",
        "@place[x=10,y=10,width=40,height=20,text=Overflow]\n",
        "@sidenote[side=start,text=Margin too narrow]\n",
    ] {
        let p = f.write("invalid.sifr", source);
        let doc = load_document(&p, &PluginRegistry::new()).unwrap();
        assert!(layout_pages(&doc, &mut FontSystem::new()).is_err(), "{source}");
    }
}


#[test]
fn toml_components_expand_defaults_and_literal_values_in_all_formats() {
    let f = Fixture::new();
    f.write("components.toml", include_str!("../example/components.toml"));
    let source = "@data(components.toml)\n# Components\n@component[monster]{name=\"Red, Dragon\",hp=256}\n@component[monster]{name=\"**literal**\",hp=100,ac=17}\n";
    let path = f.write("components.sifr", source);
    let doc = load_document(&path, &PluginRegistry::new()).unwrap();
    assert_eq!(doc.watched_files.len(), 2);
    let grids: Vec<_> = doc.blocks.iter().filter_map(|b| match b {
        Block::Grid(grid) => Some(grid), _ => None
    }).collect();
    assert_eq!(grids.len(), 2);
    assert_eq!(plain_text(&grids[0].cells[0]), "Red, Dragon");
    assert_eq!(plain_text(&grids[0].cells[2]), "AC: 19");
    assert_eq!(plain_text(&grids[1].cells[0]), "**literal**");
    for format in ["pdf","png","html","epub"] {
        let output = f.0.join(format!("components.{format}"));
        let result = compile(&path, format, &output);
        assert!(result.status.success(), "{format}: {}", String::from_utf8_lossy(&result.stderr));
        if format == "html" {
            assert!(fs::read_to_string(output).unwrap().contains("**literal**"));
        }
    }
}

#[test]
fn invalid_components_fail_with_explicit_errors() {
    let f = Fixture::new();
    f.write("components.toml", include_str!("../example/components.toml"));
    for invocation in [
        "@component[missing]{hp=256}",
        "@component[monster]{name=Dragon}",
        "@component[monster]{name=Dragon,hp=256,extra=1}",
        "@component[monster]{name=Dragon,hp=256,hp=100}",
        "@component[monster]{name=Dragon,hp=256",
    ] {
        let path = f.write("invalid.sifr", &format!("@data(components.toml)\n{invocation}\n"));
        assert!(load_document(&path, &PluginRegistry::new()).is_err(), "{invocation}");
    }
}


#[test]
fn publication_metadata_and_custom_trim_dimensions_export() {
    use std::io::Read;
    use cosmic_text::FontSystem;
    use sifr::layout::{layout_pages, DrawCmd};
    let f = Fixture::new();
    f.write("publication.toml", include_str!("../example/publication.toml"));
    let path = f.write("publication.sifr", include_str!("../example/publication.sifr"));
    let doc = load_document(&path, &PluginRegistry::new()).unwrap();
    assert_eq!(doc.title, "Carnet de publication");
    assert_eq!(doc.publication.language(false), "fr-FR");
    assert_eq!(doc.theme.page_dimensions(), (432.0,648.0));
    assert_eq!(doc.theme.bleed, 9.0);
    let pages = layout_pages(&doc, &mut FontSystem::new()).unwrap();
    assert_eq!(pages.len(), 2);
    assert!(matches!(pages[0][0], DrawCmd::Rect { x: 0.0, y: 0.0, w: 432.0, h: 648.0, .. }));
    for format in ["pdf","png","html","epub"] {
        let output = f.0.join(format!("publication.{format}"));
        let result = compile(&path, format, &output);
        assert!(result.status.success(), "{format}: {}", String::from_utf8_lossy(&result.stderr));
        if format == "html" {
            let html = fs::read_to_string(output).unwrap();
            assert!(html.contains("lang=\"fr-FR\""));
            assert!(html.contains("name=\"author\" content=\"Sifr Examples\""));
        } else if format == "epub" {
            let mut zip = zip::ZipArchive::new(fs::File::open(output).unwrap()).unwrap();
            let mut opf = String::new();
            zip.by_name("OEBPS/content.opf").unwrap().read_to_string(&mut opf).unwrap();
            assert!(opf.contains("<dc:language>fr-FR</dc:language>"));
            assert!(opf.contains("<dc:creator>Sifr Examples</dc:creator>"));
            assert!(opf.contains("urn:sifr:example:publication-fr"));
            let mut nav = String::new();
            zip.by_name("OEBPS/nav.xhtml").unwrap().read_to_string(&mut nav).unwrap();
            assert!(nav.contains("<h1>Sommaire</h1>"));
        }
    }
}
#[test]
fn rejects_invalid_custom_page_and_publication_settings() {
    let f = Fixture::new();
    for settings in [
        "size=custom,page_width=432",
        "size=custom,page_width=NaN,page_height=648",
        "size=custom,page_width=2000,page_height=648",
        "size=a4,page_width=432",
        "bleed=-1",
        "bleed=73",
    ] {
        let p = f.write("invalid.sifr", &format!("@page[{settings}]\nText\n"));
        assert!(load_document(&p, &PluginRegistry::new()).is_err(), "{settings}");
    }
    f.write("metadata.toml", "[publication]\nlanguage = \"en_US\"\n");
    let p = f.write("invalid.sifr", "@data(metadata.toml)\nText\n");
    assert!(load_document(&p, &PluginRegistry::new()).is_err());
}


#[test]
fn headings_emit_bookmarks_and_toc_and_page_refs_emit_internal_links() {
    use cosmic_text::FontSystem;
    use sifr::layout::{layout_pages, DrawCmd};
    let f = Fixture::new();
    let p = f.write("navigation.sifr", "@page[page_numbers=true,page_number_start=20]\n@toc[title=Contents]\n@pagebreak\n# Chapter {#chapter}\nSee page \\ref{details}.\n@pagebreak\n## Details {#details}\nReturn to \\ref{chapter}.\n");
    let doc = load_document(&p, &PluginRegistry::new()).unwrap();
    let pages = layout_pages(&doc, &mut FontSystem::new()).unwrap();
    assert_eq!(pages.len(), 3);
    for (page, id) in [(1,"chapter"), (2,"details")] {
        assert!(pages[page].iter().any(|c| matches!(c, DrawCmd::Bookmark { anchor: Some(anchor), y, .. }
            if anchor == id && *y >= doc.theme.margin)));
    }
    assert_eq!(pages[0].iter().filter(|c| matches!(c, DrawCmd::Link { url, .. } if url.starts_with('#'))).count(), 2);
    assert!(pages[1].iter().any(|c| matches!(c, DrawCmd::Link { url, .. } if url == "#details")));
    assert!(pages[2].iter().any(|c| matches!(c, DrawCmd::Link { url, .. } if url == "#chapter")));
    let result = compile(&p, "pdf", &f.0.join("navigation.pdf"));
    assert!(result.status.success(), "{}", String::from_utf8_lossy(&result.stderr));
}
#[test]
fn epub_css_uses_xhtml_direction_attributes_not_css_direction() {
    use std::io::Read;
    let f = Fixture::new();
    let p = f.write("book.sifr", "# كتاب\n\n```rust\nlet x = 1;\n```\n\n> Hello\n");
    let out = f.0.join("book.epub");
    let result = compile(&p, "epub", &out);
    assert!(result.status.success(), "{}", String::from_utf8_lossy(&result.stderr));
    let mut zip = zip::ZipArchive::new(fs::File::open(out).unwrap()).unwrap();
    let mut css = String::new();
    zip.by_name("OEBPS/style.css").unwrap().read_to_string(&mut css).unwrap();
    assert!(!css.contains("direction:"));
    let mut chapter = String::new();
    zip.by_name("OEBPS/chapter_1.xhtml").unwrap().read_to_string(&mut chapter).unwrap();
    assert!(chapter.contains("dir=\"rtl\""));
    assert!(chapter.contains("<pre dir=\"ltr\">"));
}


#[test]
fn crop_marks_reserve_space_outside_bleed_without_changing_trim_layout() {
    use cosmic_text::FontSystem;
    use sifr::layout::layout_pages;
    let f = Fixture::new();
    f.write("publication.toml", include_str!("../example/publication.toml"));
    let p = f.write("marks.sifr", include_str!("../example/print-marks.sifr"));
    let mut doc = load_document(&p, &PluginRegistry::new()).unwrap();
    assert_eq!(doc.theme.mark_space(), 18.0);
    let mut fonts = FontSystem::new();
    let marked = layout_pages(&doc, &mut fonts).unwrap();
    doc.theme.crop_marks = false;
    assert_eq!(doc.theme.mark_space(), 0.0);
    assert_eq!(marked, layout_pages(&doc, &mut fonts).unwrap());
    let result = compile(&p, "pdf", &f.0.join("marks.pdf"));
    assert!(result.status.success(), "{}", String::from_utf8_lossy(&result.stderr));
}


#[test]
fn full_bleed_artwork_is_cropped_and_preserves_all_exports() {
    use cosmic_text::FontSystem;
    use sifr::layout::{layout_pages, DrawCmd};
    use std::io::Read;
    let f = Fixture::new();
    let mut image = tiny_skia::Pixmap::new(120, 60).unwrap();
    image.fill(tiny_skia::Color::from_rgba8(190, 60, 30, 255));
    image.save_png(f.0.join("art.png")).unwrap();
    let path = f.write("cover.sifr", "@page[size=custom,page_width=432,page_height=648,bleed=9,crop_marks=true]\n@fullbleed[image=art.png,alt=Artwork]\n@pagebreak\n# Chapter\n");
    let doc = load_document(&path, &PluginRegistry::new()).unwrap();
    assert_eq!(doc.watched_files.len(), 2);
    let pages = layout_pages(&doc, &mut FontSystem::new()).unwrap();
    assert_eq!(pages.len(), 2);
    assert!(matches!(pages[0][1], DrawCmd::FullBleed { .. }));
    for format in ["pdf","png","html","epub"] {
        let target = f.0.join(format!("cover.{format}"));
        let result = compile(&path, format, &target);
        assert!(result.status.success(), "{format}: {}", String::from_utf8_lossy(&result.stderr));
        if format == "epub" {
            let mut zip = zip::ZipArchive::new(fs::File::open(target).unwrap()).unwrap();
            let mut chapter = String::new();
            zip.by_name("OEBPS/chapter_1.xhtml").unwrap().read_to_string(&mut chapter).unwrap();
            assert!(chapter.contains("class=\"sifr-fullbleed\""));
            assert!(zip.by_name("OEBPS/images/image-1.png").is_ok());
        }
    }
    let bad = f.write("bad.sifr", "# Body\n@fullbleed[image=art.png,alt=Artwork]\n");
    let bad = load_document(&bad, &PluginRegistry::new()).unwrap();
    assert!(layout_pages(&bad, &mut FontSystem::new()).is_err());
}


#[test]
fn interactive_blocks_have_native_html_and_complete_static_fallbacks() {
    use cosmic_text::FontSystem;
    use sifr::layout::{layout_pages, DrawCmd};
    use std::io::Read;
    let f = Fixture::new();
    let p = f.write("interactive.sifr", include_str!("../example/interactive.sifr"));
    let doc = load_document(&p, &PluginRegistry::new()).unwrap();
    let pages = layout_pages(&doc, &mut FontSystem::new()).unwrap();
    let chart = doc.blocks.iter().find_map(|b| match b { Block::BarChart(c) => Some(c), _ => None }).unwrap();
    assert_eq!(chart.maximum(), 27);
    let bars: Vec<_> = pages.iter().flatten().filter_map(|cmd| match cmd {
        DrawCmd::Rect { w, h, color, .. } if *h == 8.0 && *color == doc.theme.accent_color => Some(*w),
        _ => None,
    }).collect();
    assert_eq!(bars.len(), 4);
    assert!((bars[1] / bars[0] - 10.0/27.0).abs() < 0.001);
    let text = pages.iter().flatten().filter_map(|cmd| match cmd {
        DrawCmd::RichLine { spans, .. } => Some(plain_text(spans)), _ => None,
    }).collect::<Vec<_>>().join(" ");
    assert!(text.contains("هذه المعلومات"));
    assert!(text.contains("Constitution — 25 points"));
    for format in ["pdf","png","html","epub"] {
        let out = f.0.join(format!("interactive.{format}"));
        let result = compile(&p, format, &out);
        assert!(result.status.success(), "{format}: {}", String::from_utf8_lossy(&result.stderr));
        if format == "html" {
            let html = fs::read_to_string(out).unwrap();
            assert!(html.contains("<details class=\"sifr-accordion\" open>"));
            assert!(html.contains("width:100.0000%"));
            assert!(html.contains("width:37.0370%"));
            assert!(!html.contains("<script"));
        } else if format == "epub" {
            let mut zip = zip::ZipArchive::new(fs::File::open(out).unwrap()).unwrap();
            let mut content = String::new();
            zip.by_name("OEBPS/chapter_1.xhtml").unwrap().read_to_string(&mut content).unwrap();
            assert!(!content.contains("<details"));
            assert!(content.contains("هذه المعلومات"));
            assert!(content.contains("25 points"));
        }
    }
}

#[test]
fn malformed_interactive_directives_are_rejected() {
    let f = Fixture::new();
    for source in [
        "@accordion[title=Missing text]\n",
        "@accordion[title=Title,text=Text,open=yes]\n",
        "@chart[title=Empty]\n@endchart\n",
        "@chart[title=Negative]\n@bar[label=A,value=-1]\n@endchart\n",
        "@chart[title=Too large]\n@bar[label=A,value=1000000001]\n@endchart\n",
        "@chart[title=Unclosed]\n@bar[label=A,value=2]\n",
        "@bar[label=Outside,value=1]\n"
    ] {
        let p = f.write("invalid.sifr", source);
        assert!(load_document(&p, &PluginRegistry::new()).is_err(), "{source}");
    }
}


#[test]
fn export_never_touches_legacy_temporary_file_names() {
    let f = Fixture::new();
    let source = f.write("book.sifr", "# Safe output\nText.\n");
    for format in ["pdf", "png", "html", "epub"] {
        let legacy = f.write(&format!("book.tmp.{format}"), "DO NOT MODIFY");
        let output = f.0.join(format!("book.{format}"));
        let result = compile(&source, format, &output);
        assert!(result.status.success(), "{format}: {}", String::from_utf8_lossy(&result.stderr));
        assert_eq!(fs::read_to_string(legacy).unwrap(), "DO NOT MODIFY");
    }
    assert!(!fs::read_dir(&f.0).unwrap().any(|entry| entry.unwrap().file_name().to_string_lossy().starts_with(".sifr-")));
}

#[test]
fn multi_page_png_rejects_dependency_collision_before_replacing_any_page() {
    let f = Fixture::new();
    let dependency = f.write("book_p2.png", "Text from an included source.\n");
    let previous = f.write("book_p1.png", "previous export");
    let source = f.write("book.sifr", "# First\nText.\n@pagebreak\n@include(book_p2.png)\n");
    let result = compile(&source, "png", &f.0.join("book.png"));
    assert!(!result.status.success());
    assert_eq!(fs::read_to_string(dependency).unwrap(), "Text from an included source.\n");
    assert_eq!(fs::read_to_string(previous).unwrap(), "previous export");
}

#[cfg(unix)]
#[test]
fn output_symlinks_and_hardlink_aliases_are_rejected() {
    let f = Fixture::new();
    let source = f.write("book.sifr", "# Original\n");
    let hard = f.0.join("hard.html");
    let soft = f.0.join("soft.html");
    fs::hard_link(&source, &hard).unwrap();
    std::os::unix::fs::symlink(&source, &soft).unwrap();
    for output in [hard, soft] {
        assert!(!compile(&source, "html", &output).status.success());
        assert_eq!(fs::read_to_string(&source).unwrap(), "# Original\n");
    }
}

#[test]
fn failed_epub_keeps_last_successful_output_and_removes_stage() {
    let f = Fixture::new();
    let source = f.write("book.sifr", "# A book\n");
    let output = f.write("book.epub", "last successful output");
    let result = Command::new(env!("CARGO_BIN_EXE_sifr"))
        .args(["compile"]).arg(source).args(["-f", "epub", "-o"]).arg(&output)
        .env("SOURCE_DATE_EPOCH", "not-a-timestamp").output().unwrap();
    assert!(!result.status.success());
    assert_eq!(fs::read_to_string(output).unwrap(), "last successful output");
    assert!(!fs::read_dir(&f.0).unwrap().any(|entry| entry.unwrap().file_name().to_string_lossy().starts_with(".sifr-")));
}


#[test]
fn numbered_endnotes_and_index_resolve_in_all_four_exports() {
    use std::io::Read;
    use cosmic_text::FontSystem;
    use sifr::layout::{layout_pages, DrawCmd};
    let f = Fixture::new();
    let p = f.write("apparatus.sifr", include_str!("../example/book-apparatus.sifr"));
    let doc = load_document(&p, &PluginRegistry::new()).unwrap();
    let index = doc.blocks.iter().find_map(|b| match b {
        Block::Index { entries, .. } => Some(entries), _ => None
    }).unwrap();
    assert_eq!(index[0].title, "Library");
    assert_eq!(index[1].title, "Manuscripts");
    let pages = layout_pages(&doc, &mut FontSystem::new()).unwrap();
    let links: Vec<_> = pages.iter().flatten().filter_map(|cmd| match cmd {
        DrawCmd::Link { url, .. } => Some(url.as_str()), _ => None,
    }).collect();
    assert!(links.iter().filter(|url| **url == "#sifr-note-1").count() >= 2);
    assert!(links.contains(&"#sifr-note-2"));
    assert!(links.contains(&"#archive"));
    assert!(links.contains(&"#library"));
    for format in ["pdf","png","html","epub"] {
        let out = f.0.join(format!("apparatus.{format}"));
        let result = compile(&p, format, &out);
        assert!(result.status.success(), "{format}: {}", String::from_utf8_lossy(&result.stderr));
        if format == "html" {
            let html = fs::read_to_string(out).unwrap();
            assert!(html.contains("href=\"#sifr-note-1\""));
            assert!(html.contains("id=\"sifr-note-1\""));
            assert!(html.contains("class=\"sifr-index\""));
        } else if format == "epub" {
            let mut zip = zip::ZipArchive::new(fs::File::open(out).unwrap()).unwrap();
            let mut chapters = Vec::new();
            for i in 0..zip.len() {
                let mut file = zip.by_index(i).unwrap();
                if file.name().contains("chapter_") && file.name().ends_with(".xhtml") {
                    let mut text = String::new();
                    file.read_to_string(&mut text).unwrap();
                    chapters.push((file.name().to_owned(), text));
                }
            }
            let note = chapters.iter().find(|(_, text)| text.contains("id=\"sifr-note-1\"")).unwrap();
            let filename = note.0.rsplit('/').next().unwrap();
            assert!(chapters.iter().any(|(_, text)| text.contains(&format!("href=\"{filename}#sifr-note-1\""))));
        }
    }
}

#[test]
fn endnotes_validate_missing_duplicate_unused_and_unsupported_references() {
    let f = Fixture::new();
    for source in [
        "Text[^missing]\n",
        "Text[^a]\n[^a]: First\n[^a]: Second\n",
        "[^unused]: Unreferenced\n",
        "# Heading[^a]\n[^a]: Content\n",
        "Text[^a]\n[^a]: Content\n@notes\n@notes\n",
        "@index\n@index-entry[term=Missing,anchor=missing]\n@endindex\n",
        "# Chapter {#c}\n@index\n@index-entry[term=A,anchor=c]\n@index-entry[term=A,anchor=c]\n@endindex\n",
    ] {
        let p = f.write("invalid.sifr", source);
        assert!(load_document(&p, &PluginRegistry::new()).is_err(), "{source}");
    }
    let p = f.write("literal.sifr", "# Literal\n`[^example]`\n");
    assert!(load_document(&p, &PluginRegistry::new()).is_ok());
}


#[test]
fn docx_exports_editable_bilingual_content_bookmarks_and_tables() {
    use std::io::Read;
    let f = Fixture::new();
    let source = f.write("editable.sifr", include_str!("../example/editable.sifr"));
    let output = f.0.join("editable.docx");
    let result = compile(&source, "docx", &output);
    assert!(result.status.success(), "{}", String::from_utf8_lossy(&result.stderr));
    let mut zip = zip::ZipArchive::new(fs::File::open(output).unwrap()).unwrap();
    let mut xml = String::new();
    zip.by_name("word/document.xml").unwrap().read_to_string(&mut xml).unwrap();
    assert!(xml.contains("دليل النشر"));
    assert!(xml.contains("An English paragraph"));
    assert!(xml.contains("<w:bidi w:val=\"1\"/>"));
    assert!(xml.contains("<w:bidi w:val=\"0\"/>"));
    assert!(xml.contains("<w:tbl>"));
    assert!(xml.contains("<w:bookmarkStart"));
    assert!(xml.contains("<w:hyperlink w:anchor="));
    assert!(xml.contains("27 points"));
    assert!(zip.by_name("word/styles.xml").is_ok());
    assert!(zip.by_name("docProps/core.xml").is_ok());
}

#[test]
fn docx_embeds_raster_images_and_rejects_unsupported_shape_without_data_loss() {
    let f = Fixture::new();
    let mut img = tiny_skia::Pixmap::new(40, 20).unwrap();
    img.fill(tiny_skia::Color::from_rgba8(30, 80, 120, 255));
    img.save_png(f.0.join("image.png")).unwrap();
    let source = f.write("image.sifr", "# Illustration\n![Blue sample](image.png)\n");
    let output = f.0.join("image.docx");
    let result = compile(&source, "docx", &output);
    assert!(result.status.success(), "{}", String::from_utf8_lossy(&result.stderr));
    let mut zip = zip::ZipArchive::new(fs::File::open(&output).unwrap()).unwrap();
    assert!(zip.by_name("word/media/image1.png").is_ok());
    drop(zip);
    let before = fs::read(&output).unwrap();
    let bad = f.write("bad.sifr", "# Unsupported\n@circle(cx=100,cy=100,r=30)\n");
    assert!(!compile(&bad, "docx", &output).status.success());
    assert_eq!(fs::read(&output).unwrap(), before);
}


#[test]
fn tab_sets_have_unique_native_controls_and_static_fallbacks() {
    use std::io::Read;
    let f = Fixture::new();
    let p = f.write("tabs.sifr", include_str!("../example/tabs.sifr"));
    for format in ["pdf","png","html","epub","docx"] {
        let out = f.0.join(format!("tabs.{format}"));
        let result = compile(&p, format, &out);
        assert!(result.status.success(), "{format}: {}", String::from_utf8_lossy(&result.stderr));
        if format == "html" {
            let html = fs::read_to_string(out).unwrap();
            assert_eq!(html.matches("type=\"radio\"").count(), 5);
            assert_eq!(html.matches(" checked/").count(), 2);
            assert!(html.contains("name=\"sifr-tabs-1\""));
            assert!(html.contains("name=\"sifr-tabs-2\""));
            assert!(!html.contains("<script"));
        } else if format == "epub" || format == "docx" {
            let mut zip = zip::ZipArchive::new(fs::File::open(out).unwrap()).unwrap();
            let mut text = String::new();
            zip.by_name(if format == "epub" { "OEBPS/chapter_1.xhtml" } else { "word/document.xml" }).unwrap().read_to_string(&mut text).unwrap();
            for panel in ["English panel content.", "المحتوى العربي الكامل.", "Contenu français.", "Second detail."] {
                assert!(text.contains(panel), "{format}: {panel}");
            }
            assert!(!text.contains("type=\"radio\""));
        }
    }
    let invalid = f.write("invalid.sifr", "@tabs[title=Invalid,selected=3]\n@tab[label=A,text=Alpha]\n@tab[label=B,text=Beta]\n@endtabs\n");
    assert!(load_document(&invalid, &PluginRegistry::new()).is_err());
}


#[test]
fn check_command_renders_selected_formats_without_publishing_files() {
    let f = Fixture::new();
    let source = f.write("check.sifr", "# Verification\nمرحبا بالعالم.\n");
    for format in ["pdf","png","html","epub","docx"] {
        let result = Command::new(env!("CARGO_BIN_EXE_sifr")).arg("check").arg(&source)
            .args(["-f", format]).output().unwrap();
        assert!(result.status.success(), "{format}: {}", String::from_utf8_lossy(&result.stderr));
    }
    assert_eq!(fs::read_dir(&f.0).unwrap().count(), 1);
    let bad = f.write("bad.sifr", "# Missing\n@include(missing.sifr)\n");
    let result = Command::new(env!("CARGO_BIN_EXE_sifr")).arg("check").arg(bad)
        .args(["-f","pdf"]).output().unwrap();
    assert!(!result.status.success());
    assert_eq!(fs::read_dir(&f.0).unwrap().count(), 2);
}


#[test]
fn neutral_text_inherits_document_direction_and_chart_bars_follow_labels() {
    use std::io::Read;
    use cosmic_text::FontSystem;
    use sifr::layout::{layout_pages, DrawCmd};
    let f = Fixture::new();
    let source = f.write("direction.sifr", include_str!("../example/editable.sifr"));
    let doc = load_document(&source, &PluginRegistry::new()).unwrap();
    let pages = layout_pages(&doc, &mut FontSystem::new()).unwrap();
    assert!(pages.iter().flatten().any(|cmd| matches!(cmd,
        DrawCmd::RichLine { spans, rtl: true, .. } if plain_text(spans) == "[1]")));
    let partial = pages.iter().flatten().find_map(|cmd| match cmd {
        DrawCmd::Rect { x, w, h, color, .. } if (*h - 8.0).abs() < 0.01
            && *color == doc.theme.accent_color && *w < doc.theme.page_dimensions().0 - 2.0 * doc.theme.margin - 1.0 => Some(*x),
        _ => None,
    }).expect("partial chart bar");
    assert!((partial - doc.theme.margin).abs() < 0.01, "English bar must begin on the left");
    for format in ["html", "epub", "docx"] {
        let out = f.0.join(format!("direction.{format}"));
        let result = compile(&source, format, &out);
        assert!(result.status.success(), "{format}: {}", String::from_utf8_lossy(&result.stderr));
        let text = if format == "html" { fs::read_to_string(out).unwrap() } else {
            let mut zip = zip::ZipArchive::new(fs::File::open(out).unwrap()).unwrap();
            let mut text = String::new();
            for i in 0..zip.len() {
                let mut file = zip.by_index(i).unwrap();
                if (format == "epub" && file.name().ends_with(".xhtml")) || file.name() == "word/document.xml" {
                    file.read_to_string(&mut text).unwrap();
                }
            }
            text
        };
        if format != "docx" {
            assert!(text.contains("<h5 dir=\"rtl\" id=\"sifr-note-1\">[1]</h5>"), "{format}");
            assert!(text.contains("class=\"sifr-chart\" dir=\"ltr\""), "{format}");
            assert!(text.contains("scope=\"row\" dir=\"ltr\">Dexterity</th>"), "{format}");
        } else {
            let note = text.split("</w:p>").find(|p| p.contains("Heading5") && p.contains("[1]")).unwrap();
            assert!(note.contains("<w:bidi w:val=\"1\"/>"));
        }
    }
}


#[test]
fn docx_uses_logical_start_and_independent_table_direction() {
    use std::io::Read;
    let f = Fixture::new();
    let source = f.write("alignment.sifr", include_str!("../example/editable.sifr"));
    let output = f.0.join("alignment.docx");
    let result = compile(&source, "docx", &output);
    assert!(result.status.success(), "{}", String::from_utf8_lossy(&result.stderr));
    let mut zip = zip::ZipArchive::new(fs::File::open(output).unwrap()).unwrap();
    let mut xml = String::new();
    zip.by_name("word/document.xml").unwrap().read_to_string(&mut xml).unwrap();
    assert!(xml.contains("<w:bidi w:val=\"1\"/><w:jc w:val=\"start\"/>"));
    assert!(xml.contains("<w:bidi w:val=\"0\"/><w:jc w:val=\"start\"/>"));
    assert_eq!(xml.matches("<w:bidiVisual/>").count(), 1);
    assert_eq!(xml.matches("<w:bidiVisual w:val=\"0\"/>").count(), 1);
}


#[test]
fn theme_shadows_preserve_layout_and_semantic_content() {
    use cosmic_text::FontSystem;
    use sifr::layout::{DrawCmd, layout_pages};
    use std::io::Read;
    let f = Fixture::new();
    f.write("effects.toml", include_str!("../example/effects.toml"));
    let source = f.write("effects.sifr", include_str!("../example/effects.sifr"));
    let mut doc = load_document(&source, &PluginRegistry::new()).unwrap();
    let mut fonts = FontSystem::new();
    let decorated = layout_pages(&doc, &mut fonts).unwrap();
    assert_eq!(decorated.iter().flatten().filter(|c| matches!(c, DrawCmd::BoxShadow { .. })).count(), 3);
    let without_shadows: Vec<Vec<DrawCmd>> = decorated.into_iter().map(|page|
        page.into_iter().filter(|c| !matches!(c, DrawCmd::BoxShadow { .. })).collect()).collect();
    doc.theme.effects = Default::default();
    assert_eq!(without_shadows, layout_pages(&doc, &mut fonts).unwrap());
    for format in ["pdf", "png", "html", "epub", "docx"] {
        let out = f.0.join(format!("effects.{format}"));
        let result = compile(&source, format, &out);
        assert!(result.status.success(), "{format}: {}", String::from_utf8_lossy(&result.stderr));
        if format == "png" {
            let pixels = tiny_skia::Pixmap::load_png(&out).unwrap();
            assert!(pixels.data().chunks_exact(4).any(|p| p[2] > p[0].saturating_add(20)));
        } else if format == "html" {
            let text = fs::read_to_string(out).unwrap();
            assert!(text.contains("text-shadow: 1.5pt 2pt 2pt"));
            assert!(text.contains("box-shadow: 5pt 6pt 5pt"));
        } else if format == "epub" {
            let mut zip = zip::ZipArchive::new(fs::File::open(out).unwrap()).unwrap();
            let mut css = String::new();
            zip.by_name("OEBPS/style.css").unwrap().read_to_string(&mut css).unwrap();
            assert!(!css.contains("text-shadow:") && !css.contains("box-shadow:"));
        }
    }
}

#[test]
fn invalid_shadow_settings_fail_before_export() {
    let f = Fixture::new();
    let source = f.write("book.sifr", "@theme(theme.toml)\n# Test\n");
    for setting in ["blur = -1.0", "blur = 13.0", "opacity = 1.1", "offset_x = inf", "offset_y = -73.0", "blurr = 2.0"] {
        f.write("theme.toml", &format!("[effects.text_shadow]\n{setting}\n"));
        assert!(load_document(&source, &PluginRegistry::new()).is_err(), "{setting}");
    }
}

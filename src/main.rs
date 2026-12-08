use std::collections::{HashMap, HashSet};
use std::f32::consts::TAU;
use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::thread;
use std::time::{Duration, Instant, SystemTime};
use clap::{Parser, Subcommand, ValueEnum};
use cosmic_text::{
    fontdb, Attrs, Buffer, Color as CosmicColor, Family, FontSystem, Metrics, Shaping, Style,
    SwashCache, Weight,
};
use krilla::color::rgb;
use krilla::geom::{PathBuilder as PdfPathBuilder, Point};
use krilla::num::NormalizedF32;
use krilla::page::PageSettings;
use krilla::paint::Fill;
use krilla::text::{Font as PdfFont, GlyphId, KrillaGlyph};
use krilla::Document;
use serde::Deserialize;
use tiny_skia::{
    Color as SkiaColor, FillRule, Paint, PathBuilder as SkiaPathBuilder, Pixmap, Rect, Transform,
};
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipWriter};

// ==========================================
// 1. واجهة الأوامر (CLI)
// ==========================================
#[derive(Parser)]
#[command(name = "sifr", version, about = "محرك Sifr — Markdown Plus مع فصل البيانات والأشكال")]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// بناء ملف .sifr إلى PDF أو HTML أو EPUB أو PNG
    Compile {
        input: PathBuf,
        #[arg(short, long, value_enum, default_value_t = OutputFormat::Pdf)]
        format: OutputFormat,
        #[arg(short, long)]
        output: Option<PathBuf>,
    },
    /// مراقبة الملف الرئيسي وكل الفصول والملفات المضمّنة وإعادة البناء عند الحفظ
    Watch {
        input: PathBuf,
        #[arg(short, long, value_enum, default_value_t = OutputFormat::Pdf)]
        format: OutputFormat,
        #[arg(short, long)]
        output: Option<PathBuf>,
    },
}

#[derive(Copy, Clone, PartialEq, Eq, ValueEnum)]
enum OutputFormat {
    Pdf,
    Html,
    Epub,
    Png,
}

// ==========================================
// 2. هياكل الصفحة والشكل والبيانات والـ AST
// ==========================================
#[derive(Deserialize, Clone)]
#[serde(default)]
struct Theme {
    font_family: Option<String>,
    page_size: String,
    dir: Option<String>, // "rtl" | "ltr" | None (تلقائي حسب النص)
    page_bg: [u8; 3],
    text_color: [u8; 3],
    accent_color: [u8; 3],
    card_bg: [u8; 3],
    shape_color: [u8; 3],
    margin: f32,
    font_size: f32,
    line_height: f32,
}

impl Default for Theme {
    fn default() -> Self {
        Self {
            font_family: Some("Arial".to_string()),
            page_size: "a4".to_string(),
            dir: None,
            page_bg: [255, 255, 255],
            text_color: [30, 30, 34],
            accent_color: [146, 38, 16],
            card_bg: [247, 240, 224],
            shape_color: [180, 75, 45],
            margin: 48.0,
            font_size: 13.5,
            line_height: 21.0,
        }
    }
}

impl Theme {
    fn page_dimensions(&self) -> (f32, f32) {
        match self.page_size.to_lowercase().as_str() {
            "a5" => (420.0, 595.0),
            "letter" => (612.0, 792.0),
            "b5" => (499.0, 709.0),
            _ => (595.0, 842.0), // a4
        }
    }
}

#[derive(Deserialize, Clone)]
struct Monster {
    name: String,
    kind: String,
    ac: u32,
    hp: u32,
    stats: String,
    action: String,
}

#[derive(Deserialize, Default)]
struct MonsterBook {
    #[serde(default)]
    monsters: HashMap<String, Monster>,
}

#[derive(Clone, PartialEq, Eq)]
struct RichSpan {
    text: String,
    bold: bool,
    italic: bool,
}

#[derive(Clone)]
struct RichToken {
    parts: Vec<RichSpan>,
}

#[derive(Clone)]
enum Block {
    Heading { level: u8, spans: Vec<RichSpan> },
    Paragraph(Vec<RichSpan>),
    ListItem { ordered: bool, index: usize, spans: Vec<RichSpan> },
    Circle { cx: f32, cy: f32, r: f32, pad: f32 },
    StatBlock { id: String },
    PageBreak,
}

struct LoadedDoc {
    title: String,
    theme: Theme,
    monsters: HashMap<String, Monster>,
    blocks: Vec<Block>,
    watched_files: Vec<PathBuf>,
}

struct CircleObstacle {
    cx: f32,
    cy: f32,
    r: f32,
    padding: f32,
}

impl CircleObstacle {
    fn available_span(&self, y: f32, line_h: f32, margin: f32, page_w: f32) -> (f32, f32) {
        let eff_r = self.r + self.padding;
        let y_sample = self.cy.clamp(y, y + line_h);
        let dy = (y_sample - self.cy).abs();
        if dy >= eff_r {
            return (margin, page_w - margin);
        }
        let dx = (eff_r * eff_r - dy * dy).sqrt();
        let space_right = (page_w - margin) - (self.cx + dx);
        let space_left = (self.cx - dx) - margin;
        if space_right >= space_left && space_right >= 80.0 {
            ((self.cx + dx).max(margin), page_w - margin)
        } else if space_left >= 80.0 {
            (margin, (self.cx - dx).min(page_w - margin))
        } else {
            (margin, page_w - margin)
        }
    }
}

enum DrawCmd {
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

struct PositionedGlyph {
    font_id: fontdb::ID,
    font_size: f32,
    x: f32,
    y: f32,
    w: f32,
    glyph_id: u16,
    start: usize,
    end: usize,
}

// ==========================================
// 3. محلل Markdown Plus
// ==========================================
fn is_arabic_char(c: char) -> bool {
    matches!(c as u32, 0x0600..=0x06FF | 0x0750..=0x077F | 0x08A0..=0x08FF | 0xFB50..=0xFDFF | 0xFE70..=0xFEFF)
}

fn detect_rtl(spans: &[RichSpan], forced_dir: Option<&str>) -> bool {
    match forced_dir.map(|s| s.to_lowercase()).as_deref() {
        Some("rtl") => return true,
        Some("ltr") => return false,
        _ => {}
    }
    for sp in spans {
        for c in sp.text.chars() {
            if is_arabic_char(c) {
                return true;
            }
            if c.is_ascii_alphabetic() {
                return false;
            }
        }
    }
    false
}

fn plain_text(spans: &[RichSpan]) -> String {
    let mut s = String::new();
    for sp in spans {
        s.push_str(&sp.text);
    }
    s
}

fn parse_inline_spans(input: &str) -> Vec<RichSpan> {
    let mut spans: Vec<RichSpan> = Vec::new();
    let mut normal_buf = String::new();
    let chars: Vec<char> = input.chars().collect();
    let n = chars.len();
    let mut i = 0;

    let flush_normal = |buf: &mut String, out: &mut Vec<RichSpan>| {
        if !buf.is_empty() {
            out.push(RichSpan {
                text: std::mem::take(buf),
                bold: false,
                italic: false,
            });
        }
    };

    while i < n {
        if i + 1 < n && ((chars[i] == '_' && chars[i + 1] == '*') || (chars[i] == '*' && chars[i + 1] == '_')) {
            let close_a = chars[i + 1];
            let close_b = chars[i];
            if let Some(end) = (i + 2..n.saturating_sub(1)).find(|&j| chars[j] == close_a && chars[j + 1] == close_b) {
                if end > i + 2 {
                    flush_normal(&mut normal_buf, &mut spans);
                    let inner: String = chars[i + 2..end].iter().collect();
                    spans.push(RichSpan { text: inner, bold: true, italic: true });
                    i = end + 2;
                    continue;
                }
            }
        }
        if chars[i] == '*' && i + 1 < n && !chars[i + 1].is_whitespace() {
            if let Some(end) = (i + 1..n).find(|&j| chars[j] == '*') {
                if end > i + 1 {
                    flush_normal(&mut normal_buf, &mut spans);
                    let inner: String = chars[i + 1..end].iter().collect();
                    spans.push(RichSpan { text: inner, bold: true, italic: false });
                    i = end + 1;
                    continue;
                }
            }
        }
        let prev_boundary = i == 0 || chars[i - 1].is_whitespace() || matches!(chars[i - 1], '(' | '[' | '"' | '،');
        if chars[i] == '_' && prev_boundary && i + 1 < n && !chars[i + 1].is_whitespace() {
            if let Some(end) = (i + 1..n).find(|&j| chars[j] == '_') {
                if end > i + 1 {
                    flush_normal(&mut normal_buf, &mut spans);
                    let inner: String = chars[i + 1..end].iter().collect();
                    spans.push(RichSpan { text: inner, bold: false, italic: true });
                    i = end + 1;
                    continue;
                }
            }
        }
        normal_buf.push(chars[i]);
        i += 1;
    }
    flush_normal(&mut normal_buf, &mut spans);
    if spans.is_empty() {
        spans.push(RichSpan { text: String::new(), bold: false, italic: false });
    }
    spans
}

fn spans_to_tokens(spans: &[RichSpan]) -> Vec<RichToken> {
    let mut tokens = Vec::new();
    let mut current: Vec<RichSpan> = Vec::new();
    for sp in spans {
        for ch in sp.text.chars() {
            if ch.is_whitespace() {
                if !current.is_empty() {
                    tokens.push(RichToken { parts: std::mem::take(&mut current) });
                }
            } else if let Some(last) = current.last_mut() {
                if last.bold == sp.bold && last.italic == sp.italic {
                    last.text.push(ch);
                } else {
                    current.push(RichSpan { text: ch.to_string(), bold: sp.bold, italic: sp.italic });
                }
            } else {
                current.push(RichSpan { text: ch.to_string(), bold: sp.bold, italic: sp.italic });
            }
        }
    }
    if !current.is_empty() {
        tokens.push(RichToken { parts: current });
    }
    tokens
}

fn tokens_to_line_spans(tokens: &[RichToken]) -> Vec<RichSpan> {
    let mut out: Vec<RichSpan> = Vec::new();
    for (idx, tok) in tokens.iter().enumerate() {
        if idx > 0 {
            if let Some(last) = out.last_mut() {
                if !last.bold && !last.italic {
                    last.text.push(' ');
                } else {
                    out.push(RichSpan { text: " ".to_string(), bold: false, italic: false });
                }
            }
        }
        for part in &tok.parts {
            if let Some(last) = out.last_mut() {
                if last.bold == part.bold && last.italic == part.italic {
                    last.text.push_str(&part.text);
                    continue;
                }
            }
            out.push(part.clone());
        }
    }
    out
}

fn parse_ordered_list_item(line: &str) -> Option<(usize, &str)> {
    let dot_pos = line.find(". ")?;
    if dot_pos == 0 { return None; }
    let num_part = &line[..dot_pos];
    if !num_part.chars().all(|c| c.is_ascii_digit()) { return None; }
    let num = num_part.parse::<usize>().ok()?;
    Some((num, line[dot_pos + 2..].trim()))
}

fn parse_heading(line: &str) -> Option<(u8, &str)> {
    let hashes = line.bytes().take_while(|&b| b == b'#').count();
    if (1..=5).contains(&hashes) && line.as_bytes().get(hashes) == Some(&b' ') {
        Some((hashes as u8, line[hashes + 1..].trim()))
    } else {
        None
    }
}

fn generate_lorem(count: usize, arabic: bool) -> String {
    const LATIN: &[&str] = &[
        "Lorem ", "ipsum ", "dolor ", "sit ", "amet, ", "consectetur ", "adipiscing ", "elit. ",
        "Sed ", "do ", "eiusmod ", "tempor ", "incididunt ", "ut ", "labore ", "et ", "dolore ",
        "magna ", "aliqua. ", "Ut ", "enim ", "ad ", "minim ", "veniam, ", "quis ", "nostrud ",
        "exercitation ", "ullamco ", "laboris ", "nisi ", "ut ", "aliquip ", "ex ", "ea ", "commodo ",
        "consequat. ", "Duis ", "aute ", "irure ", "dolor ", "in ", "reprehenderit ", "in ",
        "voluptate ", "velit ", "esse ", "cillum ", "dolore ", "eu ", "fugiat ", "nulla ", "pariatur. ",
    ];
    const ARABIC: &[&str] = &[
        "في ", "أعماق ", "المكتبة ", "القديمة ", "حيث ", "تتراكم ", "المخطوطات ", "والأسفار ",
        "المذهّبة، ", "تنبعث ", "حكايات ", "المغامرين ", "عبر ", "صفحات ", "مرتبة ", "بعناية ",
        "فائقة. ", "كل ", "فصل ", "يحمل ", "أسراراً ", "جديدة ", "تُروى ", "بوضوح ", "وجمال ",
        "في ", "التنضيد ", "والطباعة. ",
    ];
    let bank = if arabic { ARABIC } else { LATIN };
    let mut out = Vec::with_capacity(count);
    for i in 0..count {
        out.push(bank[i % bank.len()]);
    }
    out.join("")
}

fn parse_kv_block(raw: &str) -> Vec<(String, String)> {
    let mut pairs = Vec::new();
    for line in raw.split(&['\n', ','][..]) {
        let trimmed = line.trim();
        if trimmed.is_empty() { continue; }
        let sep_idx = trimmed.find(':').into_iter().chain(trimmed.find('=')).min();
        if let Some(pos) = sep_idx {
            let k = trimmed[..pos].trim().to_lowercase();
            let v = trimmed[pos + 1..].trim().trim_matches('"').trim_matches('\'').to_string();
            if !k.is_empty() {
                pairs.push((k, v));
            }
        }
    }
    pairs
}

fn extract_arg(line: &str) -> String {
    if let (Some(a), Some(b)) = (line.find('('), line.rfind(')')) {
        line[a + 1..b].trim().trim_matches('"').trim_matches('\'').to_string()
    } else if let (Some(a), Some(b)) = (line.find('['), line.rfind(']')) {
        line[a + 1..b].trim().trim_matches('"').trim_matches('\'').to_string()
    } else {
        String::new()
    }
}

// ==========================================
// 4. قراءة الملفات وحل التضمين
// ==========================================
fn apply_page_kv(theme: &mut Theme, pairs: &[(String, String)]) {
    for (k, v) in pairs {
        match k.as_str() {
            "size" => theme.page_size = v.clone(),
            "font" | "font_family" => theme.font_family = Some(v.clone()),
            "dir" | "direction" => theme.dir = Some(v.clone()),
            "margin" => { if let Ok(n) = v.parse::<f32>() { theme.margin = n; } }
            "font_size" | "text_size" => { if let Ok(n) = v.parse::<f32>() { theme.font_size = n; } }
            "line_height" => { if let Ok(n) = v.parse::<f32>() { theme.line_height = n; } }
            _ => {}
        }
    }
}

fn parse_sifr_recursive(
    file_path: &Path,
    visited: &mut HashSet<PathBuf>,
    watched: &mut Vec<PathBuf>,
    blocks: &mut Vec<Block>,
    theme_path: &mut Option<PathBuf>,
    page_overrides: &mut Vec<(String, String)>,
    data_paths: &mut Vec<PathBuf>,
    doc_title: &mut Option<String>,
) -> Result<(), String> {
    let canonical = fs::canonicalize(file_path)
        .map_err(|e| format!("تعذر العثور على الملف {}: {e}", file_path.display()))?;
    
    if !visited.insert(canonical.clone()) {
        return Err(format!("تم اكتشاف تضمين دائري (@include): {}", file_path.display()));
    }
    
    watched.push(canonical.clone());
    let parent_dir = canonical.parent().unwrap_or_else(|| Path::new("."));
    let content = fs::read_to_string(&canonical)
        .map_err(|e| format!("تعذر قراءة {}: {e}", file_path.display()))?;
    
    let mut para_buf = String::new();
    let flush_para = |buf: &mut String, out: &mut Vec<Block>| {
        let trimmed = buf.trim();
        if !trimmed.is_empty() {
            out.push(Block::Paragraph(parse_inline_spans(trimmed)));
        }
        buf.clear();
    };
    
    let lines: Vec<&str> = content.lines().collect();
    let mut i = 0;
    
    while i < lines.len() {
        let line = lines[i].trim();
        if line.is_empty() {
            flush_para(&mut para_buf, blocks);
            i += 1;
            continue;
        }
        if line.starts_with("//") {
            i += 1;
            continue;
        }
        
        if line.starts_with('@') && line.contains('[') && !line.contains(']') {
            flush_para(&mut para_buf, blocks);
            let mut combined = line.to_string();
            while i + 1 < lines.len() && !combined.contains(']') {
                i += 1;
                combined.push('\n');
                combined.push_str(lines[i]);
            }
            let cmd_name = combined.split('[').next().unwrap_or("").trim();
            let inner = combined.find('[').and_then(|a| combined.rfind(']').map(|b| &combined[a + 1..b])).unwrap_or("");
            let pairs = parse_kv_block(inner);
            
            match cmd_name {
                "@page" => page_overrides.extend(pairs),
                "@circle" => {
                    let (mut cx, mut cy, mut r, mut pad) = (155.0_f32, -1.0_f32, 90.0_f32, 14.0_f32);
                    for (k, v) in pairs {
                        if let Ok(val) = v.parse::<f32>() {
                            match k.as_str() {
                                "cx" => cx = val, "cy" => cy = val, "r" => r = val, "pad" => pad = val,
                                _ => {}
                            }
                        }
                    }
                    blocks.push(Block::Circle { cx, cy, r, pad });
                }
                "@StatBlock" => {
                    if let Some((_, id)) = pairs.into_iter().find(|(k, _)| k == "id") {
                        blocks.push(Block::StatBlock { id });
                    }
                }
                _ => {}
            }
            i += 1;
            continue;
        }
        
        if line.starts_with("@page[") {
            flush_para(&mut para_buf, blocks);
            page_overrides.extend(parse_kv_block(&extract_arg(line)));
        } else if line.starts_with("@include(") {
            flush_para(&mut para_buf, blocks);
            let rel = extract_arg(line);
            parse_sifr_recursive(&parent_dir.join(rel), visited, watched, blocks, theme_path, page_overrides, data_paths, doc_title)?;
        } else if line.starts_with("@theme(") {
            flush_para(&mut para_buf, blocks);
            *theme_path = Some(parent_dir.join(extract_arg(line)));
        } else if line.starts_with("@data(") {
            flush_para(&mut para_buf, blocks);
            data_paths.push(parent_dir.join(extract_arg(line)));
        } else if line == "@pagebreak" || line == "@pagebreak()" {
            flush_para(&mut para_buf, blocks);
            blocks.push(Block::PageBreak);
        } else if line.starts_with("@lorem(") {
            flush_para(&mut para_buf, blocks);
            let arg = extract_arg(line);
            let mut count = 100_usize;
            let mut arabic = false;
            for part in arg.split(',') {
                let p = part.trim();
                if let Ok(n) = p.parse::<usize>() { count = n; }
                else if p.contains("ar") { arabic = true; }
            }
            let txt = generate_lorem(count, arabic);
            blocks.push(Block::Paragraph(vec![RichSpan { text: txt, bold: false, italic: false }]));
        } else if line.starts_with("@circle(") || line.starts_with("@circle[") {
            flush_para(&mut para_buf, blocks);
            let (mut cx, mut cy, mut r, mut pad) = (155.0_f32, -1.0_f32, 90.0_f32, 14.0_f32);
            for (k, v) in parse_kv_block(&extract_arg(line)) {
                if let Ok(val) = v.parse::<f32>() {
                    match k.as_str() {
                        "cx" => cx = val, "cy" => cy = val, "r" => r = val, "pad" => pad = val,
                        _ => {}
                    }
                }
            }
            blocks.push(Block::Circle { cx, cy, r, pad });
        } else if line.starts_with("@StatBlock(") || line.starts_with("@StatBlock[") {
            flush_para(&mut para_buf, blocks);
            let id = parse_kv_block(&extract_arg(line))
                .into_iter()
                .find(|(k, _)| k == "id")
                .map(|(_, v)| v)
                .unwrap_or_else(|| extract_arg(line));
            if !id.is_empty() {
                blocks.push(Block::StatBlock { id });
            }
        } else if let Some((level, text)) = parse_heading(line) {
            flush_para(&mut para_buf, blocks);
            let spans = parse_inline_spans(text);
            if level == 1 && doc_title.is_none() {
                *doc_title = Some(plain_text(&spans));
            }
            blocks.push(Block::Heading { level, spans });
        } else if let Some((num, text)) = parse_ordered_list_item(line) {
            flush_para(&mut para_buf, blocks);
            blocks.push(Block::ListItem { ordered: true, index: num, spans: parse_inline_spans(text) });
        } else if let Some(text) = line.strip_prefix("- ") {
            flush_para(&mut para_buf, blocks);
            blocks.push(Block::ListItem { ordered: false, index: 0, spans: parse_inline_spans(text.trim()) });
        } else {
            if !para_buf.is_empty() { para_buf.push(' '); }
            para_buf.push_str(line);
        }
        i += 1;
    }
    flush_para(&mut para_buf, blocks);
    visited.remove(&canonical);
    Ok(())
}

fn load_document(entry_file: &Path) -> Result<LoadedDoc, String> {
    let mut visited = HashSet::new();
    let mut watched_files = Vec::new();
    let mut blocks = Vec::new();
    let mut theme_path: Option<PathBuf> = None;
    let mut page_overrides: Vec<(String, String)> = Vec::new();
    let mut data_paths: Vec<PathBuf> = Vec::new();
    let mut doc_title: Option<String> = None;
    
    parse_sifr_recursive(entry_file, &mut visited, &mut watched_files, &mut blocks, &mut theme_path, &mut page_overrides, &mut data_paths, &mut doc_title)?;
    
    let mut theme = if let Some(tp) = theme_path {
        let canon = fs::canonicalize(&tp).unwrap_or(tp);
        watched_files.push(canon.clone());
        let raw = fs::read_to_string(&canon).map_err(|e| format!("تعذر قراءة ملف الشكل {}: {e}", canon.display()))?;
        toml::from_str(&raw).map_err(|e| format!("خطأ في ملف الشكل {}: {e}", canon.display()))?
    } else {
        Theme::default()
    };
    
    apply_page_kv(&mut theme, &page_overrides);
    
    let mut monsters = HashMap::new();
    for dp in data_paths {
        let canon = fs::canonicalize(&dp).unwrap_or(dp);
        watched_files.push(canon.clone());
        let raw = fs::read_to_string(&canon).map_err(|e| format!("تعذر قراءة ملف البيانات {}: {e}", canon.display()))?;
        let book: MonsterBook = toml::from_str(&raw).map_err(|e| format!("خطأ في ملف البيانات {}: {e}", canon.display()))?;
        monsters.extend(book.monsters);
    }
    
    let fallback_title = entry_file.file_stem().and_then(|s| s.to_str()).unwrap_or("Sifr Document").to_string();
    
    Ok(LoadedDoc {
        title: doc_title.unwrap_or(fallback_title),
        theme,
        monsters,
        blocks,
        watched_files,
    })
}

// ==========================================
// 5. محرك القياس والرسم للنصوص المنسقة
// ==========================================
fn make_attrs(font_family: Option<&str>) -> Attrs<'_> {
    match font_family {
        Some(name) if !name.trim().is_empty() => Attrs::new().family(Family::Name(name.trim())),
        _ => Attrs::new(),
    }
}

fn span_attrs<'a>(base: &Attrs<'a>, bold: bool, italic: bool) -> Attrs<'a> {
    let mut a = base.clone();
    if bold { a = a.weight(Weight::BOLD); }
    if italic { a = a.style(Style::Italic); }
    a
}

fn measure_rich_width(
    font_system: &mut FontSystem,
    spans: &[RichSpan],
    font_size: f32,
    line_height: f32,
    font_family: Option<&str>,
) -> f32 {
    let base = make_attrs(font_family);
    let mut buf = Buffer::new(font_system, Metrics::new(font_size, line_height));
    let mut b = buf.borrow_with(font_system);
    b.set_size(Some(5000.0), Some(line_height * 2.0));
    let pairs: Vec<(&str, Attrs<'_>)> = spans.iter().map(|s| (s.text.as_str(), span_attrs(&base, s.bold, s.italic))).collect();
    b.set_rich_text(pairs, &base, Shaping::Advanced, None);
    b.layout_runs().next().map(|r| r.line_w).unwrap_or(0.0)
}

// ==========================================
// 6. محرك التخطيط متعدد الصفحات
// ==========================================
fn layout_pages(doc: &LoadedDoc, font_system: &mut FontSystem) -> Vec<Vec<DrawCmd>> {
    let theme = &doc.theme;
    let (page_w, page_h) = theme.page_dimensions();
    let font_family = theme.font_family.as_deref();
    let max_y = page_h - theme.margin;
    let mut pages: Vec<Vec<DrawCmd>> = Vec::new();
    
    let mut cmds: Vec<DrawCmd> = vec![DrawCmd::Rect { x: 0.0, y: 0.0, w: page_w, h: page_h, color: theme.page_bg }];
    let mut cursor_y = theme.margin;
    let mut obstacles: Vec<CircleObstacle> = Vec::new();
    
    let push_new_page = |pages: &mut Vec<Vec<DrawCmd>>, cmds: &mut Vec<DrawCmd>, cursor_y: &mut f32, obstacles: &mut Vec<CircleObstacle>| {
        pages.push(std::mem::take(cmds));
        cmds.push(DrawCmd::Rect { x: 0.0, y: 0.0, w: page_w, h: page_h, color: theme.page_bg });
        *cursor_y = theme.margin;
        obstacles.clear();
    };
    
    let mut layout_wrapped_spans = |spans: &[RichSpan], left_pad: f32, right_pad: f32, fsize: f32, lh: f32, col: [u8; 3], rtl: bool, after_gap: f32, pages: &mut Vec<Vec<DrawCmd>>, cmds: &mut Vec<DrawCmd>, cursor_y: &mut f32, obstacles: &mut Vec<CircleObstacle>| {
        let tokens = spans_to_tokens(spans);
        let mut idx = 0;
        while idx < tokens.len() {
            if *cursor_y + lh > max_y {
                push_new_page(pages, cmds, cursor_y, obstacles);
            }
            let (mut x_start, mut x_end) = (theme.margin + left_pad, page_w - theme.margin - right_pad);
            for obs in obstacles.iter() {
                let (s, e) = obs.available_span(*cursor_y, lh, theme.margin, page_w);
                x_start = x_start.max(s + left_pad);
                x_end = x_end.min(e - right_pad);
            }
            let avail_w = (x_end - x_start).max(60.0);
            let mut end = idx + 1;
            while end <= tokens.len() {
                let candidate = tokens_to_line_spans(&tokens[idx..end]);
                let w = measure_rich_width(font_system, &candidate, fsize, lh, font_family);
                if w > avail_w && end > idx + 1 {
                    end -= 1;
                    break;
                }
                if end == tokens.len() { break; }
                end += 1;
            }
            let line_spans = tokens_to_line_spans(&tokens[idx..end]);
            cmds.push(DrawCmd::RichLine { spans: line_spans, x_start, x_end, y: *cursor_y, font_size: fsize, line_height: lh, color: col, rtl });
            *cursor_y += lh;
            idx = end;
        }
        *cursor_y += after_gap;
    };
    
    for block in &doc.blocks {
        match block {
            Block::PageBreak => {
                if cursor_y > theme.margin + 1.0 {
                    push_new_page(&mut pages, &mut cmds, &mut cursor_y, &mut obstacles);
                }
            }
            Block::Heading { level, spans } => {
                let (h_size, h_lh, col) = match level {
                    1 => (theme.font_size + 11.0, theme.line_height + 12.0, theme.accent_color),
                    2 => (theme.font_size + 7.0, theme.line_height + 8.0, theme.accent_color),
                    3 => (theme.font_size + 4.0, theme.line_height + 5.0, theme.text_color),
                    4 => (theme.font_size + 2.0, theme.line_height + 3.0, theme.text_color),
                    _ => (theme.font_size + 0.5, theme.line_height + 1.0, theme.accent_color),
                };
                if cursor_y + h_lh + 14.0 > max_y {
                    push_new_page(&mut pages, &mut cmds, &mut cursor_y, &mut obstacles);
                }
                let rtl = detect_rtl(spans, theme.dir.as_deref());
                let bold_spans: Vec<RichSpan> = spans.iter().map(|s| RichSpan { text: s.text.clone(), bold: true, italic: s.italic }).collect();
                layout_wrapped_spans(&bold_spans, 0.0, 0.0, h_size, h_lh, col, rtl, if *level == 1 { 4.0 } else { 6.0 }, &mut pages, &mut cmds, &mut cursor_y, &mut obstacles);
                if *level == 1 {
                    cmds.push(DrawCmd::Rect { x: theme.margin, y: cursor_y, w: page_w - 2.0 * theme.margin, h: 2.0, color: theme.accent_color });
                    cursor_y += 14.0;
                }
            }
            Block::Paragraph(spans) => {
                let rtl = detect_rtl(spans, theme.dir.as_deref());
                layout_wrapped_spans(spans, 0.0, 0.0, theme.font_size, theme.line_height, theme.text_color, rtl, 9.0, &mut pages, &mut cmds, &mut cursor_y, &mut obstacles);
            }
            Block::ListItem { ordered, index, spans } => {
                if cursor_y + theme.line_height > max_y {
                    push_new_page(&mut pages, &mut cmds, &mut cursor_y, &mut obstacles);
                }
                let rtl = detect_rtl(spans, theme.dir.as_deref());
                let marker = if *ordered { format!("{index}.") } else { "•".to_string() };
                let (m_start, m_end) = if rtl { (page_w - theme.margin - 22.0, page_w - theme.margin) } else { (theme.margin, theme.margin + 22.0) };
                cmds.push(DrawCmd::RichLine { spans: vec![RichSpan { text: marker, bold: true, italic: false }], x_start: m_start, x_end: m_end, y: cursor_y, font_size: theme.font_size, line_height: theme.line_height, color: theme.accent_color, rtl });
                let (l_pad, r_pad) = if rtl { (0.0, 24.0) } else { (24.0, 0.0) };
                layout_wrapped_spans(spans, l_pad, r_pad, theme.font_size, theme.line_height, theme.text_color, rtl, 4.0, &mut pages, &mut cmds, &mut cursor_y, &mut obstacles);
            }
            Block::Circle { cx, cy, r, pad } => {
                let actual_cy = if *cy < 0.0 { cursor_y + *r + 10.0 } else { *cy };
                cmds.push(DrawCmd::Circle { cx: *cx, cy: actual_cy, r: *r, color: theme.shape_color });
                obstacles.push(CircleObstacle { cx: *cx, cy: actual_cy, r: *r, padding: *pad });
            }
            Block::StatBlock { id } => {
                if let Some(m) = doc.monsters.get(id) {
                    for obs in &obstacles {
                        if cursor_y < obs.cy + obs.r + obs.padding {
                            cursor_y = obs.cy + obs.r + obs.padding + 16.0;
                        }
                    }
                    let card_h = 152.0;
                    if cursor_y + card_h > max_y {
                        push_new_page(&mut pages, &mut cmds, &mut cursor_y, &mut obstacles);
                    }
                    let card_x = theme.margin;
                    let card_w = page_w - 2.0 * theme.margin;
                    let pad = 14.0;
                    cmds.push(DrawCmd::Rect { x: card_x, y: cursor_y, w: card_w, h: card_h, color: theme.card_bg });
                    cmds.push(DrawCmd::Rect { x: card_x, y: cursor_y, w: card_w, h: 3.5, color: theme.accent_color });
                    cmds.push(DrawCmd::Rect { x: card_x, y: cursor_y + card_h - 3.5, w: card_w, h: 3.5, color: theme.accent_color });
                    let mut cy = cursor_y + 14.0;
                    let rows = [
                        (m.name.clone(), true, false, theme.font_size + 4.0, theme.accent_color),
                        (m.kind.clone(), false, true, theme.font_size - 1.5, theme.text_color),
                        (format!("AC: {}   |   HP: {}", m.ac, m.hp), true, false, theme.font_size - 0.5, theme.accent_color),
                        (m.stats.clone(), false, false, theme.font_size - 2.0, theme.text_color),
                        (m.action.clone(), false, false, theme.font_size - 1.0, theme.text_color),
                    ];
                    for (txt, bold, italic, sz, col) in rows {
                        let sp = vec![RichSpan { text: txt, bold, italic }];
                        let rtl = detect_rtl(&sp, None);
                        cmds.push(DrawCmd::RichLine { spans: sp, x_start: card_x + pad, x_end: card_x + card_w - pad, y: cy, font_size: sz, line_height: theme.line_height, color: col, rtl });
                        cy += 24.0;
                    }
                    cursor_y += card_h + 18.0;
                }
            }
        }
    }
    pages.push(cmds);
    pages
}

// ==========================================
// 7. مصدّرات الإخراج (PDF / PNG / HTML / EPUB)
// ==========================================
fn get_or_load_pdf_font(font_system: &FontSystem, cache: &mut HashMap<fontdb::ID, PdfFont>, font_id: fontdb::ID) -> Option<PdfFont> {
    if let Some(f) = cache.get(&font_id) { return Some(f.clone()); }
    let font = font_system.db().with_face_data(font_id, |data, index| PdfFont::new(data.to_vec().into(), index)).flatten()?;
    cache.insert(font_id, font.clone());
    Some(font)
}

fn export_pdf(doc: &LoadedDoc, pages: &[Vec<DrawCmd>], out_path: &Path, font_system: &mut FontSystem, pdf_font_cache: &mut HashMap<fontdb::ID, PdfFont>) -> Result<(), String> {
    let (page_w, page_h) = doc.theme.page_dimensions();
    let font_family = doc.theme.font_family.as_deref();
    let base_attrs = make_attrs(font_family);
    let mut document = Document::new();
    
    for page_cmds in pages {
        let settings = PageSettings::from_wh(page_w, page_h).ok_or("أبعاد صفحة غير صالحة")?;
        let mut pdf_page = document.start_page_with(settings);
        let mut surface = pdf_page.surface();
        
        for cmd in page_cmds {
            match cmd {
                DrawCmd::Rect { x, y, w, h, color } => {
                    let mut pb = PdfPathBuilder::new();
                    pb.move_to(*x, *y); pb.line_to(x + w, *y); pb.line_to(x + w, y + h); pb.line_to(*x, y + h); pb.close();
                    if let Some(path) = pb.finish() {
                        surface.set_fill(Some(Fill { paint: rgb::Color::new(color[0], color[1], color[2]).into(), opacity: NormalizedF32::ONE, rule: Default::default() }));
                        surface.draw_path(&path);
                    }
                }
                DrawCmd::Circle { cx, cy, r, color } => {
                    let mut pb = PdfPathBuilder::new();
                    let steps = 48;
                    for i in 0..steps {
                        let angle = (i as f32 / steps as f32) * TAU;
                        let px = cx + r * angle.cos(); let py = cy + r * angle.sin();
                        if i == 0 { pb.move_to(px, py); } else { pb.line_to(px, py); }
                    }
                    pb.close();
                    if let Some(path) = pb.finish() {
                        surface.set_fill(Some(Fill { paint: rgb::Color::new(color[0], color[1], color[2]).into(), opacity: NormalizedF32::ONE, rule: Default::default() }));
                        surface.draw_path(&path);
                    }
                }
                DrawCmd::RichLine { spans, x_start, x_end, y, font_size, line_height, color, rtl } => {
                    let line_w = measure_rich_width(font_system, spans, *font_size, *line_height, font_family);
                    let draw_x = if *rtl { x_end - line_w } else { *x_start };
                    let mut buf = Buffer::new(font_system, Metrics::new(*font_size, *line_height));
                    let (line_text_owned, positioned): (String, Vec<PositionedGlyph>) = {
                        let mut b = buf.borrow_with(font_system);
                        b.set_size(Some((line_w + 2.0).max(10.0)), Some(line_height * 1.5));
                        let pairs: Vec<(&str, Attrs<'_>)> = spans.iter().map(|s| (s.text.as_str(), span_attrs(&base_attrs, s.bold, s.italic))).collect();
                        b.set_rich_text(pairs, &base_attrs, Shaping::Advanced, None);
                        let mut out = Vec::new();
                        let mut run_str = String::new();
                        for run in b.layout_runs() {
                            if run_str.is_empty() { run_str = run.text.to_string(); }
                            let baseline_y = y + run.line_y;
                            for g in run.glyphs {
                                let fsize = g.font_size.max(0.1);
                                let start = g.start.min(run.text.len());
                                let end = g.end.min(run.text.len()).max(start);
                                out.push(PositionedGlyph { font_id: g.font_id, font_size: fsize, x: draw_x + g.x + (fsize * g.x_offset), y: baseline_y - (fsize * g.y_offset), w: g.w, glyph_id: g.glyph_id, start, end });
                            }
                        }
                        (run_str, out)
                    };
                    surface.set_fill(Some(Fill { paint: rgb::Color::new(color[0], color[1], color[2]).into(), opacity: NormalizedF32::ONE, rule: Default::default() }));
                    for pg in positioned {
                        if let Some(pdf_font) = get_or_load_pdf_font(font_system, pdf_font_cache, pg.font_id) {
                            let kg = KrillaGlyph::new(GlyphId::new(pg.glyph_id as u32), pg.w / pg.font_size, 0.0, 0.0, 0.0, pg.start..pg.end, None);
                            surface.draw_glyphs(Point::from_xy(pg.x, pg.y), &[kg], pdf_font, &line_text_owned, pg.font_size, false);
                        }
                    }
                }
            }
        }
        surface.finish();
        pdf_page.finish();
    }
    let pdf_bytes = document.finish().map_err(|e| format!("فشل توليد PDF: {e:?}"))?;
    let tmp = out_path.with_extension("tmp.pdf");
    fs::write(&tmp, pdf_bytes).map_err(|e| format!("فشل كتابة PDF: {e}"))?;
    fs::rename(&tmp, out_path).map_err(|e| format!("فشل حفظ PDF: {e}"))?;
    Ok(())
}

fn export_pngs(doc: &LoadedDoc, pages: &[Vec<DrawCmd>], out_path: &Path, font_system: &mut FontSystem, swash_cache: &mut SwashCache) -> Result<(), String> {
    let scale = 3.0_f32;
    let (page_w, page_h) = doc.theme.page_dimensions();
    let font_family = doc.theme.font_family.as_deref();
    let base_attrs = make_attrs(font_family);
    
    for (idx, page_cmds) in pages.iter().enumerate() {
        let mut pixmap = Pixmap::new((page_w * scale) as u32, (page_h * scale) as u32).ok_or("فشل إنشاء Pixmap")?;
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
                    let fs_hi = font_size * scale;
                    let lh_hi = line_height * scale;
                    let line_w_hi = measure_rich_width(font_system, spans, fs_hi, lh_hi, font_family);
                    let draw_x_hi = if *rtl { (x_end * scale) - line_w_hi } else { x_start * scale };
                    let mut buf_hi = Buffer::new(font_system, Metrics::new(fs_hi, lh_hi));
                    let mut b_hi = buf_hi.borrow_with(font_system);
                    b_hi.set_size(Some((line_w_hi + 4.0).max(20.0)), Some(lh_hi * 1.5));
                    let pairs: Vec<(&str, Attrs<'_>)> = spans.iter().map(|s| (s.text.as_str(), span_attrs(&base_attrs, s.bold, s.italic))).collect();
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
        pixmap.save_png(&tmp).map_err(|e| format!("فشل حفظ PNG: {e}"))?;
        fs::rename(&tmp, &target).map_err(|e| format!("فشل تسمية PNG: {e}"))?;
    }
    Ok(())
}

fn esc_xml(s: &str) -> String {
    s.replace('&', "&amp;")
     .replace('<', "&lt;")
     .replace('>', "&gt;")
     .replace('"', "&quot;")
}

fn spans_to_html(spans: &[RichSpan]) -> String {
    let mut out = String::new();
    for sp in spans {
        let escaped = esc_xml(&sp.text);
        match (sp.bold, sp.italic) {
            (true, true) => out.push_str(&format!("<strong><em>{}</em></strong>", escaped)),
            (true, false) => out.push_str(&format!("<strong>{}</strong>", escaped)),
            (false, true) => out.push_str(&format!("<em>{}</em>", escaped)),
            (false, false) => out.push_str(&escaped),
        }
    }
    out
}

fn rgb_hex(c: [u8; 3]) -> String {
    format!("#{:02X}{:02X}{:02X}", c[0], c[1], c[2])
}

fn doc_is_rtl(doc: &LoadedDoc) -> bool {
    if let Some(d) = doc.theme.dir.as_deref() {
        return d.eq_ignore_ascii_case("rtl");
    }
    doc.blocks.iter().any(|b| match b {
        Block::Heading { spans, .. } | Block::Paragraph(spans) | Block::ListItem { spans, .. } => detect_rtl(spans, None),
        _ => false,
    })
}

fn build_theme_css(theme: &Theme, rtl: bool) -> String {
    let font = theme.font_family.as_deref().unwrap_or("sans-serif");
    let dir = if rtl { "rtl" } else { "ltr" };
    format!(
        r#"body {{
    direction: {dir};
    font-family: "{font}", "Amiri", "Noto Naskh Arabic", sans-serif;
    background: {bg};
    color: {fg};
    margin: 0;
    padding: 2rem 1rem;
    line-height: 1.7;
}}
.book-page {{ max-width: 740px; margin: 0 auto; }}
h1 {{ color: {acc}; border-bottom: 2px solid {acc}; padding-bottom: 0.35rem; }}
h2, h5 {{ color: {acc}; }}
.stat-block {{
    background: {card};
    border-top: 3.5px solid {acc};
    border-bottom: 3.5px solid {acc};
    padding: 1rem 1.25rem;
    margin: 1.5rem 0;
    clear: both;
}}
.stat-block h3 {{ margin: 0 0 0.25rem 0; color: {acc}; }}
.stat-meta {{ color: {acc}; font-weight: bold; margin: 0.5rem 0; }}
.stat-nums {{ direction: ltr; text-align: left; font-family: monospace; margin: 0.5rem 0; }}
.shape-circle {{
    float: left; border-radius: 50%; background: {shape};
    shape-outside: circle(50%); margin: 0 1.25rem 1rem 0;
}}
.page-break {{ page-break-before: always; border: 0; border-top: 1px dashed #ccc; margin: 2rem 0; }}"#,
        bg = rgb_hex(theme.page_bg),
        fg = rgb_hex(theme.text_color),
        acc = rgb_hex(theme.accent_color),
        card = rgb_hex(theme.card_bg),
        shape = rgb_hex(theme.shape_color),
    )
}

fn blocks_to_html_body(blocks: &[Block], monsters: &HashMap<String, Monster>, forced_dir: Option<&str>) -> String {
    let mut body = String::new();
    let mut active_list: Option<bool> = None;
    let close_list = |active: &mut Option<bool>, out: &mut String| {
        if let Some(ordered) = active.take() {
            out.push_str(if ordered { "</ol>\n" } else { "</ul>\n" });
        }
    };
    
    for b in blocks {
        match b {
            Block::ListItem { ordered, spans, .. } => {
                if active_list != Some(*ordered) {
                    close_list(&mut active_list, &mut body);
                    body.push_str(if *ordered { "<ol>\n" } else { "<ul>\n" });
                    active_list = Some(*ordered);
                }
                let dir_attr = if detect_rtl(spans, forced_dir) { " dir=\"rtl\"" } else { " dir=\"ltr\"" };
                body.push_str(&format!("  <li{dir_attr}>{}</li>\n", spans_to_html(spans)));
            }
            _ => {
                close_list(&mut active_list, &mut body);
                match b {
                    Block::Heading { level, spans } => {
                        let tag = format!("h{}", (*level).clamp(1, 5));
                        let dir_attr = if detect_rtl(spans, forced_dir) { " dir=\"rtl\"" } else { " dir=\"ltr\"" };
                        body.push_str(&format!("<{tag}{dir_attr}>{}</{tag}>\n", spans_to_html(spans)));
                    }
                    Block::Paragraph(spans) => {
                        let dir_attr = if detect_rtl(spans, forced_dir) { " dir=\"rtl\"" } else { " dir=\"ltr\"" };
                        body.push_str(&format!("<p{dir_attr}>{}</p>\n", spans_to_html(spans)));
                    }
                    Block::Circle { r, .. } => {
                        let d = (r * 2.0) as u32;
                        body.push_str(&format!("<div class=\"shape-circle\" style=\"width:{d}px;height:{d}px;\"></div>\n"));
                    }
                    Block::PageBreak => body.push_str("<hr class=\"page-break\" />\n"),
                    Block::StatBlock { id } => {
                        if let Some(m) = monsters.get(id) {
                            body.push_str(&format!(
                                "<section class=\"stat-block\">\n<h3>{}</h3>\n<p><em>{}</em></p>\n<p class=\"stat-meta\">AC: {} | HP: {}</p>\n<p class=\"stat-nums\">{}</p>\n<p>{}</p>\n</section>\n",
                                esc_xml(&m.name), esc_xml(&m.kind), m.ac, m.hp, esc_xml(&m.stats), esc_xml(&m.action)
                            ));
                        }
                    }
                    Block::ListItem { .. } => {}
                }
            }
        }
    }
    close_list(&mut active_list, &mut body);
    body
}

fn export_html(doc: &LoadedDoc, out_path: &Path) -> Result<(), String> {
    let rtl = doc_is_rtl(doc);
    let css = build_theme_css(&doc.theme, rtl);
    let body = blocks_to_html_body(&doc.blocks, &doc.monsters, doc.theme.dir.as_deref());
    let lang = if rtl { "ar" } else { "en" };
    let dir = if rtl { "rtl" } else { "ltr" };
    let html = format!(
        "<!DOCTYPE html>\n<html lang=\"{lang}\" dir=\"{dir}\">\n<head>\n<meta charset=\"utf-8\" />\n<title>{}</title>\n<style>\n{css}</style>\n</head>\n<body>\n<main class=\"book-page\">\n{body}</main>\n</body>\n</html>\n",
        esc_xml(&doc.title)
    );
    fs::write(out_path, html).map_err(|e| format!("فشل كتابة HTML: {e}"))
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
                current_title = plain_text(spans);
                current_blocks.push(b.clone());
            }
            Block::Heading { level: 1, spans } => {
                current_title = plain_text(spans);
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
    let file = File::create(&tmp).map_err(|e| format!("فشل إنشاء EPUB: {e}"))?;
    let mut zip = ZipWriter::new(file);
    let stored = SimpleFileOptions::default().compression_method(CompressionMethod::Stored);
    let deflated = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
    
    zip.start_file("mimetype", stored).map_err(|e| e.to_string())?;
    zip.write_all(b"application/epub+zip").map_err(|e| e.to_string())?;
    zip.start_file("META-INF/container.xml", deflated).map_err(|e| e.to_string())?;
    zip.write_all(br#"<?xml version="1.0" encoding="UTF-8"?>
<container version="1.0" xmlns="urn:oasis:names:tc:opendocument:xmlns:container">
  <rootfiles>
    <rootfile full-path="OEBPS/content.opf" media-type="application/oebps-package+xml"/>
  </rootfiles>
</container>"#).map_err(|e| e.to_string())?;
    
    zip.start_file("OEBPS/style.css", deflated).map_err(|e| e.to_string())?;
    zip.write_all(build_theme_css(&doc.theme, rtl).as_bytes()).map_err(|e| e.to_string())?;
    
    let mut manifest_items = String::new();
    let mut spine_items = String::new();
    let mut nav_links = String::new();
    
    for (i, (title, cblocks)) in chapters.iter().enumerate() {
        let fname = format!("chapter_{}.xhtml", i + 1);
        let id = format!("ch{}", i + 1);
        let body = blocks_to_html_body(cblocks, &doc.monsters, doc.theme.dir.as_deref());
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
    fs::rename(&tmp, out_path).map_err(|e| format!("فشل حفظ EPUB: {e}"))?;
    Ok(())
}

// ==========================================
// 8. التشغيل والمراقبة (Compile + Watch)
// ==========================================
fn default_output_path(input: &Path, format: OutputFormat) -> PathBuf {
    let ext = match format {
        OutputFormat::Pdf => "pdf",
        OutputFormat::Html => "html",
        OutputFormat::Epub => "epub",
        OutputFormat::Png => "png",
    };
    input.with_extension(ext)
}

fn compile_once(
    input: &Path,
    format: OutputFormat,
    output: Option<&Path>,
    font_system: &mut FontSystem,
    swash_cache: &mut SwashCache,
    pdf_font_cache: &mut HashMap<fontdb::ID, PdfFont>,
) -> Result<(Vec<PathBuf>, PathBuf, u128), String> {
    let t0 = Instant::now();
    let doc = load_document(input)?;
    let out_path = output.map(PathBuf::from).unwrap_or_else(|| default_output_path(input, format));
    
    match format {
        OutputFormat::Pdf => {
            let pages = layout_pages(&doc, font_system);
            export_pdf(&doc, &pages, &out_path, font_system, pdf_font_cache)?;
        }
        OutputFormat::Png => {
            let pages = layout_pages(&doc, font_system);
            export_pngs(&doc, &pages, &out_path, font_system, swash_cache)?;
        }
        OutputFormat::Html => export_html(&doc, &out_path)?,
        OutputFormat::Epub => export_epub(&doc, &out_path)?,
    }
    Ok((doc.watched_files, out_path, t0.elapsed().as_millis()))
}

fn file_stamp(path: &Path) -> Option<(SystemTime, u64)> {
    let meta = fs::metadata(path).ok()?;
    let mtime = meta.modified().ok()?;
    Some((mtime, meta.len()))
}

fn main() {
    let cli = Cli::parse();
    let mut font_system = FontSystem::new();
    
    if Path::new("fonts").exists() {
        font_system.db_mut().load_fonts_dir("fonts");
    }
    
    let mut swash_cache = SwashCache::new();
    let mut pdf_font_cache: HashMap<fontdb::ID, PdfFont> = HashMap::new();
    
    match cli.command {
        Commands::Compile { input, format, output } => {
            match compile_once(&input, format, output.as_deref(), &mut font_system, &mut swash_cache, &mut pdf_font_cache) {
                Ok((_, out, ms)) => println!("✅ تم البناء خلال {ms}ms -> {}", out.display()),
                Err(e) => {
                    eprintln!("❌ {e}");
                    std::process::exit(1);
                }
            }
        }
        Commands::Watch { input, format, output } => {
            let mut watched = vec![fs::canonicalize(&input).unwrap_or_else(|_| input.clone())];
            match compile_once(&input, format, output.as_deref(), &mut font_system, &mut swash_cache, &mut pdf_font_cache) {
                Ok((files, out, ms)) => {
                    watched = files;
                    println!("✅ تم البناء الأول خلال {ms}ms -> {}", out.display());
                }
                Err(e) => eprintln!("⚠️ {e}"),
            }
            let mut last_stamps: Vec<Option<(SystemTime, u64)>> = watched.iter().map(|p| file_stamp(p)).collect();
            println!("👀 جاري مراقبة {} ملفاً... Ctrl+C للإيقاف", watched.len());
            
            loop {
                thread::sleep(Duration::from_millis(150));
                let current_stamps: Vec<Option<(SystemTime, u64)>> = watched.iter().map(|p| file_stamp(p)).collect();
                if current_stamps.iter().any(|s| s.is_none()) { continue; }
                
                if current_stamps != last_stamps {
                    thread::sleep(Duration::from_millis(40));
                    match compile_once(&input, format, output.as_deref(), &mut font_system, &mut swash_cache, &mut pdf_font_cache) {
                        Ok((files, out, ms)) => {
                            watched = files;
                            last_stamps = watched.iter().map(|p| file_stamp(p)).collect();
                            println!("🔄 تم التحديث خلال {ms}ms -> {}", out.display());
                        }
                        Err(e) => {
                            last_stamps = current_stamps;
                            eprintln!("⚠️ {e}");
                        }
                    }
                }
            }
        }
    }
}
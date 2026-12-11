//! Reuse a prefix of the previous successful layout in a long-lived watch session.
//! Parsing and rendering still run in full. The session's font database must stay
//! unchanged; restarting watch is required after adding or changing fonts.

use std::collections::HashMap;
use cosmic_text::FontSystem;
use crate::parser::{Block, LoadedDoc, Monster};
use crate::theme::Theme;
use super::DrawCmd;
#[cfg(test)]
use super::layout_pages;
use super::flow::layout_pages_bounded;
use super::flow::{FlowCheckpoint, PageFlow};

struct CachedLayout {
    title: String,
    page_limit: usize,
    column_rtl: bool,
    theme: Theme,
    monsters: HashMap<String, Monster>,
    blocks: Vec<Block>,
    pages: Vec<Vec<DrawCmd>>,
    checkpoints: Vec<FlowCheckpoint>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct ReuseStats {
    pub(crate) reused_blocks: usize,
    pub(crate) total_blocks: usize,
    pub(crate) reused_pages: usize,
}

/// Keep only the last successful layout. No disk cache or global state.
/// Exact structural equality, not a hash, determines reuse.
#[derive(Default)]
pub(crate) struct LayoutCache {
    previous: Option<CachedLayout>,
}

impl LayoutCache {
    pub(crate) fn update(
        &mut self, doc: &LoadedDoc, fonts: &mut FontSystem,
    ) -> Result<(&[Vec<DrawCmd>], ReuseStats), String> {
        self.update_bounded(doc, fonts, usize::MAX)
    }

    pub(crate) fn update_bounded(&mut self, doc: &LoadedDoc, fonts: &mut FontSystem, limit: usize)
        -> Result<(&[Vec<DrawCmd>], ReuseStats), String> {
        doc.theme.validate()?;
        let column_rtl = crate::parser::document_is_rtl(doc);

        // A later edit can change an earlier forward reference. Do not reuse
        // prefix checkpoints for reference-bearing documents until dependency
        // tracking can prove the resolved page map unchanged.
        if crate::parser::validate_references(&doc.blocks)? || crate::parser::has_toc(&doc.blocks) || doc.blocks.iter().any(|block| matches!(block, Block::Image { .. } | Block::FullBleed { .. } | Block::Float(crate::parser::FloatSpec { image: Some(_), .. }))) {
            let pages = layout_pages_bounded(doc, fonts, limit)?;
            let stats = ReuseStats { total_blocks: doc.blocks.len(), ..ReuseStats::default() };
            self.previous = Some(CachedLayout {
                title: doc.title.clone(), page_limit: limit,
                column_rtl,
                theme: doc.theme.clone(),
                monsters: doc.monsters.clone(),
                blocks: doc.blocks.clone(),
                pages,
                checkpoints: Vec::new(),
            });
            return Ok((&self.previous.as_ref().expect("stored above").pages, stats));
        }

        // All theme/data changes conservatively invalidate every checkpoint.
        // A stable font database is maintained by the calling watch process.
        let reusable = self.previous.as_ref().filter(|previous| {
            previous.page_limit == limit && previous.title == doc.title && previous.theme == doc.theme && previous.monsters == doc.monsters
                && previous.column_rtl == column_rtl
        });
        let common = reusable.map_or(0, |previous| {
            previous.blocks.iter().zip(&doc.blocks)
                .take_while(|(old, new)| old == new).count()
        });

        if reusable.is_some_and(|previous| {
            common == doc.blocks.len() && common == previous.blocks.len()
        }) {
            let previous = self.previous.as_ref().expect("checked above");
            return Ok((&previous.pages, ReuseStats {
                reused_blocks: common,
                total_blocks: common,
                reused_pages: previous.pages.len(),
            }));
        }

        let mut flow = PageFlow::for_document(doc, fonts);
        flow.page_limit = limit;
        let mut checkpoints = Vec::new();
        let mut stats = ReuseStats {
            total_blocks: doc.blocks.len(),
            ..ReuseStats::default()
        };
        if let Some(previous) = reusable {
            // Fall back to the nearest safe earlier block boundary when a
            // changed block is inside a float or a partially laid out page.
            if let Some(checkpoint) = previous.checkpoints.iter().rev()
                .find(|checkpoint| checkpoint.blocks <= common).copied()
            {
                flow.restore(&previous.pages, checkpoint);
                stats.reused_blocks = checkpoint.blocks;
                stats.reused_pages = checkpoint.finished_pages;
                checkpoints.extend(previous.checkpoints.iter()
                    .take_while(|entry| entry.blocks <= checkpoint.blocks).copied());
            }
        }
        if checkpoints.is_empty() {
            checkpoints.push(flow.checkpoint(0).expect("empty flow is a safe checkpoint"));
        }

        for (index, block) in doc.blocks.iter().enumerate().skip(stats.reused_blocks) {
            flow.push_block(block, &doc.monsters)?;
            if let Some(checkpoint) = flow.checkpoint(index + 1) {
                checkpoints.push(checkpoint);
            }
        }

        // Commit only after successful layout. Failed edits retain the old
        // valid checkpoint set so the next corrected edit can still reuse it.
        self.previous = Some(CachedLayout {
                title: doc.title.clone(), page_limit: limit,
                column_rtl,
            theme: doc.theme.clone(),
            monsters: doc.monsters.clone(),
            blocks: doc.blocks.clone(),
            pages: flow.finish()?,
            checkpoints,
        });
        Ok((&self.previous.as_ref().expect("stored above").pages, stats))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parser::RichSpan;

    fn paragraph(text: impl Into<String>) -> Block {
        Block::Paragraph(vec![RichSpan::plain(text)])
    }

    fn document(blocks: Vec<Block>) -> LoadedDoc {
        LoadedDoc {
            title: "Incremental test".into(),
            publication: Default::default(),
            theme: Theme::default(),
            monsters: HashMap::new(),
            blocks,
            watched_files: Vec::new(),
        }
    }

    fn assert_parity(
        cache: &mut LayoutCache, doc: &LoadedDoc, fonts: &mut FontSystem,
    ) -> ReuseStats {
        let expected = layout_pages(doc, fonts).unwrap();
        let (actual, stats) = cache.update(doc, fonts).unwrap();
        assert_eq!(actual, expected.as_slice());
        stats
    }

    #[test]
    fn primitive_override_change_invalidates_reused_layout(){
        let mut doc=document(vec![paragraph("Original layout"),Block::PageBreak,paragraph("Tail")]);
        let mut fonts=FontSystem::new();
        let mut cache=LayoutCache::default();
        assert_parity(&mut cache,&doc,&mut fonts);
        assert_eq!(assert_parity(&mut cache,&doc,&mut fonts).reused_blocks,3);
        doc.theme.primitives=toml::from_str("[paragraph]\nfont_size=15\nline_height=24\n").unwrap();
        assert_eq!(assert_parity(&mut cache,&doc,&mut fonts).reused_blocks,0);
    }

    #[test]
    fn styled_component_geometry_and_nested_edits_match_full_layout() {
        use crate::parser::{FrameSpec,ObjectStyle,VectorSpec,VectorPath,PathCommand};
        let vector=Block::Vector(VectorSpec{width:40.0,height:24.0,alt:"Emblem".into(),paths:vec![
            VectorPath{commands:vec![PathCommand::Move(2.0,2.0),PathCommand::Line(38.0,2.0),PathCommand::Line(20.0,22.0),PathCommand::Close],
                fill:Some([120,20,30]),stroke:None,stroke_width:0.0,opacity:1.0}
        ]});
        let frame=Block::Frame(FrameSpec{style:ObjectStyle{fill:Some([230,220,210]),..ObjectStyle::default()},
            columns:2,children:vec![paragraph("Old card"),vector]});
        let mut doc=document(vec![paragraph("Prefix"),Block::PageBreak,frame,paragraph("Tail")]);
        let mut fonts=FontSystem::new();
        let mut cache=LayoutCache::default();
        assert_eq!(assert_parity(&mut cache,&doc,&mut fonts).reused_blocks,0);
        assert_eq!(assert_parity(&mut cache,&doc,&mut fonts).reused_blocks,4);
        if let Block::Frame(frame)=&mut doc.blocks[2] {
            frame.style.padding=15.0;
            frame.children[0]=paragraph("Updated card in Arabic العربية");
        }
        assert_eq!(assert_parity(&mut cache,&doc,&mut fonts).reused_blocks,2);
    }

    #[test]
    fn unchanged_and_tail_edits_reuse_exact_prefix() {
        let mut fonts = FontSystem::new();
        let mut cache = LayoutCache::default();
        let mut doc = document(vec![
            paragraph("First page with Arabic العربية and English."),
            Block::PageBreak,
            paragraph("Second page"),
            paragraph("Old tail"),
        ]);
        assert_eq!(assert_parity(&mut cache, &doc, &mut fonts).reused_blocks, 0);
        let same = assert_parity(&mut cache, &doc, &mut fonts);
        assert_eq!(same.reused_blocks, 4);
        assert_eq!(same.reused_pages, 2);
        doc.blocks[3] = paragraph("New tail with نص عربي");
        let stats = assert_parity(&mut cache, &doc, &mut fonts);
        assert_eq!(stats.reused_blocks, 3);
        assert_eq!(stats.reused_pages, 1);
    }

    #[test]
    fn insert_delete_and_first_block_edit_match_full_layout() {
        let mut fonts = FontSystem::new();
        let mut cache = LayoutCache::default();
        let mut doc = document((0..80).map(|i| {
            paragraph(format!("Paragraph {i}. English and العربية."))
        }).collect());
        assert_parity(&mut cache, &doc, &mut fonts);
        doc.blocks.insert(50, paragraph("Inserted paragraph"));
        assert_eq!(assert_parity(&mut cache, &doc, &mut fonts).reused_blocks, 50);
        doc.blocks.remove(50);
        assert_eq!(assert_parity(&mut cache, &doc, &mut fonts).reused_blocks, 50);
        doc.blocks.truncate(30);
        assert_eq!(assert_parity(&mut cache, &doc, &mut fonts).reused_blocks, 30);
        doc.blocks[0] = paragraph("Changed at the beginning");
        assert_eq!(assert_parity(&mut cache, &doc, &mut fonts).reused_blocks, 0);
        doc.blocks.clear();
        assert_parity(&mut cache, &doc, &mut fonts);
    }

    #[test]
    fn float_forces_reflow_from_safe_checkpoint() {
        let mut fonts = FontSystem::new();
        let mut cache = LayoutCache::default();
        let mut doc = document(vec![
            paragraph("Before the float"),
            Block::Circle { cx: 170.0, cy: 140.0, r: 50.0, pad: 10.0 },
            paragraph("A paragraph wrapping around the circle."),
            paragraph("Old text by the circle"),
            Block::PageBreak,
            paragraph("Old final page"),
        ]);
        assert_parity(&mut cache, &doc, &mut fonts);
        doc.blocks[3] = paragraph("New text around the obstacle");
        assert_eq!(assert_parity(&mut cache, &doc, &mut fonts).reused_blocks, 1);
        doc.blocks[5] = paragraph("New final page");
        assert_eq!(assert_parity(&mut cache, &doc, &mut fonts).reused_blocks, 5);
    }

    #[test]
    fn theme_and_data_changes_invalidate_all_checkpoints() {
        let mut fonts = FontSystem::new();
        let mut cache = LayoutCache::default();
        let mut doc = document(vec![paragraph("Introduction"), Block::StatBlock { id: "dragon".into() }]);
        doc.monsters.insert("dragon".into(), Monster {
            name: "Dragon".into(), kind: "Monster".into(), ac: 10, hp: 30,
            stats: "STR 12".into(), action: "Breathe fire".into(),
        });
        assert_parity(&mut cache, &doc, &mut fonts);
        doc.theme.margin += 5.0;
        assert_eq!(assert_parity(&mut cache, &doc, &mut fonts).reused_blocks, 0);
        doc.monsters.get_mut("dragon").unwrap().hp += 20;
        assert_eq!(assert_parity(&mut cache, &doc, &mut fonts).reused_blocks, 0);
        doc.theme.dir = Some("rtl".into());
        assert_eq!(assert_parity(&mut cache, &doc, &mut fonts).reused_blocks, 0);
    }

    #[test]
    fn failed_layout_preserves_previous_good_cache() {
        let mut fonts = FontSystem::new();
        let mut cache = LayoutCache::default();
        let mut doc = document(vec![paragraph("Keep this"), paragraph("Original")]);
        assert_parity(&mut cache, &doc, &mut fonts);
        doc.blocks[1] = Block::Image {
            path: "unsupported.png".into(), alt: "Image".into(), width: None, caption: None,
        };
        assert!(cache.update(&doc, &mut fonts).is_err());
        doc.blocks[1] = paragraph("Recovered");
        assert_eq!(assert_parity(&mut cache, &doc, &mut fonts).reused_blocks, 1);
    }

    #[test]
    fn numbered_pages_stay_correct_after_incremental_edits() {
        let mut fonts = FontSystem::new();
        let mut cache = LayoutCache::default();
        let mut doc = document(vec![
            paragraph("First page"),
            Block::PageBreak,
            paragraph("Second page"),
            Block::PageBreak,
            paragraph("Third page"),
        ]);
        doc.theme.page_numbers = true;
        doc.theme.page_number_start = 7;
        assert_parity(&mut cache, &doc, &mut fonts);
        doc.blocks[4] = paragraph("Updated third page");
        let stats = assert_parity(&mut cache, &doc, &mut fonts);
        assert_eq!(stats.reused_blocks, 4);
        assert_eq!(stats.reused_pages, 2);
        doc.blocks.insert(4, paragraph("Inserted page"));
        doc.blocks.insert(5, Block::PageBreak);
        assert_parity(&mut cache, &doc, &mut fonts);

        let (pages, _) = cache.update(&doc, &mut fonts).unwrap();
        assert_eq!(pages.len(), 4);
        for (index, page) in pages.iter().enumerate() {
            let footer: Vec<_> = page.iter().filter_map(|cmd| {
                match cmd {
                    DrawCmd::RichLine { spans, y, .. } if *y > doc.theme.page_dimensions().1 - doc.theme.margin => Some(spans),
                    _ => None,
                }
            }).collect();
            assert_eq!(footer.len(), 1, "exactly one page footer");
            assert_eq!(footer[0][0].text, (7 + index).to_string());
        }

        doc.theme.page_number_start = 21;
        assert_eq!(assert_parity(&mut cache, &doc, &mut fonts).reused_blocks, 0);
        doc.theme.page_numbers = false;
        assert_eq!(assert_parity(&mut cache, &doc, &mut fonts).reused_blocks, 0);
    }

    #[test]
    fn forward_references_force_safe_full_layout_after_edits() {
        let mut fonts = FontSystem::new();
        let mut cache = LayoutCache::default();
        let mut doc = document(vec![
            paragraph(r"See page \ref{target}."),
            Block::PageBreak,
            Block::Heading { level: 2, spans: vec![RichSpan::plain("Target")], anchor: Some("target".into()) },
        ]);
        assert_parity(&mut cache, &doc, &mut fonts);
        doc.blocks.insert(2, paragraph("Inserted page"));
        doc.blocks.insert(3, Block::PageBreak);
        assert_eq!(assert_parity(&mut cache, &doc, &mut fonts).reused_blocks, 0);
        let (pages, _) = cache.update(&doc, &mut fonts).unwrap();
        assert!(pages[0].iter().any(|cmd| matches!(cmd, DrawCmd::RichLine { spans, .. }
            if crate::parser::plain_text(spans) == "See page 3.")));
    }

    #[test]
    fn changed_title_invalidates_running_header_checkpoints() {
        let mut fonts = FontSystem::new();
        let mut cache = LayoutCache::default();
        let mut doc = document(vec![paragraph("Page one"), Block::PageBreak, paragraph("Page two")]);
        doc.theme.page_header = Some("{title}".into());
        assert_parity(&mut cache, &doc, &mut fonts);
        doc.blocks[2] = paragraph("Revised last paragraph");
        assert_eq!(assert_parity(&mut cache, &doc, &mut fonts).reused_blocks, 2);
        doc.title = "New running title".into();
        assert_eq!(assert_parity(&mut cache, &doc, &mut fonts).reused_blocks, 0);
    }

    #[test]
    fn column_checkpoints_preserve_flow_and_invalidate_direction() {
        let mut fonts = FontSystem::new();
        let mut cache = LayoutCache::default();
        let mut doc = document((0..80).map(|i| paragraph(format!("Paragraph {i}"))).collect());
        doc.theme.columns = 2;
        doc.theme.page_numbers = true;
        assert_parity(&mut cache, &doc, &mut fonts);
        doc.blocks[60] = paragraph("Updated paragraph");
        assert_eq!(assert_parity(&mut cache, &doc, &mut fonts).reused_blocks, 60);
        doc.theme.dir = Some("rtl".into());
        assert_eq!(assert_parity(&mut cache, &doc, &mut fonts).reused_blocks, 0);
    }

    #[test]
    fn margin_note_checkpoint_preserves_nonoverlap_after_edit() {
        use crate::parser::{FloatSide, SideNoteSpec};
        let mut fonts = FontSystem::new();
        let mut cache = LayoutCache::default();
        let note = |text| Block::SideNote(SideNoteSpec { side: FloatSide::End, spans: vec![RichSpan::plain(text)] });
        let mut doc = document(vec![note("First"), note("Second"), paragraph("Body")]);
        doc.theme.margin = 96.0;
        assert_parity(&mut cache, &doc, &mut fonts);
        doc.blocks[1] = note("Revised");
        assert_eq!(assert_parity(&mut cache, &doc, &mut fonts).reused_blocks, 1);
    }

    #[test]
    #[ignore = "informational release benchmark; run explicitly"]
    fn benchmark_tail_edit() {
        use std::time::Instant;
        let mut fonts = FontSystem::new();
        let mut cache = LayoutCache::default();
        let mut doc = document((0..240).map(|i| {
            paragraph(format!("Section {i}. {}", "The reader studies a manuscript in an old library. يقرأ الباحث المخطوطات العربية والإنجليزية. ".repeat(5)))
        }).collect());
        assert_parity(&mut cache, &doc, &mut fonts);
        let mut full = Vec::new();
        let mut incremental = Vec::new();
        for i in 0..5 {
            let last = doc.blocks.len() - 1;
            doc.blocks[last] = paragraph(format!("Updated final paragraph {i}: العربية English 123."));
            let start = Instant::now();
            let expected = layout_pages(&doc, &mut fonts).unwrap();
            full.push(start.elapsed().as_secs_f64() * 1000.0);
            let start = Instant::now();
            let (actual, stats) = cache.update(&doc, &mut fonts).unwrap();
            incremental.push(start.elapsed().as_secs_f64() * 1000.0);
            assert_eq!(actual, expected.as_slice());
            assert_eq!(stats.reused_blocks, last);
            println!("tail edit {i}: reused_blocks={}/{} reused_pages={}", stats.reused_blocks, stats.total_blocks, stats.reused_pages);
        }
        full.sort_by(f64::total_cmp);
        incremental.sort_by(f64::total_cmp);
        println!("incremental-layout full_median_ms={:.3} incremental_median_ms={:.3} speedup={:.2}x",
            full[2], incremental[2], full[2] / incremental[2]);
    }
}

//! A PDF of a whole document.
use std::collections::HashMap;
use std::panic::{self, AssertUnwindSafe};

use typst_layout::PagedDocument;
use typst_pdf::PdfOptions;

use super::compile::describe;
use super::world::RenderWorld;
use crate::doc::Block;
use crate::typeset::{Layout, Typesetter};

/// The syntax theme's path in the compiler's world.
const THEME: &str = "/stet-render/syntax.tmTheme";

/// A PDF and the size of each of its pages, pt.
pub struct Made {
    pub bytes: Vec<u8>,
    pub pages: Vec<(f64, f64)>,
}

/// The PDF of `blocks`, set by `t` (made from `Layout::settings`) on the
/// pages of `layout`: its bytes, or the first thing Typst said against it.
/// Every block is in it, and a diagram is drawn for `t`'s colours and width.
pub fn make(
    blocks: &[Block],
    t: &Typesetter,
    layout: &Layout,
    title: &str,
) -> Result<Made, String> {
    let mut rows = t.rows(blocks);
    let mut files: HashMap<String, Vec<u8>> = t.prepare(&mut rows);
    files.extend(t.style().files.clone());
    files.insert(THEME.to_string(), t.tm_theme().into_bytes());
    let source = t.document(&rows, layout, title, THEME);
    let made = panic::catch_unwind(AssertUnwindSafe(|| {
        let mut world = RenderWorld::new();
        // every font: the document's characters may ask for the system's
        world.configure(
            &files,
            true,
            Some(&t.style().dir()),
            t.style().fonts.as_ref(),
        );
        world.set_main(source);
        let document = typst::compile::<PagedDocument>(&world)
            .output
            .map_err(|e| e.first().map_or("compilation failed".to_string(), describe))?;
        let pages = document
            .pages()
            .iter()
            .map(|p| (p.frame.width().to_pt(), p.frame.height().to_pt()))
            .collect();
        let bytes = typst_pdf::pdf(&document, &PdfOptions::default()).map_err(|e| {
            e.first()
                .map_or("the PDF could not be written".to_string(), describe)
        })?;
        Ok(Made { bytes, pages })
    }));
    typst::comemo::evict(0);
    made.unwrap_or_else(|_| Err("the Typst compiler panicked".into()))
}

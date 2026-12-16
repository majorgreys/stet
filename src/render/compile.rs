//! Runs a request: typesets the pages as one document, rasterises them in
//! parallel and writes the PNGs.

use std::fs;
use std::ops::Range;
use std::panic::{self, AssertUnwindSafe};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc;
use std::thread;

use tiny_skia::PixmapRef;
use typst::diag::{SourceDiagnostic, SourceResult, Warned};
use typst::syntax::DiagSpan;
use typst::utils::Scalar;
use typst_layout::{Page, PagedDocument};
use typst_render::RenderOptions;

use super::world::RenderWorld;
use super::{Job, Rendered};

/// Requests a memoised result (a decoded image, a highlighted code block)
/// survives without being used. Pages are requested once and then live on as
/// PNG, so a long memory would mostly hold what is never asked for again.
const CACHE_AGE: usize = 4;

/// Points per logical pixel (CSS: 96 px per inch, 72 pt per inch).
const PT_PER_PX: f64 = 0.75;

/// The receiver of the results is gone.
pub struct Gone;

/// Typesets `pages` (key, source) of `job` as one document and answers through
/// `send`: one `Page` or `Error` per page, in order. The world must be
/// configured for the job.
///
/// `cancelled` is asked after typesetting and before each page is rasterised;
/// once it says yes, no further page is started, and the pages that were not
/// are not answered.
pub fn run(
    world: &mut RenderWorld,
    job: &Job,
    pages: &[(String, String)],
    cancelled: &(dyn Fn() -> bool + Sync),
    send: &mut dyn FnMut(Rendered) -> Result<(), Gone>,
) -> Result<(), Gone> {
    let generation = job.generation;
    let sources: Vec<&str> = pages.iter().map(|(_, typ)| typ.as_str()).collect();
    let compiled =
        panic::catch_unwind(AssertUnwindSafe(|| compile(world, &job.preamble, &sources)));
    let Ok(Compiled { document, outcomes }) = compiled else {
        // Whatever the compiler memoised on the way to the panic is suspect.
        typst::comemo::evict(0);
        return send(Rendered::Error {
            generation,
            key: None,
            message: "the Typst compiler panicked".into(),
        });
    };
    if cancelled() {
        drop(document);
        typst::comemo::evict(CACHE_AGE);
        return Ok(());
    }

    // Each slot is a page awaiting its image, or the error that kept it out of
    // the document.
    let error = |slot: usize, message: String| Rendered::Error {
        generation,
        key: Some(pages[slot].0.clone()),
        message,
    };
    let mut todo = Vec::new();
    let mut slots: Vec<Option<Rendered>> = Vec::with_capacity(pages.len());
    for outcome in outcomes {
        match outcome {
            Ok(nr) => {
                let doc = document.as_ref().expect("a typeset page has a document");
                todo.push((slots.len(), &doc.pages()[nr]));
                slots.push(None);
            }
            Err(failed) => slots.push(Some(error(slots.len(), failed.message))),
        }
    }

    // Rasterising and PNG encoding dominate, and pages are independent.
    let options = RenderOptions {
        pixel_per_pt: Scalar::new(job.scale / PT_PER_PX),
        render_bleed: false,
    };
    let workers = thread::available_parallelism()
        .map_or(1, |n| n.get())
        .min(todo.len());
    let next = AtomicUsize::new(0);
    let mut sent = 0;
    let mut result = Ok(());
    thread::scope(|scope| {
        let (tx, rx) = mpsc::channel();
        for _ in 0..workers {
            let (tx, todo, next, options) = (tx.clone(), &todo, &next, &options);
            scope.spawn(move || {
                while !cancelled()
                    && let Some((slot, page)) = todo.get(next.fetch_add(1, Ordering::Relaxed))
                {
                    let key = &pages[*slot].0;
                    let reply = panic::catch_unwind(AssertUnwindSafe(|| {
                        write_page(page, key, &job.dir, options, job.split_h)
                    }))
                    .unwrap_or_else(|_| Err("the rasteriser panicked".into()));
                    if tx.send((*slot, reply)).is_err() {
                        break;
                    }
                }
            });
        }
        drop(tx);

        // Replies go out in request order, each as soon as all before it are done.
        let mut flush = |slots: &mut Vec<Option<Rendered>>| {
            while result.is_ok() && sent < slots.len() {
                let Some(reply) = slots[sent].take() else {
                    break;
                };
                result = send(reply);
                sent += 1;
            }
        };
        flush(&mut slots);
        for (slot, reply) in rx {
            slots[slot] = Some(match reply {
                Ok(Written { w, h, pieces }) => Rendered::Page {
                    generation,
                    key: pages[slot].0.clone(),
                    w,
                    h,
                    pieces,
                },
                Err(message) => error(slot, message),
            });
            flush(&mut slots);
        }
    });

    drop(document);
    typst::comemo::evict(CACHE_AGE);
    result
}

/// Rejects jobs that could not be answered sensibly.
pub fn check(job: &Job) -> Result<(), String> {
    if !(job.scale.is_finite() && job.scale > 0.0 && job.scale <= 16.0) {
        return Err(format!("scale {} is out of range", job.scale));
    }
    if !job.dir.is_dir() {
        return Err(format!("{} is not a directory", job.dir.display()));
    }
    // Keys become file names.
    let plain = |key: &str| {
        !key.is_empty()
            && key
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
    };
    match job.pages.iter().find(|(key, _)| !plain(key)) {
        Some((key, _)) => Err(format!("key {key:?} is not a plain name")),
        None => Ok(()),
    }
}

/// Why a page is not in the document.
#[derive(Clone)]
pub struct Failed {
    pub message: String,
    /// The (file, line) of the error's span and of its trace's, in order, less those
    /// in the main file.
    pub at: Vec<(String, usize)>,
}

impl Failed {
    fn of(world: &RenderWorld, diagnostic: &SourceDiagnostic) -> Failed {
        Failed {
            message: describe(diagnostic),
            at: spans(diagnostic)
                .filter_map(|span| world.place(span))
                .collect(),
        }
    }

    fn said(message: String) -> Failed {
        Failed {
            message,
            at: Vec::new(),
        }
    }
}

/// A diagnostic's own span, then those of the calls leading to it, nearest first.
fn spans(diagnostic: &SourceDiagnostic) -> impl Iterator<Item = DiagSpan> + '_ {
    std::iter::once(diagnostic.span).chain(diagnostic.trace.iter().map(|point| point.span.into()))
}

pub struct Compiled {
    /// `None` when no page could be typeset.
    pub document: Option<PagedDocument>,
    /// Per requested page: its index in `document`, or why it is not in it.
    pub outcomes: Vec<Result<usize, Failed>>,
}

/// Typesets the preamble with no page after it: the document it makes, or its first error.
pub fn preamble(world: &mut RenderWorld, preamble: &str) -> Result<PagedDocument, Failed> {
    world.set_main(preamble.to_string());
    let output = typeset(world);
    output.map_err(|diagnostics| first(world, &diagnostics))
}

/// Compiles the world's main file, and leaves the fonts its warnings say are
/// missing with the world.
fn typeset(world: &mut RenderWorld) -> SourceResult<PagedDocument> {
    let Warned { output, warnings } = typst::compile::<PagedDocument>(world);
    world.note_warnings(&warnings);
    output
}

fn first(world: &RenderWorld, diagnostics: &[SourceDiagnostic]) -> Failed {
    match diagnostics.first() {
        Some(diagnostic) => Failed::of(world, diagnostic),
        None => Failed::said("compilation failed".into()),
    }
}

/// One page after the preamble: does it typeset, as exactly one page?
fn alone(world: &mut RenderWorld, preamble: &str, page: &str) -> Result<(), Failed> {
    world.set_main(format!("{preamble}\n{page}\n"));
    match typeset(world) {
        Ok(document) if document.pages().len() == 1 => Ok(()),
        Ok(document) => Err(Failed::said(miscount(1, document.pages().len()))),
        Err(diagnostics) => Err(first(world, &diagnostics)),
    }
}

/// What is said of `sources` pages of source that made `made` pages.
fn miscount(sources: usize, made: usize) -> String {
    if sources == 1 {
        format!("the source of one page made {made} pages; it must make exactly one")
    } else {
        format!("{sources} pages of source made {made} pages; each must make exactly one")
    }
}

/// Typesets the pages as one document. When the compiler reports errors, the
/// pages they point into are left out and the rest is compiled again, so one
/// bad page does not take the others with it.
///
/// A failure that names no page (an error raised when a `context` block or a
/// layout is run has its spans where the function is written, not where it is
/// called; a wrong number of pages has none) is looked for by compiling each
/// live page alone after the preamble: those that fail alone are left out with
/// their own message, and the rest is compiled again. Only when the preamble
/// fails, or every page passes alone and they still fail together, do all fail.
pub fn compile(world: &mut RenderWorld, preamble: &str, pages: &[&str]) -> Compiled {
    let mut outcomes: Vec<Result<usize, Failed>> = (0..pages.len()).map(|_| Ok(0)).collect();
    loop {
        // The main file: the preamble, then one line group per live page.
        let mut text = String::with_capacity(
            preamble.len() + pages.iter().map(|typ| typ.len() + 1).sum::<usize>() + 1,
        );
        text.push_str(preamble);
        text.push('\n');
        let mut ranges: Vec<(usize, Range<usize>)> = Vec::new();
        for (i, typ) in pages.iter().enumerate() {
            if outcomes[i].is_ok() {
                let start = text.len();
                text.push_str(typ);
                ranges.push((i, start..text.len()));
                text.push('\n');
            }
        }
        if ranges.is_empty() {
            return Compiled {
                document: None,
                outcomes,
            };
        }
        world.set_main(text);

        // What failed without naming a page, and whether the preamble may be at fault.
        let (unplaced, maybe_preamble) = match typeset(world) {
            Ok(document) if document.pages().len() == ranges.len() => {
                for (nr, (i, _)) in ranges.iter().enumerate() {
                    outcomes[*i] = Ok(nr);
                }
                return Compiled {
                    document: Some(document),
                    outcomes,
                };
            }
            Ok(document) => {
                let message = miscount(ranges.len(), document.pages().len());
                (Failed::said(message), false)
            }
            Err(diagnostics) => {
                // An error belongs to the page its span, or else the nearest
                // call leading to it, lies in.
                let mut stray = None;
                let mut found = false;
                for diagnostic in &diagnostics {
                    let page = spans(diagnostic)
                        .filter_map(|span| world.main_range(span))
                        .find_map(|at| {
                            ranges
                                .iter()
                                .find(|(_, r)| r.contains(&at.start))
                                .map(|(i, _)| *i)
                        });
                    match page {
                        Some(i) if outcomes[i].is_ok() => {
                            outcomes[i] = Err(Failed::of(world, diagnostic));
                            found = true;
                        }
                        Some(_) => {}
                        None if stray.is_none() => stray = Some(Failed::of(world, diagnostic)),
                        None => {}
                    }
                }
                if found {
                    continue;
                }
                let stray = stray.unwrap_or_else(|| Failed::said("compilation failed".into()));
                (stray, true)
            }
        };

        let mut all = unplaced;
        if ranges.len() > 1 {
            // An error in the preamble is every page's: no need to try each.
            match maybe_preamble.then(|| self::preamble(world, preamble)) {
                Some(Err(failed)) => all = failed,
                _ => {
                    let mut some = false;
                    for (i, _) in &ranges {
                        if let Err(failed) = alone(world, preamble, pages[*i]) {
                            outcomes[*i] = Err(failed);
                            some = true;
                        }
                    }
                    if some {
                        continue;
                    }
                }
            }
        }
        for (i, _) in &ranges {
            outcomes[*i] = Err(all.clone());
        }
    }
}

/// A diagnostic as one line: the message and its hints.
pub(super) fn describe(diagnostic: &SourceDiagnostic) -> String {
    let mut text = diagnostic.message.to_string();
    for hint in &diagnostic.hints {
        text.push_str(" (hint: ");
        text.push_str(&hint.v);
        text.push(')');
    }
    text
}

/// A page on disk: its size in physical pixels and its images, top to bottom.
struct Written {
    w: u32,
    h: u32,
    pieces: Vec<(PathBuf, u32)>,
}

/// Rasterises a page and writes it as `{key}-{n}.png`: one image, or pieces of
/// `split_h` rows when it is taller than that (0: never cut).
fn write_page(
    page: &Page,
    key: &str,
    dir: &Path,
    options: &RenderOptions,
    split_h: u32,
) -> Result<Written, String> {
    let pixmap = typst_render::render(page, options);
    let (w, h) = (pixmap.width(), pixmap.height());
    let step = if split_h > 0 && split_h < h {
        split_h
    } else {
        h
    };
    let count = h.div_ceil(step);
    let stride = w as usize * 4;

    // Piece 0 goes last, and each file appears complete: readers take piece 0
    // as the sign that the whole set is there.
    let mut pieces = Vec::with_capacity(count as usize);
    for n in (0..count).rev() {
        let rows = (n * step)..h.min((n + 1) * step);
        let piece_h = rows.end - rows.start;
        let data = &pixmap.data()[rows.start as usize * stride..rows.end as usize * stride];
        let png = PixmapRef::from_bytes(data, w, piece_h)
            .ok_or("page has no pixels")?
            .encode_png()
            .map_err(|e| format!("PNG encoding failed: {e}"))?;
        let path = dir.join(format!("{key}-{n}.png"));
        let tmp = dir.join(format!(".{key}-{n}.png.tmp"));
        fs::write(&tmp, png)
            .and_then(|()| fs::rename(&tmp, &path))
            .map_err(|e| format!("{}: {e}", path.display()))?;
        pieces.push((path, piece_h));
    }
    pieces.reverse();
    // A leftover from an earlier, finer split would read as part of this set.
    let _ = fs::remove_file(dir.join(format!("{key}-{count}.png")));
    Ok(Written { w, h, pieces })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The worker check: once `cancelled` says yes, no further page is rasterised.
    #[test]
    fn cancel_stops_rasterising_between_pages() {
        use std::collections::HashMap;

        let dir = std::env::temp_dir().join(format!(
            "stet-rs-compile-{}-cancel-between-pages",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let job = Job {
            generation: 1,
            dir: dir.clone(),
            scale: 1.0,
            split_h: 0,
            preamble: "#set page(margin: 0pt)".into(),
            files: HashMap::new(),
            sealed: None,
            system_fonts: false,
            fonts: None,
            pages: (0..30)
                .map(|i| {
                    (
                        format!("p{i}"),
                        format!("#page(width: 40pt, height: 20pt)[{i}]"),
                    )
                })
                .collect(),
        };
        // Call 1 is the check after typesetting; calls 2 and 3 each let a worker
        // take one page; from call 4 on the job is cancelled.
        let calls = AtomicUsize::new(0);
        let cancelled = || calls.fetch_add(1, Ordering::SeqCst) + 1 >= 4;
        let mut got = Vec::new();
        let mut world = RenderWorld::new();
        let sent = run(&mut world, &job, &job.pages, &cancelled, &mut |r| {
            got.push(r);
            Ok(())
        });
        assert!(sent.is_ok());

        let keys: Vec<&str> = got
            .iter()
            .map(|r| match r {
                Rendered::Page { key, .. } => &**key,
                other => panic!("not a page: {other:?}"),
            })
            .collect();
        assert_eq!(keys, ["p0", "p1"]);
        let mut on_disk: Vec<String> = fs::read_dir(&dir)
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        on_disk.sort();
        assert_eq!(on_disk, ["p0-0.png", "p1-0.png"]);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn an_error_in_the_preamble_fails_every_page() {
        let mut world = RenderWorld::new();
        let compiled = compile(&mut world, "#set page(margin: nonsense)", &["#page[x]"; 2]);
        assert!(compiled.document.is_none());
        for outcome in &compiled.outcomes {
            assert!(
                outcome
                    .as_ref()
                    .is_err_and(|f| f.message.contains("nonsense"))
            );
        }
    }
}

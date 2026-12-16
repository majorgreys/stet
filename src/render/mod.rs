//! The render thread: a warm Typst world that typesets jobs of pages, writes
//! each page as PNG (`KEY-N.png`, cut into pieces of `split_h` rows) and
//! reports to the UI thread as `Msg::Rendered`.

mod compile;
pub mod pdf;
mod probe;
mod world;

use std::collections::{HashMap, HashSet};
use std::fs;
use std::io::Read;
use std::panic::{self, AssertUnwindSafe};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;
use std::time::Instant;

use crate::log::log;
use crate::msg::Msg;
use compile::Gone;
pub(crate) use probe::probe_builtin;
pub use probe::{LIMIT, ProbeError, Probed, probe, probe_within};
use world::RenderWorld;

/// Pages of a long job that are typeset ahead of the rest, so that the first
/// screen does not wait for the whole document.
const HEAD: usize = 12;

/// A batch of pages to typeset and rasterise.
pub struct Job {
    /// Echoed in every answer; see [`Renderer::cancel_before`].
    pub generation: u64,
    /// Directory the PNGs are written to, as `{key}-{n}.png`. Created if missing.
    pub dir: PathBuf,
    /// Physical pixels per logical pixel (a logical pixel is 0.75 pt).
    pub scale: f64,
    /// Pages taller than this many physical pixels are cut into pieces of this
    /// height (the last one shorter). 0: never cut.
    pub split_h: u32,
    /// Typst source placed before the pages: set and show rules, helpers.
    pub preamble: String,
    /// In-memory files by absolute path, shadowing the file system: the syntax
    /// theme, diagrams. Other absolute paths (images) are read from disk.
    pub files: HashMap<String, Vec<u8>>,
    /// The style's folder: a file under it that is not in `files` is not read from
    /// disk but is an error of the page that asks for it, so that a page never shows
    /// a file the style's hash does not cover. `None`: nothing is refused.
    pub sealed: Option<String>,
    /// Make the system fonts available as fallbacks. They are scanned on the
    /// first job that asks for them.
    pub system_fonts: bool,
    /// A folder of fonts, scanned for every font under it, and its stamp
    /// (`style::font_stamp`). Its fonts come before the system's and the embedded
    /// ones. The folder is scanned again, and so are the system's fonts when they
    /// are next asked for, when the folder or the stamp is not the last job's.
    pub fonts: Option<(PathBuf, String)>,
    /// The pages, as (key, Typst source). Each source must make exactly one
    /// page; the key names its files.
    pub pages: Vec<(String, String)>,
}

/// What the render thread reports. Lengths are physical pixels.
#[derive(Clone, Debug, PartialEq)]
pub enum Rendered {
    /// A page is on disk. `pieces` are its images top to bottom, each with its
    /// height; the heights add up to `h`.
    Page {
        generation: u64,
        key: String,
        w: u32,
        h: u32,
        pieces: Vec<(PathBuf, u32)>,
    },
    /// A page that failed (`key` set), or a job that could not be run.
    Error {
        generation: u64,
        key: Option<String>,
        message: String,
    },
    /// The job is over, cancelled or not: sent once per job, after everything
    /// else of it. `ms` is the wall time it took.
    Done { generation: u64, ms: f64 },
}

/// The handle of the render thread. The thread ends when this is dropped, or
/// when the receiver of its messages is.
pub struct Renderer {
    jobs: Sender<Job>,
    /// Jobs of a generation below this are not wanted any more.
    wanted: Arc<AtomicU64>,
}

impl Renderer {
    /// Starts the render thread; it reports on `tx`.
    pub fn spawn(tx: Sender<Msg>) -> Renderer {
        let (jobs, queue) = mpsc::channel();
        let wanted = Arc::new(AtomicU64::new(0));
        let theirs = wanted.clone();
        thread::Builder::new()
            .name("stet-render".into())
            .spawn(move || serve(queue, &theirs, &tx))
            .expect("the render thread starts");
        Renderer { jobs, wanted }
    }

    /// Queues a job. Every page gets one `Page` or `Error`, in order, unless
    /// the job is cancelled; then comes one `Done`.
    pub fn submit(&self, job: Job) {
        // The thread only ends early when nobody listens to it any more.
        let _ = self.jobs.send(job);
    }

    /// Gives up the jobs of generations below `generation`, queued or running.
    /// A running job stops before its next request or its next page's image;
    /// the request being typeset is typeset to the end, as one document.
    pub fn cancel_before(&self, generation: u64) {
        self.wanted.fetch_max(generation, Ordering::Relaxed);
    }
}

/// The render thread: runs the jobs in the order they were queued.
fn serve(queue: Receiver<Job>, wanted: &AtomicU64, tx: &Sender<Msg>) {
    let mut world = RenderWorld::new();
    // The families already said to be missing: each is logged once a run.
    let mut missing = HashSet::new();
    for job in queue {
        let start = Instant::now();
        let generation = job.generation;
        let cancelled = || generation < wanted.load(Ordering::Relaxed);
        let mut send = |r: Rendered| tx.send(Msg::Rendered(r)).map_err(|_| Gone);
        let sent = if cancelled() {
            Ok(())
        } else {
            // A panic must not end the thread unseen: the UI would wait for a
            // `Done` that never comes, for this job and every later one.
            panic::catch_unwind(AssertUnwindSafe(|| {
                run(&mut world, &job, &cancelled, &mut send)
            }))
            .unwrap_or_else(|_| {
                // Whatever was memoised on the way to the panic is suspect.
                typst::comemo::evict(0);
                send(Rendered::Error {
                    generation,
                    key: None,
                    message: "the render thread panicked".into(),
                })
            })
        };
        for family in world.take_unknown_fonts() {
            if missing.insert(family.clone()) {
                log(&format!("font not found: {family}"));
            }
        }
        let ms = (start.elapsed().as_secs_f64() * 100_000.0).round() / 100.0;
        if sent.is_err() || send(Rendered::Done { generation, ms }).is_err() {
            return;
        }
    }
}

/// Runs one job: a long one as two requests, its head first.
fn run(
    world: &mut RenderWorld,
    job: &Job,
    cancelled: &(dyn Fn() -> bool + Sync),
    send: &mut dyn FnMut(Rendered) -> Result<(), Gone>,
) -> Result<(), Gone> {
    let _ = fs::create_dir_all(&job.dir);
    if let Err(message) = compile::check(job) {
        return send(Rendered::Error {
            generation: job.generation,
            key: None,
            message,
        });
    }
    world.configure(
        &job.files,
        job.system_fonts,
        job.sealed.as_deref(),
        job.fonts.as_ref(),
    );
    let head = if job.pages.len() > 2 * HEAD {
        HEAD
    } else {
        job.pages.len()
    };
    let (first, rest) = job.pages.split_at(head);
    for pages in [first, rest] {
        if pages.is_empty() || cancelled() {
            continue;
        }
        compile::run(world, job, pages, cancelled, send)?;
    }
    Ok(())
}

/// The images already in `dir` for a key, top to bottom, each with its height
/// in physical pixels: `KEY-0.png`, `KEY-1.png`, … up to the first that is
/// missing. `None` when there is none, or one of them is no PNG.
pub fn cached(dir: &Path, key: &str) -> Option<Vec<(PathBuf, u32)>> {
    let mut pieces = Vec::new();
    for n in 0.. {
        let path = dir.join(format!("{key}-{n}.png"));
        let Ok(mut file) = fs::File::open(&path) else {
            break;
        };
        // The height is in the IHDR chunk, which comes first.
        let mut head = [0u8; 24];
        file.read_exact(&mut head).ok()?;
        if &head[..8] != b"\x89PNG\r\n\x1a\n" || &head[12..16] != b"IHDR" {
            return None;
        }
        let h = u32::from_be_bytes([head[20], head[21], head[22], head[23]]);
        pieces.push((path, h));
    }
    (!pieces.is_empty()).then_some(pieces)
}

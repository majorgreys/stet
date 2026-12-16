//! Tries a style before it is used: typesets a preamble and some pages in a world of
//! its own, off the caller's thread, and says what came of it and which files it read.

use std::collections::HashMap;
use std::panic::{self, AssertUnwindSafe};
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use typst::foundations::Label;
use typst::introspection::{Introspector, MetadataElem};
use typst::utils::PicoStr;

use super::compile::{self, Failed};
use super::world::RenderWorld;

/// How long a probe is waited for.
pub const LIMIT: Duration = Duration::from_secs(2);

/// The probes that ran out of time and are still running.
static LEFT: AtomicUsize = AtomicUsize::new(0);
/// With this many left behind, no other is started.
const MOST_LEFT: usize = 2;

pub struct Probed {
    /// The value of the `metadata` labelled `<stet>` in `main`, if there is one.
    pub value: Option<serde_json::Value>,
    /// How many of `pages` typeset; the others failed, each alone.
    pub drawn: usize,
    /// Every path read that was not in `files`: the style's file and its imports.
    pub loaded: Vec<(String, Vec<u8>)>,
    /// The families Typst found no font for, as it names them (in lower case),
    /// each once.
    pub unknown_fonts: Vec<String>,
}

#[derive(Debug)]
pub struct ProbeError {
    /// The (file, line) of the first error's span and of its trace's, in order, less those in main.
    pub at: Vec<(String, usize)>,
    pub message: String,
}

impl ProbeError {
    fn said(message: &str) -> ProbeError {
        ProbeError {
            at: Vec::new(),
            message: message.to_string(),
        }
    }
}

impl From<Failed> for ProbeError {
    fn from(failed: Failed) -> ProbeError {
        ProbeError {
            at: failed.at,
            message: failed.message,
        }
    }
}

/// Compiles `preamble` and `pages` as the render thread does (one document, a failing
/// page left out and the rest compiled again), with the embedded fonts and, before
/// them, those under the folder `fonts`, in a world of its own, on a thread named `stet-style`, and waits `LIMIT` (2 s) for it.
/// Err: the preamble fails; or there are pages and none typesets (the first error);
/// or the compiler panicked (`the Typst compiler panicked`); or the time ran out (`took too long`).
///
/// A probe that ran out of time runs on to its end, unheard. While two of them are
/// still running, a new one fails at once with `took too long`.
pub fn probe(
    preamble: &str,
    pages: &[String],
    files: &HashMap<String, Vec<u8>>,
    fonts: Option<&Path>,
) -> Result<Probed, ProbeError> {
    probe_within(LIMIT, preamble, pages, files, fonts)
}

/// `probe` with another limit, for the tests.
pub fn probe_within(
    limit: Duration,
    preamble: &str,
    pages: &[String],
    files: &HashMap<String, Vec<u8>>,
    fonts: Option<&Path>,
) -> Result<Probed, ProbeError> {
    if LEFT.load(Ordering::SeqCst) >= MOST_LEFT {
        return Err(ProbeError::said("took too long"));
    }
    run(Some(limit), preamble, pages, files, fonts)
}

/// `probe` for a style that is stet's own: it is waited for to its end, whatever
/// the machine is busy with and whatever other probes were left behind, since
/// there is nothing to fall back to from a built-in.
pub(crate) fn probe_builtin(
    preamble: &str,
    pages: &[String],
    files: &HashMap<String, Vec<u8>>,
    fonts: Option<&Path>,
) -> Result<Probed, ProbeError> {
    run(None, preamble, pages, files, fonts)
}

/// Where a probe is, for its thread and the one that waits for it.
enum State {
    Running,
    /// The answer is in the channel.
    Done,
    /// Nobody waits any more.
    Left,
}

fn run(
    limit: Option<Duration>,
    preamble: &str,
    pages: &[String],
    files: &HashMap<String, Vec<u8>>,
    fonts: Option<&Path>,
) -> Result<Probed, ProbeError> {
    let state = Arc::new(Mutex::new(State::Running));
    let (tx, rx) = mpsc::channel();
    let theirs = state.clone();
    let (preamble, pages, files) = (preamble.to_string(), pages.to_vec(), files.clone());
    let fonts = fonts.map(Path::to_path_buf);
    let spawned = thread::Builder::new()
        .name("stet-style".into())
        .spawn(move || {
            let result = panic::catch_unwind(AssertUnwindSafe(|| {
                typeset(&preamble, &pages, &files, fonts.as_deref())
            }))
            .unwrap_or_else(|_| {
                // Whatever the compiler memoised on the way to the panic is suspect.
                typst::comemo::evict(0);
                Err(ProbeError::said("the Typst compiler panicked"))
            });
            let mut state = theirs.lock().unwrap_or_else(|e| e.into_inner());
            if matches!(*state, State::Left) {
                LEFT.fetch_sub(1, Ordering::SeqCst);
            } else {
                *state = State::Done;
                let _ = tx.send(result);
            }
        });
    if spawned.is_err() {
        return Err(ProbeError::said("the style's thread did not start"));
    }
    let Some(limit) = limit else {
        return rx
            .recv()
            .unwrap_or_else(|_| Err(ProbeError::said("the Typst compiler panicked")));
    };
    match rx.recv_timeout(limit) {
        Ok(result) => result,
        Err(RecvTimeoutError::Disconnected) => Err(ProbeError::said("the Typst compiler panicked")),
        Err(RecvTimeoutError::Timeout) => {
            let mut state = state.lock().unwrap_or_else(|e| e.into_inner());
            if matches!(*state, State::Done) {
                // it answered between the wait's end and here
                return rx
                    .try_recv()
                    .unwrap_or_else(|_| Err(ProbeError::said("took too long")));
            }
            *state = State::Left;
            LEFT.fetch_add(1, Ordering::SeqCst);
            Err(ProbeError::said("took too long"))
        }
    }
}

/// The probe itself, on its thread.
fn typeset(
    preamble: &str,
    pages: &[String],
    files: &HashMap<String, Vec<u8>>,
    fonts: Option<&Path>,
) -> Result<Probed, ProbeError> {
    let mut world = RenderWorld::recording();
    // The world is new, so the folder is scanned whatever its stamp.
    let fonts = fonts.map(|folder| (folder.to_path_buf(), String::new()));
    world.configure(files, false, None, fonts.as_ref());
    let document = compile::preamble(&mut world, preamble)?;
    let value = Label::new(PicoStr::intern("stet"))
        .and_then(|label| document.introspector().query_label(label).ok())
        .and_then(|content| content.to_packed::<MetadataElem>())
        .and_then(|metadata| serde_json::to_value(&metadata.value).ok());
    drop(document);
    let mut drawn = 0;
    if !pages.is_empty() {
        let sources: Vec<&str> = pages.iter().map(String::as_str).collect();
        let compiled = compile::compile(&mut world, preamble, &sources);
        drawn = compiled.outcomes.iter().filter(|o| o.is_ok()).count();
        if drawn == 0 {
            let first = compiled.outcomes.into_iter().find_map(Result::err);
            return Err(first.map_or_else(|| ProbeError::said("no page was typeset"), Into::into));
        }
    }
    Ok(Probed {
        value,
        drawn,
        loaded: world.loaded(),
        unknown_fonts: world.take_unknown_fonts(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn files() -> HashMap<String, Vec<u8>> {
        HashMap::new()
    }

    #[test]
    fn a_probe_out_of_time_took_too_long() {
        let Err(e) = probe_within(Duration::ZERO, "", &[], &files(), None) else {
            panic!("it was waited for")
        };
        assert_eq!(e.message, "took too long");
    }

    #[test]
    fn a_preamble_that_fails_is_an_error() {
        let Err(e) = probe("#panic(\"x\")", &[], &files(), None) else {
            panic!("it passed")
        };
        assert!(e.message.contains('x'), "{}", e.message);
    }

    #[test]
    fn a_page_that_fails_is_not_counted() {
        let pages = ["#page[a]".to_string(), "#page(panic(\"b\"))".to_string()];
        let probed = probe("", &pages, &files(), None).unwrap();
        assert_eq!(probed.drawn, 1);
        // and when none typesets, the first error is the probe's
        let Err(e) = probe("", &pages[1..], &files(), None) else {
            panic!("it passed")
        };
        assert!(e.message.contains('b'), "{}", e.message);
    }

    #[test]
    fn the_value_labelled_stet_is_read() {
        let probed = probe("#metadata((a: \"x\", n: 2)) <stet>", &[], &files(), None).unwrap();
        assert_eq!(probed.value, Some(serde_json::json!({"a": "x", "n": 2})));
        assert!(probe("", &[], &files(), None).unwrap().value.is_none());
    }

    #[test]
    fn a_family_nobody_has_is_told() {
        let probed = probe("#text(font: \"No Such Face\")[x]", &[], &files(), None).unwrap();
        assert_eq!(probed.unknown_fonts, ["no such face"]);
        // in a page as in the preamble, and once however often it is asked for
        let page = "#page[#text(font: \"No Such Face\")[x] #text(font: \"No Such Face\")[y]]";
        let probed = probe("", &[page.to_string()], &files(), None).unwrap();
        assert_eq!(probed.unknown_fonts, ["no such face"]);
        let known = probe("#text(font: \"Libertinus Serif\")[x]", &[], &files(), None).unwrap();
        assert!(known.unknown_fonts.is_empty());
    }

    #[test]
    fn stets_own_fonts_need_no_folder_and_no_system() {
        let page =
            "#page[#text(font: \"Literata\")[x *b* _i_] #text(font: \"ETBembo\")[x *b* _i_]]";
        let probed = probe("", &[page.to_string()], &files(), None).unwrap();
        assert!(
            probed.unknown_fonts.is_empty(),
            "{:?}",
            probed.unknown_fonts
        );
    }

    /// A font in the folder is found; without the folder it is not, since a probe
    /// has no system fonts.
    #[cfg(target_os = "macos")]
    #[test]
    fn a_font_in_the_folder_is_known() {
        let dir = std::env::temp_dir().join(format!("stet-probe-fonts-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::copy(
            "/System/Library/Fonts/Supplemental/Arial.ttf",
            dir.join("Arial.ttf"),
        )
        .expect("this Mac has Arial.ttf");
        let arial = "#text(font: \"Arial\")[x]";
        let probed = probe(arial, &[], &files(), Some(&dir)).unwrap();
        assert!(
            probed.unknown_fonts.is_empty(),
            "{:?}",
            probed.unknown_fonts
        );
        let probed = probe(arial, &[], &files(), None).unwrap();
        assert_eq!(probed.unknown_fonts, ["arial"]);
        std::fs::remove_dir_all(dir).unwrap();
    }

    /// What is read from disk is told with its bytes, what was served from memory is
    /// not, and an error is placed in the file it is in, not in main.
    #[test]
    fn the_files_read_and_the_place_of_an_error_are_told() {
        let dir = std::env::temp_dir().join(format!("stet-probe-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let (lib, mem) = (dir.join("lib.typ"), dir.join("mem.typ"));
        std::fs::write(&lib, "#let a = 1\n").unwrap();
        let mut files = files();
        files.insert(mem.to_str().unwrap().to_string(), b"#let b = 2\n".to_vec());
        let import = |file: &std::path::Path| format!("#import {:?}: *\n", file.to_str().unwrap());
        let preamble = import(&lib) + &import(&mem);
        let probed = probe(&preamble, &[], &files, None).unwrap();
        assert_eq!(
            probed.loaded,
            [(lib.to_str().unwrap().to_string(), b"#let a = 1\n".to_vec())]
        );

        std::fs::write(&lib, "#let a = 1\n\n#let c = (\n").unwrap();
        let Err(e) = probe(&preamble, &[], &files, None) else {
            panic!("it passed")
        };
        assert_eq!(e.at, [(lib.to_str().unwrap().to_string(), 3)]);
        std::fs::remove_dir_all(dir).unwrap();
    }
}

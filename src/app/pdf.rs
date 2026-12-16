//! The document as a PDF, opened on the device that shows the pane.
use std::fs;
use std::path::{Path, PathBuf};
use std::thread;

use super::App;
use crate::doc::Block;
use crate::msg::Msg;
use crate::page::Device;
use crate::render::pdf;
use crate::rex::Rex;
use crate::typeset::{Layout, Paper, Settings, Typesetter, hash16};

const MAKING: &str = "making pdf…";
const OPENED: &str = "pdf opened";

impl App {
    /// `p`, or the phone's `pdf` button: the whole document is made a PDF
    /// for the device that shows the pane and opened there. Made on a thread
    /// of its own, which says how it went with `Msg::Pdf`; one at a time.
    pub(super) fn pdf(&mut self) {
        self.say(MAKING);
        let Some(tx) = self.tx.clone() else {
            return;
        };
        if std::mem::replace(&mut self.pdf_making, true) {
            return;
        }
        let device = self.view.device();
        // before the terminal has said its cells, the page as it would be set
        let pane = self.typesetter.as_ref().map_or_else(
            || Settings::for_device(800, 0, 2.0, device),
            |t| *t.settings(),
        );
        let layout = match device {
            Device::Mac => Layout::print(Paper::from_env()),
            Device::Phone => {
                let (cell_w, cell_h) = self.cell.unwrap_or((25, 55));
                let px = |cells: u16, cell: u16| f64::from(cells) * f64::from(cell) / pane.scale;
                Layout::phone(px(self.size.0, cell_w), px(self.page_lines(), cell_h))
            }
        };
        let t = layout.typesetter(&pane, self.style.clone());
        let (blocks, rex, file) = (self.blocks.clone(), self.review.rex(), self.file.clone());
        let path = path_of(&self.dir, &file);
        thread::spawn(move || {
            let made = deliver(&blocks, &t, &layout, &file, &path, rex.as_ref());
            let _ = tx.send(Msg::Pdf(made));
        });
    }

    /// The thread that made the PDF is done.
    pub(super) fn pdf_done(&mut self, made: Result<(), String>) {
        self.pdf_making = false;
        match made {
            Ok(()) => self.say(OPENED),
            Err(why) => self.say(&format!("pdf: {why}")),
        }
    }
}

/// Where the PDF of `file` is written: under the cache, in a folder of the
/// document's own, so that the file has the document's name.
fn path_of(cache: &Path, file: &Path) -> PathBuf {
    let stem = file
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("document");
    cache
        .join("pdf")
        .join(hash16(&[&file.to_string_lossy()]))
        .join(format!("{stem}.pdf"))
}

/// The PDF's title: the document's, or its file's name.
fn title_of(blocks: &[Block], file: &Path) -> String {
    blocks
        .iter()
        .find_map(|b| match b {
            Block::Title { text } => Some(text.clone()),
            _ => None,
        })
        .or_else(|| file.file_name().map(|n| n.to_string_lossy().into_owned()))
        .unwrap_or_default()
}

/// Makes the PDF, writes it to `path` and has `rex open` it.
fn deliver(
    blocks: &[Block],
    t: &Typesetter,
    layout: &Layout,
    file: &Path,
    path: &Path,
    rex: &dyn Rex,
) -> Result<(), String> {
    let made = pdf::make(blocks, t, layout, &title_of(blocks, file))?;
    let write = || {
        fs::create_dir_all(path.parent().unwrap_or(Path::new(".")))?;
        fs::write(path, &made.bytes)
    };
    write().map_err(|e| format!("{}: {e}", path.display()))?;
    let (code, _, err) = rex.run(&["open", &path.to_string_lossy()]);
    match code {
        0 => Ok(()),
        _ => Err(crate::review::one_line(match err.trim() {
            "" => "rex open failed",
            said => said,
        })),
    }
}

#[cfg(test)]
mod tests {
    use super::super::testing::*;
    use super::*;
    use std::io;
    use std::sync::Arc;
    use std::sync::mpsc::Receiver;
    use std::time::Duration;

    /// Handles what the other threads say until the PDF's thread has.
    fn until_pdf(app: &mut App, rx: &Receiver<Msg>) {
        loop {
            let msg = rx
                .recv_timeout(Duration::from_secs(60))
                .expect("the PDF's thread answers");
            let done = matches!(msg, Msg::Pdf(_));
            app.handle(msg, &mut io::sink());
            if done {
                return;
            }
        }
    }

    fn opens(fake: &Fake) -> Vec<Vec<String>> {
        fake.calls()
            .into_iter()
            .filter(|c| c[0] == "open")
            .collect()
    }

    const DOC: &str = "# A plan\n\n## One\n\nText with a margin.\n";

    #[test]
    fn p_makes_a_print_pdf_named_after_the_document_and_opens_it() {
        let (mut app, rx, fake) = shown_to(DOC, 30, &["mac"], None, None);
        app.sized((10, 20), &mut io::sink());
        assert!(!key(&mut app, KeyCode::Char('p')));
        assert_eq!(app.status, MAKING);
        // the pane is in use meanwhile
        assert!(!key(&mut app, KeyCode::Char('j')));
        until_pdf(&mut app, &rx);
        assert_eq!(app.status, OPENED);
        let opens = opens(&fake);
        assert_eq!(opens.len(), 1);
        let path = PathBuf::from(&opens[0][1]);
        assert_eq!(path.file_name().unwrap(), "plan.pdf");
        assert!(path.starts_with(&app.dir));
        let bytes = fs::read(&path).unwrap();
        assert!(bytes.starts_with(b"%PDF-"));
        // again, once it is done
        key(&mut app, KeyCode::Char('p'));
        until_pdf(&mut app, &rx);
        assert_eq!(self::opens(&fake).len(), 2);
    }

    #[test]
    fn a_second_p_meanwhile_starts_nothing() {
        let (mut app, rx, fake) = shown_to(DOC, 30, &["mac"], None, None);
        key(&mut app, KeyCode::Char('p'));
        app.unsay();
        key(&mut app, KeyCode::Char('p'));
        assert_eq!(app.status, MAKING);
        until_pdf(&mut app, &rx);
        // no second answer comes
        assert!(
            !std::iter::from_fn(|| rx.recv_timeout(Duration::from_millis(300)).ok())
                .any(|m| matches!(m, Msg::Pdf(_)))
        );
        assert_eq!(opens(&fake).len(), 1);
    }

    #[test]
    fn what_rex_complains_of_is_said() {
        let (mut app, rx, _) = shown_to(DOC, 30, &["mac"], None, None);
        let fake = Arc::new(Fake {
            no_open: Some("no client\nis connected".into()),
            ..Fake::default()
        });
        app.review = crate::review::Review::new(&app.file, None, fake.clone()).unfocused();
        key(&mut app, KeyCode::Char('p'));
        until_pdf(&mut app, &rx);
        assert_eq!(app.status, "pdf: no client / is connected");
        // and the next one is made
        key(&mut app, KeyCode::Char('p'));
        until_pdf(&mut app, &rx);
        assert_eq!(opens(&fake).len(), 2);
    }

    #[test]
    fn the_phones_button_makes_the_pane_as_pages() {
        let (mut app, rx, fake) = on_phone(DOC, None);
        // the sixth button, in the pane's last columns
        tap_at(&mut app, 40, 35);
        assert_eq!(app.status, MAKING);
        until_pdf(&mut app, &rx);
        let opens = opens(&fake);
        assert_eq!(opens.len(), 1, "{:?}", fake.calls());
        let text = fs::read(&opens[0][1]).unwrap();
        assert!(text.starts_with(b"%PDF-"));
    }

    #[test]
    fn the_title_is_the_documents_or_the_files_name() {
        let blocks = crate::doc::parse(DOC, Path::new("."));
        assert_eq!(title_of(&blocks, Path::new("/x/plan.md")), "A plan");
        assert_eq!(title_of(&[], Path::new("/x/plan.md")), "plan.md");
    }
}

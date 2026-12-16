//! The rows of the page: read from the file, typeset, and given their
//! images as the render thread makes them.
use std::collections::{HashMap, HashSet};
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::Instant;

use super::App;
use crate::doc::{self, Block};
use crate::images::row_key;
use crate::log::log;
use crate::render::{Job, Rendered, cached};
use crate::typeset::{Row, RowData, Settings, Typesetter};
use crate::view::{RowView, View};
use crate::watch::changed_ids;

/// Where the syntax theme is served from: memory only.
const THEME: &str = "/stet-render/syntax.tmTheme";

/// Identical blocks have one id; the nth of them after the first is `ID-n`,
/// so every row has an id of its own.
pub fn unique_ids(ids: Vec<String>) -> Vec<String> {
    let mut seen: HashMap<String, usize> = HashMap::new();
    ids.into_iter()
        .map(|id| {
            let n = seen.entry(id.clone()).or_insert(0);
            *n += 1;
            if *n == 1 {
                id
            } else {
                format!("{id}-{}", *n - 1)
            }
        })
        .collect()
}

/// The blocks of the document at `path`, or why it cannot be read: it is not
/// there, or is not text (a file caught half-written can end inside a
/// character).
pub fn load(path: &Path) -> Result<Vec<Block>, String> {
    let src = fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    // Pictures are named from where the file is.
    let base = fs::canonicalize(path)
        .ok()
        .and_then(|p| p.parent().map(Path::to_path_buf))
        .unwrap_or_else(|| PathBuf::from("."));
    Ok(doc::parse(&src, &base))
}

/// Does the text have a character the built-in fonts may lack? Then the system
/// fonts are scanned, which is slow (`BUILT_IN_COVERAGE` in `doc.ts`).
fn needs_system_fonts(text: &str) -> bool {
    !text.chars().all(|c| {
        matches!(u32::from(c),
            0x0000..=0x024F | 0x0370..=0x03FF | 0x0400..=0x04FF | 0x1E00..=0x1EFF
            | 0x2000..=0x206F | 0x2070..=0x209F | 0x20A0..=0x20BF | 0x2100..=0x214F
            | 0x2190..=0x21FF | 0x2200..=0x22FF | 0x2500..=0x257F | 0x25A0..=0x25FF
            | 0xFB00..=0xFB06)
    })
}

/// What a row reads as until its images are there.
fn stand_in(data: &RowData) -> String {
    match data {
        RowData::Block(b) => doc::block_text(b),
        RowData::NotesHeading => "Notes".to_string(),
        RowData::Note(n) => format!("{} {}", doc::sup(n.n), doc::note_text(n)),
    }
}

/// What kind of row it is, as the TypeScript's rows say it.
fn kind(row: &Row) -> &'static str {
    if row.lead {
        return "abstract";
    }
    match &row.data {
        RowData::Block(Block::Title { .. }) => "title",
        RowData::Block(Block::Subtitle { .. }) => "subtitle",
        RowData::Block(Block::Heading { .. }) => "heading",
        RowData::Block(Block::Flow { .. }) => "flow",
        RowData::Block(Block::Figure { .. }) => "figure",
        RowData::Block(Block::Error { .. }) => "error",
        RowData::Block(Block::Epigraph { .. }) => "epigraph",
        RowData::Block(Block::Rule) => "rule",
        RowData::NotesHeading => "notes",
        RowData::Note(_) => "note",
    }
}

impl App {
    // ---- rows ----

    /// The document's rows, keyed for `t`'s page, with the images the cache
    /// has. Without a typesetter (no cell size yet) they are text only. The
    /// view keeps the reading position.
    pub(super) fn build(&mut self, t: Option<&Typesetter>) {
        let plain;
        let rows_of = match t {
            Some(t) => t,
            None => {
                plain = Typesetter::new(Settings::from_env(800, 0, 1.0), self.style.clone());
                &plain
            }
        };
        let mut rows = rows_of.rows(&self.blocks);
        // The id is of the block as written; the key is of its picture as drawn,
        // which follows the page's width and colours.
        let ids = unique_ids(rows.iter().map(|r| rows_of.id(r)).collect());
        self.files = t.map(|t| t.prepare(&mut rows)).unwrap_or_default();
        let views = rows
            .iter()
            .zip(ids)
            .map(|(row, id)| {
                let key = t.map(|t| t.key(row)).unwrap_or_default();
                let pieces = t.and_then(|_| cached(&self.dir, &key));
                RowView {
                    noted: self.noted.contains(&id),
                    changed: self.changed.contains(&id),
                    id,
                    key,
                    kind: kind(row).to_string(),
                    heading: String::new(),
                    text: stand_in(&row.data),
                    pieces: pieces.unwrap_or_default(),
                }
            })
            .collect();
        self.rows = rows;
        self.view.set_rows(views);
    }

    // ---- the file ----

    /// The file has changed, as the watch saw at `seen`: its blocks are read
    /// again, those the cache has no images of are typeset, and those that
    /// are new are marked. A file that cannot be read (deleted, or caught
    /// half-written) leaves the page and its marks as they are.
    pub(super) fn reload(&mut self, seen: Instant, out: &mut dyn Write) {
        // Nothing where there was a document is a file caught truncated,
        // its writer not yet having written.
        let blocks = load(&self.file)
            .ok()
            .filter(|blocks| !blocks.is_empty() || self.view.rows().is_empty());
        let Some(blocks) = blocks else {
            let name = self.file.file_name().unwrap_or(self.file.as_os_str());
            return self.say(&format!("could not read {}", name.to_string_lossy()));
        };
        let ids =
            |view: &View| -> Vec<String> { view.rows().iter().map(|r| r.id.clone()).collect() };
        // What the marks are against: the document shown, or the whole one
        // before it if this one may be its half.
        let half = self.whole.is_some();
        let old = self.whole.take().unwrap_or_else(|| ids(&self.view));
        self.blocks = blocks;
        match self.typesetter.as_ref().map(|t| *t.settings()) {
            Some(settings) => {
                self.typeset(settings, out);
                self.timed_from(seen);
            }
            // No cell size yet: the rows are text, and typeset when it comes.
            None => self.build(None),
        }
        // The marks are of this reading of the file: the last one's go.
        let new = ids(&self.view);
        self.changed = changed_ids(&old, &new);
        self.view.set_changed(&self.changed);
        // A document that is the start of the last one (its last block
        // perhaps cut) may be the file caught half-written, which reads well
        // enough: the rest of it, when it comes, is not new. A second
        // reading says it is the document.
        let start = &new[..new.len().saturating_sub(1)];
        if new.len() < old.len() && old.starts_with(start) && !half {
            self.whole = Some(old);
        }
        // nothing new (a block taken out): the status that is showing stays
        match self.changed.len() {
            0 => {}
            1 => self.say("1 block changed"),
            n => self.say(&format!("{n} blocks changed")),
        }
        self.dirty = true;
    }

    // ---- typesetting ----

    /// The generation just typeset is of a change seen at `seen`, of the
    /// document or of the style: `retypeset MS` is from then to its last page.
    pub(super) fn timed_from(&mut self, seen: Instant) {
        if self.pending == 0 {
            // every row was in the cache
            log(&format!("retypeset {}", seen.elapsed().as_millis()));
        } else {
            self.since = Some(seen);
        }
    }

    /// A new generation: the rows at `settings`, and a job for those the
    /// cache has no images of, the closest to the top of the screen first.
    pub(super) fn typeset(&mut self, settings: Settings, out: &mut dyn Write) {
        self.generation += 1;
        self.renderer.cancel_before(self.generation);
        self.pending = 0;
        self.ms = 0.0;
        (self.since, self.last_page) = (None, None);
        self.retried.clear();
        // a new look of the page is a new look of the bar: asked again
        self.bar_asked.clear();
        let t = Typesetter::new(settings, self.style.clone());
        self.build(Some(&t));
        // Images of another page size are of no use any more.
        let views = self.view.rows();
        let keys: HashSet<&str> = views.iter().map(|v| v.key.as_str()).collect();
        self.images
            .retain(&|name| keys.contains(row_key(name)), out);

        let first = self.view.visible().first().map_or(0, |v| v.0);
        let mut todo: Vec<(usize, &RowView)> = views
            .iter()
            .enumerate()
            .filter(|(_, v)| v.pieces.is_empty())
            .collect();
        todo.sort_by_key(|(ix, _)| ix.abs_diff(first));
        let mut queued = HashSet::new();
        let pages: Vec<(String, String)> = todo
            .iter()
            .filter(|(_, v)| queued.insert(v.key.as_str()))
            .map(|(ix, v)| (v.key.clone(), t.page(&self.rows[*ix])))
            .collect();
        let system_fonts = todo.iter().any(|(_, v)| needs_system_fonts(&v.text));
        self.submit(&t, pages, system_fonts);
        self.typesetter = Some(t);
    }

    pub(super) fn submit(
        &mut self,
        t: &Typesetter,
        pages: Vec<(String, String)>,
        system_fonts: bool,
    ) {
        if !pages.is_empty() {
            self.pending += 1;
            self.send(t, pages, system_fonts, false);
        }
    }

    /// Queues a job of `pages`; `bar` for the bar's, which the rows' count
    /// and their `retypeset` line leave out.
    pub(super) fn send(
        &mut self,
        t: &Typesetter,
        pages: Vec<(String, String)>,
        system_fonts: bool,
        bar: bool,
    ) {
        let settings = t.settings();
        let mut files = self.files.clone();
        files.extend(t.style().files.clone());
        files.insert(THEME.to_string(), t.tm_theme().into_bytes());
        self.in_flight.push_back(bar);
        self.renderer.submit(Job {
            generation: self.generation,
            dir: self.dir.clone(),
            scale: settings.scale,
            split_h: settings.split_h,
            preamble: t.preamble(THEME),
            files,
            sealed: Some(t.style().dir()),
            // the document's characters may ask for them, or the style's families
            system_fonts: system_fonts || t.style().system_fonts,
            fonts: t.style().fonts.clone(),
            pages,
        });
    }

    /// An answer of the render thread. Those of an older generation are for
    /// rows that are no more.
    pub(super) fn rendered(&mut self, r: Rendered, out: &mut dyn Write) {
        // the jobs end in the order sent: the end of a bar's is not the rows'
        if matches!(r, Rendered::Done { .. }) && self.in_flight.pop_front() == Some(true) {
            return;
        }
        match r {
            Rendered::Page {
                generation,
                key,
                pieces,
                ..
            } if generation == self.generation && super::bar::is_bar(&key) => {
                let piece = pieces.into_iter().next().map(|(path, _)| path);
                self.bar_rendered(key, piece, None);
            }
            Rendered::Page {
                generation,
                key,
                pieces,
                ..
            } if generation == self.generation => {
                self.last_page = Some(Instant::now());
                self.place(&key, pieces, out);
            }
            Rendered::Error {
                generation,
                key: Some(key),
                message,
            } if generation == self.generation && super::bar::is_bar(&key) => {
                self.bar_rendered(key, None, Some(&message));
            }
            Rendered::Error {
                generation,
                key: Some(key),
                message,
            } if generation == self.generation => self.failed(key, &message),
            Rendered::Error {
                generation,
                key: None,
                message,
            } if generation == self.generation => self.say(&format!("render failed: {message}")),
            Rendered::Done { generation, ms } if generation == self.generation => {
                self.pending = self.pending.saturating_sub(1);
                self.ms += ms;
                if self.pending == 0 {
                    // A change of the file: from when it was seen to its
                    // last page. A new page size: the time its jobs took.
                    let ms = match self.since.take() {
                        Some(since) => {
                            let last = self.last_page.unwrap_or_else(Instant::now);
                            last.duration_since(since).as_millis() as f64
                        }
                        None => self.ms.round(),
                    };
                    log(&format!("retypeset {ms}"));
                    // whatever was not reported but is on disk
                    let late: Vec<_> = self
                        .view
                        .rows()
                        .iter()
                        .filter(|v| v.pieces.is_empty())
                        .filter_map(|v| Some((v.key.clone(), cached(&self.dir, &v.key)?)))
                        .collect();
                    for (key, pieces) in late {
                        self.place(&key, pieces, out);
                    }
                }
                self.dirty = true;
            }
            _ => {}
        }
    }

    /// The rows of `key` have their images, keeping the reading position.
    fn place(&mut self, key: &str, pieces: Vec<(PathBuf, u32)>, out: &mut dyn Write) {
        if pieces.is_empty() {
            return;
        }
        // Images shown under this key are of files that have been rewritten.
        self.images.retain(&|name| row_key(name) != key, out);
        self.view.set_pieces(key, &pieces);
        self.dirty = true;
    }

    /// A block Typst rejects is typeset again as its error message, under the
    /// same key, so the rest of the document still reads
    /// (`typst-blocks.ts`, `viaDaemon`).
    fn failed(&mut self, key: String, message: &str) {
        let row = self
            .view
            .rows()
            .iter()
            .position(|v| v.key == key)
            .map(|ix| self.rows[ix].clone());
        let (Some(row), false) = (row, self.retried.contains(&key)) else {
            return self.say(&format!("render failed: {message}"));
        };
        let Some(t) = self.typesetter.take() else {
            return;
        };
        self.retried.insert(key.clone());
        let message = format!("typst: {message}");
        let system_fonts = needs_system_fonts(&message);
        let row = Row {
            data: RowData::Block(Block::Error { message }),
            // an error is set as an error, wherever it stands
            lead: false,
            // and has no number
            number: Vec::new(),
            ..row
        };
        self.submit(&t, vec![(key, t.page(&row))], system_fonts);
        self.typesetter = Some(t);
    }
}

#[cfg(test)]
mod tests {
    use std::io;
    use std::time::Duration;

    use super::*;
    use crate::app::testing::*;
    use crate::draw;
    use crate::msg::Msg;
    use crate::style::testing::{dirs, put};

    fn row_keys(app: &App) -> Vec<String> {
        app.view.rows().iter().map(|r| r.key.clone()).collect()
    }

    fn style_changed(app: &mut App) {
        assert!(!app.handle(Msg::StyleChanged(Instant::now()), &mut io::sink()));
    }

    /// A style file caught half-written (empty, or cut mid-function) while a pane
    /// shows it: the pages are house's, the bar names the error, and the next whole
    /// save brings the style back without a restart.
    #[test]
    fn a_half_written_style_is_house_until_it_is_whole() {
        let d = dirs("live");
        let whole = "#import \"house.typ\": *\n#let colours = (light: (accent: \"#123456\"), dark: (accent: \"#123456\"))\n";
        put(&d, "mine", whole);
        let mut app = styled(DOC, &d, "mine");
        assert_eq!(app.ink.accent, draw::colour("#123456"));
        let mine = row_keys(&app);
        for half in ["", "#import \"house.typ\": *\n#let colours = (light: (acc"] {
            put(&d, "mine", half);
            style_changed(&mut app);
            assert_eq!(app.style.name, "house", "{half:?}");
            assert!(app.status.starts_with("style mine: "), "{}", app.status);
            assert!(
                row_keys(&app).iter().zip(&mine).all(|(a, b)| a != b),
                "the rows are keyed for house"
            );
        }
        put(&d, "mine", whole);
        style_changed(&mut app);
        assert_eq!(
            (app.style.name.as_str(), app.ink.accent),
            ("mine", draw::colour("#123456"))
        );
        assert_eq!(row_keys(&app), mine);
        // and the bar no longer says what was wrong
        assert_eq!(app.bar(), "");
    }

    #[test]
    fn a_style_file_taken_away_is_house() {
        let d = dirs("gone");
        put(&d, "mine", "#import \"house.typ\": *\n// mine\n");
        let mut app = styled(DOC, &d, "mine");
        let (generation, mine) = (app.generation, row_keys(&app));
        fs::remove_file(d.styles().join("mine.typ")).unwrap();
        style_changed(&mut app);
        assert_eq!(app.style.name, "house");
        assert_eq!(app.status, "no style mine: using house");
        assert!(app.generation > generation && row_keys(&app) != mine);
        // put back, it is the style again, under the keys it had
        put(&d, "mine", "#import \"house.typ\": *\n// mine\n");
        style_changed(&mut app);
        assert_eq!((app.style.name.as_str(), row_keys(&app)), ("mine", mine));
    }

    #[test]
    fn only_a_save_that_changes_the_style_typesets() {
        let d = dirs("same");
        put(&d, "mine", "#import \"house.typ\": *\n");
        let mut app = styled(DOC, &d, "mine");
        let (generation, before) = (app.generation, row_keys(&app));
        style_changed(&mut app);
        assert_eq!(
            (app.generation, row_keys(&app)),
            (generation, before.clone())
        );
        put(&d, "mine", "#import \"house.typ\": *\n// changed\n");
        style_changed(&mut app);
        assert!(app.generation > generation && row_keys(&app) != before);
    }

    #[test]
    fn the_config_file_changes_the_style_unless_a_flag_chose_it() {
        let d = dirs("config");
        // no flag
        let mut app = styled(DOC, &d, "");
        assert_eq!(app.style.name, "house");
        fs::write(d.config_file(), "style = \"tufte\"\n").unwrap();
        style_changed(&mut app);
        assert_eq!(app.style.name, "tufte");
        // --style house
        let mut app = styled(DOC, &d, "house");
        style_changed(&mut app);
        assert_eq!(app.style.name, "house");
    }

    /// A change of style is timed as a change of the document is: from when
    /// the watch saw it to its last page.
    #[test]
    fn a_change_of_style_is_timed_from_when_it_was_seen() {
        let d = dirs("timed");
        put(&d, "mine", "#import \"house.typ\": *\n");
        let mut app = styled(DOC, &d, "mine");
        let seen = Instant::now();
        app.handle(Msg::StyleChanged(seen), &mut io::sink());
        assert_eq!(app.since, None, "nothing was typeset");
        put(&d, "mine", "#import \"house.typ\": *\n// changed\n");
        app.handle(Msg::StyleChanged(seen), &mut io::sink());
        assert!(app.pending > 0);
        assert_eq!(app.since, Some(seen));
    }

    #[test]
    fn the_abstract_row_is_of_its_own_kind() {
        let (app, _rx) = app("# T\n\nabs\n\n## H\n\nbody\n", 20, None);
        let kinds: Vec<&str> = app.view.rows().iter().map(|r| r.kind.as_str()).collect();
        assert_eq!(kinds, ["title", "abstract", "heading", "flow"]);
    }

    #[test]
    fn stale_results_dropped() {
        let (mut app, _rx) = app(DOC, 12, None);
        app.generation = 2;
        let before = app.view.rows().to_vec();
        assert!(before.len() == 4 && before.iter().all(|r| r.pieces.is_empty()));
        // every row here has the key "", so a page let through would show
        let page = |generation| Rendered::Page {
            generation,
            key: String::new(),
            w: 10,
            h: 10,
            pieces: vec![(PathBuf::from("/nowhere/a-0.png"), 10)],
        };
        app.dirty = false;
        // a resize came while its batch was rendering: the page is of the old size
        app.rendered(page(1), &mut io::sink());
        assert_eq!(app.view.rows(), before);
        assert!(!app.dirty);
        // nor do the end of an old job, or its error, count
        app.pending = 1;
        let done = Rendered::Done {
            generation: 1,
            ms: 5.0,
        };
        app.rendered(done, &mut io::sink());
        let error = Rendered::Error {
            generation: 1,
            key: None,
            message: "old".to_string(),
        };
        app.rendered(error, &mut io::sink());
        assert_eq!((app.pending, app.ms, app.status.as_str()), (1, 0.0, ""));
        assert!(!app.dirty);
        // the current generation's page is taken
        app.rendered(page(2), &mut io::sink());
        assert!(app.view.rows().iter().all(|r| r.pieces.len() == 1));
        assert!(app.dirty);
    }

    /// The first 24 bytes of a PNG `h` px tall: all that `cached` reads.
    fn png_head(h: u32) -> Vec<u8> {
        let mut png = b"\x89PNG\r\n\x1a\n\0\0\0\x0dIHDR".to_vec();
        png.extend(16u32.to_be_bytes());
        png.extend(h.to_be_bytes());
        png
    }

    fn file_changed(app: &mut App) {
        assert!(!app.handle(Msg::FileChanged(Instant::now()), &mut io::sink()));
    }

    #[test]
    fn bad_read_keeps_doc() {
        let (mut app, _rx, _, dir) = reviewing(DOC, 12, None);
        let file = dir.join("plan.md");
        let before = app.view.rows().to_vec();
        keys(&mut app, "}}");
        // deleted: there is no plan.md
        assert!(load(&file).is_err());
        file_changed(&mut app);
        assert_eq!(app.view.rows(), before);
        assert_eq!(app.status, "could not read plan.md");
        // half-written: cut in the middle of a character
        app.unsay();
        fs::write(&file, b"# Title\n\nalpha one\n\nBeta tw\xc3").unwrap();
        assert!(load(&file).is_err());
        file_changed(&mut app);
        assert_eq!(app.view.rows(), before);
        assert_eq!(app.status, "could not read plan.md");
        assert_eq!(app.view.selected(), Some(1));
        // truncated, the writer not yet having written: not an empty document
        app.unsay();
        fs::write(&file, "").unwrap();
        assert_eq!(load(&file), Ok(Vec::new()));
        file_changed(&mut app);
        assert_eq!(app.view.rows(), before);
        assert_eq!(app.status, "could not read plan.md");
        assert_eq!(app.view.selected(), Some(1));
        // whole again: read, and what is new in it is marked
        fs::write(&file, "# Title\n\nalpha one\n\nBeta 2\n\ngamma three\n").unwrap();
        file_changed(&mut app);
        let rows = app.view.rows();
        assert_eq!(rows[2].text, "Beta 2");
        let changed: Vec<bool> = rows.iter().map(|r| r.changed).collect();
        assert_eq!(changed, [false, false, true, false]);
        assert_eq!(app.status, "1 block changed");
        assert_eq!(app.view.selected(), Some(1));
        // a new layout keeps the marks
        app.resized((30, 12));
        assert!(app.view.rows()[2].changed);
        // the next reading of the file has its own: nothing new, no marks
        fs::write(&file, "# Title\n\nalpha one\n\nBeta 2\n").unwrap();
        file_changed(&mut app);
        assert_eq!(app.view.rows().len(), 3);
        assert!(app.view.rows().iter().all(|r| !r.changed));
    }

    #[test]
    fn a_half_written_file_does_not_mark_the_rest() {
        let (mut app, _rx, _, dir) = reviewing(DOC, 12, None);
        let file = dir.join("plan.md");
        let changed =
            |app: &App| -> Vec<bool> { app.view.rows().iter().map(|r| r.changed).collect() };
        // caught while it was being written: its start, which reads well enough
        fs::write(&file, "# Title\n\nalpha one\n\nBe").unwrap();
        file_changed(&mut app);
        assert_eq!(changed(&app), [false, false, true]);
        // then all of it, one block edited: the marks are against the last
        // whole document, not the half of one
        fs::write(&file, "# Title\n\nalpha one\n\nBeta two\n\ngamma 3\n").unwrap();
        file_changed(&mut app);
        assert_eq!(changed(&app), [false, false, false, true]);
        assert_eq!(app.status, "1 block changed");
        // a block taken out for good is not remembered for ever
        fs::write(&file, "# Title\n\nalpha one\n").unwrap();
        file_changed(&mut app);
        fs::write(&file, "# Title\n\nalpha one\n").unwrap();
        file_changed(&mut app);
        fs::write(&file, "# Title\n\nalpha one\n\nBeta two\n").unwrap();
        file_changed(&mut app);
        assert_eq!(changed(&app), [false, false, true]);
    }

    #[test]
    fn a_block_taken_out_is_not_a_half_written_file() {
        let (mut app, _rx, _, dir) = reviewing(DOC, 12, None);
        let file = dir.join("plan.md");
        let changed =
            |app: &App| -> Vec<bool> { app.view.rows().iter().map(|r| r.changed).collect() };
        // one block edited, another taken out
        fs::write(&file, "# Title\n\nalpha 1\n\ngamma three\n").unwrap();
        file_changed(&mut app);
        assert_eq!(changed(&app), [false, true, false]);
        // then one more edited: it alone is marked
        fs::write(&file, "# Title\n\nalpha 1\n\ngamma 3\n").unwrap();
        file_changed(&mut app);
        assert_eq!(changed(&app), [false, false, true]);
        assert_eq!(app.status, "1 block changed");
        // and the block put back is new
        fs::write(&file, "# Title\n\nalpha 1\n\nBeta two\n\ngamma 3\n").unwrap();
        file_changed(&mut app);
        assert_eq!(changed(&app), [false, false, true, false]);
    }

    #[test]
    fn edit_retypesets_one() {
        let sample = Path::new(env!("CARGO_MANIFEST_DIR")).join("sample/plan.md");
        let src = fs::read_to_string(sample).unwrap();
        let (mut app, rx, _, dir) = reviewing("", 12, None);
        let file = dir.join("plan.md");
        fs::write(&file, &src).unwrap();
        file_changed(&mut app);
        assert!(app.view.rows().len() > 10);
        // The page is typeset, as far as the cache says: every row has an image.
        app.dir = dir.join("tiles");
        fs::create_dir_all(&app.dir).unwrap();
        let t = Typesetter::new(Settings::from_env(640, 384, 1.0), app.style.clone());
        app.build(Some(&t));
        for row in app.view.rows() {
            fs::write(app.dir.join(format!("{}-0.png", row.key)), png_head(32)).unwrap();
        }
        app.typesetter = Some(t);

        // the agent edits the second paragraph
        let para = "then renames the old directory";
        assert_eq!(src.matches(para).count(), 1);
        fs::write(&file, src.replace(para, "then renames a old directory")).unwrap();
        file_changed(&mut app);
        let changed: Vec<&RowView> = app.view.rows().iter().filter(|r| r.changed).collect();
        assert_eq!(changed.len(), 1);
        assert!(changed[0].text.contains("then renames a old directory"));
        assert_eq!(app.status, "1 block changed");
        let key = changed[0].key.clone();
        // its page is the only one typeset
        let mut pages = Vec::new();
        loop {
            let msg = rx.recv_timeout(Duration::from_secs(120)).unwrap();
            let done = matches!(&msg, Msg::Rendered(Rendered::Done { generation, .. })
                if *generation == app.generation);
            if let Msg::Rendered(
                Rendered::Page { key, .. } | Rendered::Error { key: Some(key), .. },
            ) = &msg
            {
                pages.push(key.clone());
            }
            app.handle(msg, &mut io::sink());
            if done {
                break;
            }
        }
        assert_eq!(pages, [key]);
        assert_eq!(app.pending, 0);
        assert!(app.view.rows().iter().all(|r| !r.pieces.is_empty()));
    }

    /// The id is of the block as written. Making a figure's picture ready
    /// rewrites the block (a diagram's SVG is in the page's colours, at the
    /// page's width), so `build` must name the rows first: the noted and
    /// changed marks go by the id.
    #[test]
    fn a_figure_keeps_its_id_when_its_picture_is_made_ready() {
        let dir = temp_dir("ids");
        image::RgbaImage::new(4, 4)
            .save(dir.join("pic.png"))
            .unwrap();
        let src = "```mermaid\nflowchart TD\n A[Start] --> B[End]\n```\n\n![a picture](pic.png)\n";
        let (mut app, _rx) = app("text", 12, None);
        app.blocks = doc::parse(src, &dir);
        let light = Settings {
            w: 800,
            split_h: 600,
            scale: 2.0,
            dark: false,
            compact: false,
            justify: false,
            size: 18.0,
            embolden: 0.3,
            margin: true,
        };
        let dark = Settings {
            w: 400,
            scale: 1.0,
            dark: true,
            compact: true,
            size: 20.0,
            ..light
        };
        let mut seen = Vec::new();
        for settings in [light, dark] {
            let t = Typesetter::new(settings, app.style.clone());
            let written: Vec<String> = t.rows(&app.blocks).iter().map(|r| t.id(r)).collect();
            app.build(Some(&t));
            let views = app.view.rows();
            // both pictures were made ready, neither is an error row
            let kinds: Vec<&str> = views.iter().map(|v| v.kind.as_str()).collect();
            assert_eq!(kinds, ["figure", "figure"]);
            assert_eq!(app.files.len(), 2);
            let ids: Vec<String> = views.iter().map(|v| v.id.clone()).collect();
            assert_eq!(ids, written);
            // which is not the id of the rows as `prepare` left them
            for (row, id) in app.rows.iter().zip(&ids) {
                assert_ne!(&t.id(row), id);
            }
            let keys: Vec<String> = views.iter().map(|v| v.key.clone()).collect();
            seen.push((ids, keys));
        }
        // the same block at another width and look: the same id, other images
        assert_eq!(seen[0].0, seen[1].0);
        assert_ne!(seen[0].0[0], seen[0].0[1]);
        assert_ne!(seen[0].1[0], seen[1].1[0]);
        assert_ne!(seen[0].1[1], seen[1].1[1]);
    }

    #[test]
    fn duplicate_ids_are_numbered() {
        let ids = ["a", "b", "a", "c", "a", "b"].map(str::to_string).to_vec();
        assert_eq!(unique_ids(ids), ["a", "b", "a-1", "c", "a-2", "b-1"]);
    }

    #[test]
    fn system_fonts_only_for_what_the_built_in_fonts_lack() {
        assert!(!needs_system_fonts(
            "Plain text — with “quotes”, → arrows and ½."
        ));
        assert!(needs_system_fonts("日本語"));
        assert!(needs_system_fonts("an emoji 🙂"));
    }
}

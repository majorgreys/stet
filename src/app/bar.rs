//! The phone's bar as an image the style typesets: one page per look (the
//! buttons, their widths, the lit one), made once and kept, and held in an
//! [`Images`] of its own, outside the rows' budget, since it is always on
//! screen. Until its image is made the bar's labels stand in as text.
use std::io::Write;
use std::path::PathBuf;

use super::App;
use crate::draw::{self, Button};
use crate::images::Images;
use crate::log::log;
use crate::page::Device;
use crate::render::cached;

/// The bar's image this frame: its piece's name, and the column it starts at.
pub(super) struct BarShown {
    pub name: String,
    pub x: u16,
}

/// The bar's look: its key and page, and the columns it covers.
pub(super) struct BarLook {
    pub key: String,
    pub source: String,
    pub x: u16,
    pub cols: u16,
}

/// The images of the bar: never let go for a budget.
pub(super) fn bar_images() -> Images {
    Images::new(usize::MAX)
}

impl App {
    /// The bar's look for the pane as it is, on the phone once there is a
    /// typesetter and a cell size: the buttons of the mode over their
    /// columns, at the cell's width in logical px.
    pub(super) fn bar_look(&self) -> Option<BarLook> {
        if self.view.device() != Device::Phone {
            return None;
        }
        let (t, cell) = (self.typesetter.as_ref()?, self.cell?);
        let buttons = draw::buttons(self.size.0, &self.mode);
        let x = buttons.first()?.0.start;
        let scale = t.settings().scale;
        let (cell_w, cell_h) = (f64::from(cell.0) / scale, f64::from(cell.1) / scale);
        let lit = self.view.outline();
        let parts: Vec<(&str, f64, bool)> = buttons
            .iter()
            .map(|(at, b)| {
                let width = f64::from(at.end - at.start) * cell_w;
                (b.label(&self.mode), width, *b == Button::Outline && lit)
            })
            .collect();
        let cols = self.size.0 - x;
        let (key, source) = t.bar(&parts, f64::from(cols) * cell_w, cell_h);
        Some(BarLook {
            key,
            source,
            x,
            cols,
        })
    }

    /// The bar's image for this frame, if it is made: from the cache on
    /// disk, or asked of the render thread once per look. Scrolling,
    /// selecting and folding keep the look, so they ask for nothing.
    pub(super) fn bar_shown(&mut self) -> Option<BarShown> {
        let look = self.bar_look()?;
        if !self.bars.contains_key(&look.key) {
            if let Some(pieces) = cached(&self.dir, &look.key) {
                self.bars.insert(look.key.clone(), pieces[0].0.clone());
            } else if self.bar_asked.insert(look.key.clone()) {
                let t = self.typesetter.take()?;
                self.send(&t, vec![(look.key.clone(), look.source)], false, true);
                self.typesetter = Some(t);
            }
        }
        let path = self.bars.get(&look.key)?;
        let name = format!("{}-0", look.key);
        let cell = self.cell?;
        if !self
            .bar_images
            .show(&name, path, look.cols, cell, &self.picker)
        {
            return None;
        }
        Some(BarShown { name, x: look.x })
    }

    /// The render thread's answer for a bar: its image, or a failure, which
    /// leaves the labels standing in and is logged, not said.
    pub(super) fn bar_rendered(
        &mut self,
        key: String,
        piece: Option<PathBuf>,
        failed: Option<&str>,
    ) {
        match (piece, failed) {
            (Some(path), _) => {
                self.bars.insert(key, path);
            }
            (None, Some(message)) => log(&format!("bar {key} failed: {message}")),
            (None, None) => {}
        }
        self.dirty = true;
    }

    /// Deletes the bar's images from the terminal: at exit, and when the
    /// cells change size (they are padded to the cells).
    pub(super) fn forget_bars(&mut self, out: &mut dyn Write) {
        self.bar_images.retain(&|_| false, out);
    }
}

/// Is `key` a bar's? A bar's keys start with `b`, a row's with `t`.
pub(super) fn is_bar(key: &str) -> bool {
    key.starts_with('b')
}

#[cfg(test)]
mod tests {
    use std::io;

    use super::*;
    use crate::app::testing::*;
    use crate::render::Rendered;

    /// The looks asked of the render thread so far.
    fn asked(app: &App) -> usize {
        app.bar_asked.len()
    }

    #[test]
    fn the_bar_is_asked_for_once_per_look() {
        let (mut app, _rx, _) = on_phone(DOC, None);
        assert!(app.bar_shown().is_none(), "not made yet");
        assert_eq!(asked(&app), 1);
        let (jobs, key) = (app.pending, app.bar_look().unwrap().key);
        // scrolling, selecting and folding keep the look: nothing more is asked
        app.view.scroll_by(1);
        app.view.select(Some(1));
        let _ = app.view.toggle_fold(0);
        let _ = app.view.toggle_fold(0);
        assert!(app.bar_shown().is_none());
        assert_eq!((asked(&app), app.pending), (1, jobs));
        assert_eq!(app.bar_look().unwrap().key, key);
        // a lit outline is another look
        keys(&mut app, "zM");
        assert_ne!(app.bar_look().unwrap().key, key);
        assert!(app.bar_shown().is_none());
        assert_eq!(asked(&app), 2);
        // and typing a note another, over the right 18 columns
        keys(&mut app, "zR");
        app.mode = crate::input::Mode::Prompt(crate::input::NoteKind::Comment, String::new());
        let look = app.bar_look().unwrap();
        assert_eq!((look.x, look.cols), (26, 18));
    }

    #[test]
    fn the_bars_image_is_shown_once_it_is_made() {
        let (mut app, _rx, _) = on_phone(DOC, None);
        let look = app.bar_look().unwrap();
        assert!(app.bar_shown().is_none());
        // the render thread's answer: a page as wide as the pane, a line tall
        let path = app.dir.join(format!("{}-0.png", look.key));
        std::fs::create_dir_all(&app.dir).unwrap();
        image::RgbaImage::new(44 * 25, 55).save(&path).unwrap();
        let generation = app.generation;
        let page = Rendered::Page {
            generation,
            key: look.key.clone(),
            w: 1100,
            h: 55,
            pieces: vec![(path, 55)],
        };
        app.rendered(page, &mut io::sink());
        let shown = app.bar_shown().expect("made");
        assert_eq!((shown.name, shown.x), (format!("{}-0", look.key), 0));
        // no row took it for its own
        assert!(app.view.rows().iter().all(|r| r.key != look.key));
    }

    #[test]
    fn the_end_of_the_bars_job_is_not_the_rows() {
        let (mut app, _rx, _) = on_phone(DOC, None);
        // the rows' jobs all done, as on glass before an outline tap
        app.in_flight.clear();
        app.pending = 0;
        app.ms = 159.0;
        assert!(app.bar_shown().is_none());
        assert_eq!((app.pending, app.in_flight.len()), (0, 1));
        let done = |generation| Rendered::Done {
            generation,
            ms: 8.0,
        };
        app.rendered(done(app.generation), &mut io::sink());
        // no `retypeset` for it: the rows' time and count are as they were
        assert_eq!((app.pending, app.ms), (0, 159.0));
        assert!(app.in_flight.is_empty());
        // a rows' job sent behind a bar's ends after it, and is counted
        app.bar_asked.clear();
        assert!(app.bar_shown().is_none());
        app.pending = 1;
        app.in_flight.push_back(false);
        app.rendered(done(app.generation), &mut io::sink());
        assert_eq!(app.pending, 1, "the bar's end");
        app.rendered(done(app.generation), &mut io::sink());
        assert_eq!((app.pending, app.ms), (0, 167.0));
    }

    #[test]
    fn a_bar_that_fails_keeps_the_labels() {
        let (mut app, _rx, _) = on_phone(DOC, None);
        let look = app.bar_look().unwrap();
        assert!(app.bar_shown().is_none());
        let rows = app.view.rows().len();
        let error = Rendered::Error {
            generation: app.generation,
            key: Some(look.key.clone()),
            message: "unknown variable: bar".to_string(),
        };
        app.rendered(error, &mut io::sink());
        // the labels stand in, it is not asked again, and no row is an error
        assert!(app.bar_shown().is_none());
        assert_eq!(asked(&app), 1);
        assert_eq!(app.view.rows().len(), rows);
        assert_eq!(app.status, "");
    }

    #[test]
    fn the_mac_has_no_bar_image() {
        let (mut app, _rx, _, _) = reviewing(DOC, 12, None);
        app.sized((16, 35), &mut io::sink());
        assert!(app.bar_look().is_none());
        assert!(app.bar_shown().is_none());
        assert_eq!(asked(&app), 0);
    }
}

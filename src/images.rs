//! The images the terminal holds. A piece of a row is sent once, under a
//! kitty id, and placed by placeholder cells from then on; the terminal's
//! store is finite, so the bytes sent (RGBA, w×h×4) are kept under a budget by
//! deleting images by id, those furthest from the screen first.
//!
//! An image is named by its piece: `KEY-N`, the row key and the piece's number
//! in the row. A tall row is many pieces, and each comes and goes on its own.
use std::collections::{HashMap, HashSet};
use std::io::Write;
use std::path::Path;
use std::time::{Duration, Instant};

use image::{DynamicImage, GenericImageView, RgbaImage, imageops};
use ratatui::layout::Size;
use ratatui_image::picker::Picker;
use ratatui_image::sliced::SlicedProtocol;

use crate::log::log;

/// Pieces within this many screens of the screen hold their images.
const NEAR: usize = 1;

/// The name of piece `n` of the row `key`.
pub fn piece_name(key: &str, n: usize) -> String {
    format!("{key}-{n}")
}

/// The row key of a piece's name.
pub fn row_key(name: &str) -> &str {
    name.rsplit_once('-').map_or(name, |(key, _)| key)
}

/// Are the lines [top, end) near enough to a screen of `vh` lines at `screen`
/// to hold their image?
pub fn near(top: usize, end: usize, screen: usize, vh: usize) -> bool {
    end + NEAR * vh > screen && top < screen + (1 + NEAR) * vh
}

/// How many lines [top, end) is from the screen; 0 on it.
pub fn distance(top: usize, end: usize, screen: usize, vh: usize) -> usize {
    if end <= screen {
        screen - end
    } else {
        top.saturating_sub(screen + vh)
    }
}

/// A piece where the page has it: its name, its file, its lines.
pub struct Placed<'a> {
    pub name: String,
    pub path: &'a Path,
    pub top: usize,
    pub end: usize,
}

/// One piece's image.
struct Live {
    name: String,
    protocol: SlicedProtocol,
    kitty: Option<u32>,
    bytes: usize,
    /// Drawn, so the terminal has it.
    sent: bool,
}

/// What making one piece's image cost: the `piece` line of `STET_BYTES`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Made {
    pub name: String,
    pub kitty: u32,
    /// Decoded: width × height × 4.
    pub bytes: usize,
    /// The transmission's length.
    pub sent: usize,
    pub decode: Duration,
    pub pad: Duration,
    /// All of the encoder, zlib and base64 among it.
    pub encode: Duration,
    pub zlib: Duration,
    pub base64: Duration,
    /// Made before at the same width and cell size, in this run.
    pub again: bool,
}

pub struct Images {
    /// The most RGBA bytes the live images may add up to.
    pub budget_all: usize,
    /// Made first, first.
    live: Vec<Live>,
    bytes: usize,
    /// Pieces that could not be read.
    broken: HashSet<String>,
    /// Every piece made in this run, with its width and cell size: the key
    /// names the pixels but not the cell, and padding depends on it.
    made_before: HashSet<(String, u16, (u16, u16))>,
    /// What was made since [`Images::take_made`] last asked.
    made: Vec<Made>,
    /// Images made in this run, and those deleted without being sent.
    made_count: usize,
    unsent_count: usize,
}

/// What [`Images::window`] could not do.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Trouble {
    /// A piece near the screen could not be read (told once per piece).
    pub unreadable: bool,
    /// The pieces near the screen alone are more than the budget.
    pub over_budget: bool,
}

/// `img` in a box of `cols` cells by as many whole rows as it needs, from the
/// top left: what is not the image is its bottom-left pixel, the page's
/// background. A box of exactly that many pixels is shown pixel for pixel.
pub fn pad(img: &DynamicImage, cols: u16, cell: (u16, u16)) -> RgbaImage {
    let (w, h) = img.dimensions();
    let cell_h = u32::from(cell.1.max(1));
    let width = u32::from(cols) * u32::from(cell.0);
    let height = h.div_ceil(cell_h).max(1) * cell_h;
    let fill = if w > 0 && h > 0 {
        img.get_pixel(0, h - 1)
    } else {
        image::Rgba([0, 0, 0, 0])
    };
    let mut out = RgbaImage::from_pixel(width, height, fill);
    imageops::replace(&mut out, &img.to_rgba8(), 0, 0);
    out
}

impl Images {
    pub fn new(budget_all: usize) -> Images {
        Images {
            budget_all,
            live: Vec::new(),
            bytes: 0,
            broken: HashSet::new(),
            made_before: HashSet::new(),
            made: Vec::new(),
            made_count: 0,
            unsent_count: 0,
        }
    }

    /// What was made since the last call, oldest first.
    pub fn take_made(&mut self) -> Vec<Made> {
        std::mem::take(&mut self.made)
    }

    /// Images made in this run.
    pub fn made_count(&self) -> usize {
        self.made_count
    }

    /// Images deleted in this run without ever being sent.
    pub fn unsent_count(&self) -> usize {
        self.unsent_count
    }

    /// The RGBA bytes of the live images.
    pub fn bytes(&self) -> usize {
        self.bytes
    }

    pub fn over_budget(&self) -> bool {
        self.bytes > self.budget_all
    }

    /// Is the image of this piece live?
    pub fn has(&self, name: &str) -> bool {
        self.live.iter().any(|l| l.name == name)
    }

    /// The image of a piece, to draw. Tell [`Images::sent`] when it was drawn.
    pub fn get(&self, name: &str) -> Option<&SlicedProtocol> {
        self.live
            .iter()
            .find(|l| l.name == name)
            .map(|l| &l.protocol)
    }

    /// Makes the image of the piece `id` (`KEY-N`) from the PNG at `path`,
    /// `cols` cells wide: drawing it sends it. False when the file cannot be
    /// read. Nothing happens for a piece that is live already. What it cost
    /// waits for [`Images::take_made`].
    pub fn show(
        &mut self,
        id: &str,
        path: &Path,
        cols: u16,
        cell: (u16, u16),
        picker: &Picker,
    ) -> bool {
        if self.has(id) {
            return true;
        }
        let start = Instant::now();
        let Ok(img) = image::open(path) else {
            return false;
        };
        let decoded = Instant::now();
        let padded = pad(&img, cols, cell);
        let padded_at = Instant::now();
        let rows = (padded.height() / u32::from(cell.1.max(1))) as u16;
        let bytes = padded.width() as usize * padded.height() as usize * 4;
        let Ok(protocol) = SlicedProtocol::new(picker, padded.into(), Some(Size::new(cols, rows)))
        else {
            return false;
        };
        let encode = padded_at.elapsed();
        let encoding = protocol.kitty_encoding().unwrap_or_default();
        let again = !self.made_before.insert((id.to_string(), cols, cell));
        self.made_count += 1;
        self.made.push(Made {
            name: id.to_string(),
            kitty: protocol.kitty_id().unwrap_or(0),
            bytes,
            sent: encoding.len,
            decode: decoded - start,
            pad: padded_at - decoded,
            encode,
            zlib: encoding.zlib,
            base64: encoding.base64,
            again,
        });
        self.bytes += bytes;
        self.live.push(Live {
            name: id.to_string(),
            kitty: protocol.kitty_id(),
            protocol,
            bytes,
            sent: false,
        });
        true
    }

    /// The piece was drawn: the frame being written carries its image, the
    /// first time. That is the `show` line of the log.
    pub fn sent(&mut self, name: &str) {
        if let Some(live) = self.live.iter_mut().find(|l| l.name == name && !l.sent) {
            live.sent = true;
            if let Some(kitty) = live.kitty {
                log(&format!("show {name} {kitty}"));
            }
        }
    }

    /// Pieces near the screen (at line `screen`, `vh` lines) get their images.
    /// If the live images are then over the budget, those furthest from the
    /// screen are deleted, but none that is near it.
    #[allow(clippy::too_many_arguments)]
    pub fn window(
        &mut self,
        placed: &[Placed],
        screen: usize,
        vh: usize,
        cols: u16,
        cell: (u16, u16),
        picker: &Picker,
        out: &mut dyn Write,
    ) -> Trouble {
        let mut trouble = Trouble::default();
        // how far each piece is; a piece shown in two rows counts where it is nearest
        let mut far: HashMap<&str, usize> = HashMap::new();
        for p in placed {
            let d = distance(p.top, p.end, screen, vh);
            far.entry(&p.name)
                .and_modify(|m| *m = (*m).min(d))
                .or_insert(d);
        }
        let mut held: HashSet<&str> = HashSet::new();
        for p in placed {
            if !near(p.top, p.end, screen, vh) {
                continue;
            }
            held.insert(&p.name);
            if !self.broken.contains(&p.name) && !self.show(&p.name, p.path, cols, cell, picker) {
                self.broken.insert(p.name.clone());
                trouble.unreadable = true;
            }
        }
        if self.over_budget() {
            let mut loose: Vec<(usize, String)> = self
                .live
                .iter()
                .filter(|l| !held.contains(l.name.as_str()))
                .map(|l| {
                    let d = far.get(l.name.as_str()).copied().unwrap_or(usize::MAX);
                    (d, l.name.clone())
                })
                .collect();
            loose.sort_by_key(|(d, _)| std::cmp::Reverse(*d));
            for (_, name) in loose {
                if !self.over_budget() {
                    break;
                }
                self.evict(&|n| n != name, out);
            }
            trouble.over_budget = self.over_budget();
        }
        trouble
    }

    /// While the live images are over the budget, deletes those of a piece
    /// `keep` does not hold, the oldest first. Returns the names that went.
    pub fn evict(&mut self, keep: &dyn Fn(&str) -> bool, out: &mut dyn Write) -> Vec<String> {
        let mut gone = Vec::new();
        while self.over_budget() {
            let Some(at) = self.live.iter().position(|l| !keep(&l.name)) else {
                break;
            };
            gone.push(self.delete_at(at, out));
        }
        gone
    }

    /// Deletes the image of every piece `keep` does not hold, whatever the
    /// budget: images of a page that is no more, or all of them at exit.
    pub fn retain(&mut self, keep: &dyn Fn(&str) -> bool, out: &mut dyn Write) -> Vec<String> {
        self.broken.retain(|name| keep(name));
        let mut gone = Vec::new();
        while let Some(at) = self.live.iter().position(|l| !keep(&l.name)) {
            gone.push(self.delete_at(at, out));
        }
        gone
    }

    fn delete_at(&mut self, at: usize, out: &mut dyn Write) -> String {
        let live = self.live.remove(at);
        self.bytes -= live.bytes;
        // An image that was never drawn is not in the terminal.
        if let (true, Some(kitty)) = (live.sent, live.kitty) {
            // by id, and the data with it (an upper-case I)
            let _ = write!(out, "\x1b_Ga=d,d=I,i={kitty},q=2\x1b\\");
            log(&format!("delete {} {kitty}", live.name));
        }
        if !live.sent {
            self.unsent_count += 1;
        }
        live.name
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{Rgba, RgbaImage};
    use ratatui_image::picker::{Picker, ProtocolType};
    use std::path::{Path, PathBuf};

    const CELL: (u16, u16) = (16, 35);

    fn picker() -> Picker {
        let mut p = Picker::halfblocks();
        p.set_protocol_type(ProtocolType::Kitty);
        p.set_font_size(CELL.into());
        p
    }

    fn dir(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("stet-rs-images-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// A white PNG with a red bottom-left pixel.
    fn png(dir: &Path, name: &str, w: u32, h: u32) -> PathBuf {
        let mut img = RgbaImage::from_pixel(w, h, Rgba([255, 255, 255, 255]));
        img.put_pixel(0, h - 1, Rgba([200, 10, 10, 255]));
        let path = dir.join(name);
        img.save(&path).unwrap();
        path
    }

    fn id(images: &Images, name: &str) -> u32 {
        images.get(name).unwrap().kitty_id().unwrap()
    }

    fn deletes(out: &[u8]) -> Vec<u32> {
        String::from_utf8_lossy(out)
            .split("\x1b_Ga=d,d=I,i=")
            .skip(1)
            .map(|s| s.split_once(",q=2\x1b\\").unwrap().0.parse().unwrap())
            .collect()
    }

    #[test]
    fn pieces_padded_to_cells() {
        let d = dir("pad");
        let path = png(&d, "a.png", 790, 700);
        let padded = pad(&image::open(&path).unwrap(), 50, CELL);
        assert_eq!((padded.width(), padded.height()), (800, 700));
        // the padding is the piece's bottom-left pixel; the piece itself is untouched
        assert_eq!(padded.get_pixel(799, 0), &Rgba([200, 10, 10, 255]));
        assert_eq!(padded.get_pixel(789, 0), &Rgba([255, 255, 255, 255]));

        let tall = png(&d, "b.png", 790, 710);
        let padded = pad(&image::open(&tall).unwrap(), 50, CELL);
        assert_eq!((padded.width(), padded.height()), (800, 735));
        assert_eq!(padded.get_pixel(5, 734), &Rgba([200, 10, 10, 255]));

        let mut images = Images::new(usize::MAX);
        assert!(images.show("k-0", &path, 50, CELL, &picker()));
        assert!(images.show("k-1", &tall, 50, CELL, &picker()));
        let size = |name| {
            let s = images.get(name).unwrap().size();
            (s.width, s.height)
        };
        assert_eq!((size("k-0"), size("k-1")), ((50, 20), (50, 21)));
        assert_eq!(images.bytes(), 800 * 700 * 4 + 800 * 735 * 4);
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn evict_writes_delete() {
        let d = dir("evict");
        let piece = png(&d, "a.png", 160, 70); // 44,800 bytes of RGBA
        let mut images = Images::new(100_000);
        for name in ["far-0", "near-0"] {
            assert!(images.show(name, &piece, 10, CELL, &picker()));
            images.sent(name);
        }
        let mut out = Vec::new();
        assert!(
            images.evict(&|_| false, &mut out).is_empty(),
            "under budget"
        );
        assert!(out.is_empty());

        assert!(images.show("here-0", &piece, 10, CELL, &picker()));
        let far = id(&images, "far-0");
        let gone = images.evict(&|name| name != "far-0", &mut out);
        assert_eq!(gone, ["far-0"]);
        assert_eq!(
            String::from_utf8(out).unwrap(),
            format!("\x1b_Ga=d,d=I,i={far},q=2\x1b\\")
        );
        assert_eq!(images.bytes(), 2 * 44_800);
        assert!(!images.has("far-0") && images.has("near-0") && images.has("here-0"));
        assert_ne!(id(&images, "near-0"), id(&images, "here-0"));
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn nothing_kept_is_evicted() {
        let d = dir("kept");
        let piece = png(&d, "a.png", 160, 70);
        let mut images = Images::new(10);
        assert!(images.show("a-0", &piece, 10, CELL, &picker()));
        let mut out = Vec::new();
        assert!(images.evict(&|_| true, &mut out).is_empty());
        assert!(out.is_empty() && images.has("a-0"));
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn an_image_never_drawn_is_dropped_without_a_delete() {
        let d = dir("unsent");
        let piece = png(&d, "a.png", 160, 70);
        let mut images = Images::new(usize::MAX);
        assert!(images.show("a-0", &piece, 10, CELL, &picker()));
        let mut out = Vec::new();
        assert_eq!(images.retain(&|_| false, &mut out), ["a-0"]);
        assert!(out.is_empty() && images.bytes() == 0);
        assert_eq!((images.made_count(), images.unsent_count()), (1, 1));
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn an_unreadable_piece_shows_nothing() {
        let mut images = Images::new(usize::MAX);
        let missing = Path::new("/nonexistent/x.png");
        assert!(!images.show("k-0", missing, 10, CELL, &picker()));
        assert!(!images.has("k-0") && images.bytes() == 0);
        // the window says so once
        let placed = [Placed {
            name: "k-0".into(),
            path: missing,
            top: 0,
            end: 2,
        }];
        let mut out = Vec::new();
        let first = images.window(&placed, 0, 4, 10, CELL, &picker(), &mut out);
        assert!(first.unreadable);
        let again = images.window(&placed, 0, 4, 10, CELL, &picker(), &mut out);
        assert_eq!(again, Trouble::default());
    }

    /// One row of 20 pieces of 2 lines each (44,800 bytes), in a screen of 4
    /// lines, with a budget of 7 pieces: more than the 6 that are ever near.
    #[test]
    fn a_tall_row_stays_under_the_budget() {
        let d = dir("tall");
        let path = png(&d, "a.png", 160, 70);
        let placed: Vec<Placed> = (0..20)
            .map(|n| Placed {
                name: piece_name("tall", n),
                path: &path,
                top: 2 * n,
                end: 2 * n + 2,
            })
            .collect();
        let mut images = Images::new(7 * 44_800);
        let mut out = Vec::new();
        let mut ids: HashMap<String, u32> = HashMap::new();
        for screen in 0..=36 {
            let trouble = images.window(&placed, screen, 4, 10, CELL, &picker(), &mut out);
            assert_eq!(trouble, Trouble::default(), "at line {screen}");
            assert!(images.bytes() <= images.budget_all, "at line {screen}");
            for p in &placed {
                // what is on screen has its image, and the frame draws it
                if p.end > screen && p.top < screen + 4 {
                    assert!(images.has(&p.name), "{} at line {screen}", p.name);
                    images.sent(&p.name);
                    ids.insert(p.name.clone(), id(&images, &p.name));
                }
            }
        }
        // the top of the row went as the screen left it, furthest first
        let gone = deletes(&out);
        assert_eq!(gone.len(), 13, "20 pieces seen, 7 can stay");
        let expected: Vec<u32> = (0..13).map(|n| ids[&piece_name("tall", n)]).collect();
        assert_eq!(gone, expected);
        assert!(!images.has("tall-0") && images.has("tall-19"));

        // each piece was made once on the way down, none of them again
        let made = images.take_made();
        assert_eq!(made.len(), 20);
        assert!(made.iter().all(|m| !m.again));

        // back at the top, the first piece is made again, under a new id
        out.clear();
        images.window(&placed, 0, 4, 10, CELL, &picker(), &mut out);
        assert!(images.has("tall-0") && images.bytes() <= images.budget_all);
        assert_ne!(id(&images, "tall-0"), ids["tall-0"]);
        let made = images.take_made();
        let first = made.iter().find(|m| m.name == "tall-0").unwrap();
        assert!(first.again);
        assert_eq!(first.kitty, id(&images, "tall-0"));
        // every piece was drawn before it went, so none went unsent
        assert_eq!(images.unsent_count(), 0);
        assert!(!deletes(&out).is_empty());
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn near_pieces_over_the_budget_are_kept_and_told() {
        let d = dir("over");
        let path = png(&d, "a.png", 160, 70);
        let placed: Vec<Placed> = (0..3)
            .map(|n| Placed {
                name: piece_name("k", n),
                path: &path,
                top: 2 * n,
                end: 2 * n + 2,
            })
            .collect();
        let mut images = Images::new(2 * 44_800);
        let mut out = Vec::new();
        let trouble = images.window(&placed, 0, 6, 10, CELL, &picker(), &mut out);
        assert!(trouble.over_budget && out.is_empty());
        assert!(images.has("k-0") && images.has("k-2"));
        std::fs::remove_dir_all(&d).unwrap();
    }

    /// Making a piece is measured once, with its sizes; a piece of a new key,
    /// or the same piece at a new cell size, is not made again.
    #[test]
    fn making_a_piece_is_measured() {
        let d = dir("made");
        let path = png(&d, "a.png", 160, 70);
        let mut images = Images::new(usize::MAX);
        assert!(images.show("k-0", &path, 10, CELL, &picker()));
        assert!(
            images.show("k-0", &path, 10, CELL, &picker()),
            "live already"
        );
        let made = images.take_made();
        assert_eq!(made.len(), 1, "measured once");
        let m = &made[0];
        assert_eq!((m.name.as_str(), m.bytes, m.again), ("k-0", 44_800, false));
        assert_eq!(m.bytes, images.bytes());
        assert_eq!(m.kitty, id(&images, "k-0"));
        assert!(m.sent > 0 && m.encode >= m.zlib + m.base64);
        assert!(images.take_made().is_empty(), "taken");

        let mut out = Vec::new();
        images.retain(&|_| false, &mut out);
        assert!(images.show("k-0", &path, 10, CELL, &picker()));
        assert!(images.show("j-0", &path, 10, CELL, &picker()));
        let again: Vec<bool> = images.take_made().iter().map(|m| m.again).collect();
        assert_eq!(again, [true, false]);

        images.retain(&|_| false, &mut out);
        assert!(images.show("k-0", &path, 10, (16, 36), &picker()));
        assert!(!images.take_made()[0].again, "another cell size");
        assert_eq!(images.made_count(), 4);
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn near_and_far() {
        // a screen of 10 lines at line 100: one screen either side is near
        assert!(near(90, 95, 100, 10));
        assert!(!near(80, 90, 100, 10));
        assert!(near(119, 130, 100, 10));
        assert!(!near(120, 130, 100, 10));
        assert_eq!(distance(80, 90, 100, 10), 10);
        assert_eq!(distance(105, 107, 100, 10), 0);
        assert_eq!(distance(130, 140, 100, 10), 20);
    }

    #[test]
    fn names() {
        assert_eq!(piece_name("tabc", 3), "tabc-3");
        assert_eq!(row_key("tabc-3"), "tabc");
    }
}

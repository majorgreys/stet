//! The size of the page and of its images: what the pane and the budgets
//! allow.
use std::env;

/// The device showing the pane, which decides the columns beside the page,
/// whether the page has a margin of its own, and which marks are drawn.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Device {
    /// The Mac, or any client that is not the phone.
    #[default]
    Mac,
    /// The iOS app.
    Phone,
}

impl Device {
    /// The columns left and right of the page: the selection bar's on the
    /// left; on the Mac, the changed and noted marks' on the right. On the
    /// phone, which draws no such mark, one of paper each side.
    pub fn gutters(self) -> (u16, u16) {
        match self {
            Device::Mac => (1, 2),
            Device::Phone => (1, 1),
        }
    }
}

/// The most RGBA bytes of one image. Rex on the Mac takes 128 MiB (see
/// `probe/RESULTS.md`); the phone was not measured, so this is the plan's
/// cautious value.
pub const BUDGET_ONE: usize = 9_000_000;
/// The most RGBA bytes of all live images: half of what the Mac's store
/// holds. Past its limit Rex drops the oldest image without a word, even one
/// on screen.
pub const BUDGET_ALL: usize = 64 << 20;

/// The budgets in use: [`BUDGET_ONE`] and [`BUDGET_ALL`], or what
/// `STET_BUDGET_ONE` and `STET_BUDGET_ALL` give instead, in bytes. The
/// phone's store was not measured and stet cannot see Rex drop an image, so
/// they can be lowered without building stet again.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Budgets {
    pub one: usize,
    pub all: usize,
}

impl Default for Budgets {
    fn default() -> Budgets {
        Budgets {
            one: BUDGET_ONE,
            all: BUDGET_ALL,
        }
    }
}

impl Budgets {
    /// Read once, at startup.
    pub fn from_env() -> (Budgets, Vec<String>) {
        Budgets::from_vars(|k| env::var(k).ok())
    }

    /// The budgets `var` gives, and a line for each value that is no number
    /// of bytes above 0: that one keeps its default. An empty value is none.
    fn from_vars(var: impl Fn(&str) -> Option<String>) -> (Budgets, Vec<String>) {
        let mut bad = Vec::new();
        let mut bytes = |k: &str, default: usize| {
            let Some(v) = var(k).filter(|v| !v.trim().is_empty()) else {
                return default;
            };
            match v.trim().parse::<usize>() {
                Ok(n) if n > 0 => n,
                _ => {
                    bad.push(format!("{k}={v} is not bytes: using {default}"));
                    default
                }
            }
        };
        let budgets = Budgets {
            one: bytes("STET_BUDGET_ONE", BUDGET_ONE),
            all: bytes("STET_BUDGET_ALL", BUDGET_ALL),
        };
        (budgets, bad)
    }
}

/// The most columns of a page: those of the widest image kitty's
/// placeholders can show, which name a cell's column by one of 297
/// diacritics (ratatui-image draws no cell past them). So the widest page
/// fills a pane of 300 columns. A wider one would read no better either: the
/// typesetter keeps the text column to 38 times the body size (56 for a
/// table), so the rest is margin, and the wider the image, the less of
/// [`BUDGET_ONE`] is left for its height. At 297 columns of a Mac's cells
/// (16×35 px) a piece is 4,752 px wide and may be 13 lines tall; of a
/// phone's (25×55 px), 7,425 px and 5 lines. A line of it fits the budget
/// while a cell is 7,575 px² or less.
pub const MAX_PAGE_COLS: u16 = 297;

/// The columns of the page in a pane of `cols` on `device`: the pane's, less
/// the gutters, and [`MAX_PAGE_COLS`] at most. Every width of the page comes
/// from here: the cells its images cover and its text is wrapped to, and its
/// pixels ([`page_size`]).
pub fn page_cols(cols: u16, device: Device) -> u16 {
    let (left, right) = device.gutters();
    (cols.max(8) - left - right).min(MAX_PAGE_COLS)
}

/// The columns of a pane of `cols` left of the page and its gutters: a page
/// narrower than its pane is in the middle of it.
pub fn page_left(cols: u16, device: Device) -> u16 {
    let (left, right) = device.gutters();
    cols.saturating_sub(page_cols(cols, device) + left + right) / 2
}

/// The page for a pane of `cols` × `rows` cells of `cell` pixels on `device`: its width in
/// logical px, the tallest piece in physical px, and the scale. No piece is
/// more than `budget_one` RGBA bytes, while it is a row of cells at least. On
/// the Mac no piece is taller than the pane; on the phone the pane's height,
/// which the keyboard changes, does not count.
pub fn page_size(
    cols: u16,
    rows: u16,
    cell: (u16, u16),
    device: Device,
    budget_one: usize,
) -> (u32, u32, f64) {
    let (cell_w, cell_h) = (u32::from(cell.0.max(1)), u32::from(cell.1.max(1)));
    // 2 physical px per logical px on a dense display
    let scale = if cell_h >= 24 { 2 } else { 1 };
    let page_cols = u32::from(page_cols(cols, device));
    let w = page_cols * cell_w / scale;
    // An image is sent padded to whole cells, so that is the width that counts.
    let sent_w = page_cols * cell_w;
    let pane_h = u32::from(rows.max(1)) * cell_h;
    let fits = u32::try_from(budget_one / (4 * sent_w as usize)).unwrap_or(u32::MAX);
    // On the phone the on-screen keyboard changes the pane's height: held to
    // it, the pieces would be cut again, and every block typeset, each time.
    let split_h = match device {
        Device::Mac => pane_h.min(fits),
        Device::Phone => fits,
    };
    let split_h = (split_h - split_h % cell_h).max(cell_h);
    (w, split_h, f64::from(scale))
}

#[cfg(test)]
mod tests {
    use super::*;

    const MAC: Device = Device::Mac;

    #[test]
    fn page_size_from_the_pane() {
        // the probe pane: 95×62 cells of 16×35 px
        let (w, split_h, scale) = page_size(95, 62, (16, 35), MAC, BUDGET_ONE);
        assert_eq!((w, scale), (736, 2.0));
        // 9,000,000 / (4 × 1472) = 1528, down to whole cells
        assert_eq!(split_h, 1505);
        assert!(4 * 1472 * split_h as usize <= BUDGET_ONE);
        // a short pane: no piece is taller than it
        assert_eq!(page_size(95, 10, (16, 35), MAC, BUDGET_ONE).1, 350);
        // a coarse display is not scaled
        assert_eq!(page_size(83, 24, (8, 16), MAC, BUDGET_ONE), (640, 384, 1.0));
        // an odd width in px is rounded down in logical px
        assert_eq!(page_size(12, 24, (9, 30), MAC, BUDGET_ONE).0, 40);
        // never 0, which would mean "do not cut"
        assert_eq!(page_size(300, 1, (40, 80), MAC, BUDGET_ONE).1, 80);
        // a lower budget cuts shorter pieces: 2,000,000 / (4 × 1472) = 339, 9 cells
        assert_eq!(page_size(95, 62, (16, 35), MAC, 2_000_000).1, 315);
        // a pane wider than the widest page: 400 columns give a page of 297.
        // On a Mac's cells that is 4,752 px, and a piece 13 lines tall
        let wide = page_size(400, 60, (16, 35), MAC, BUDGET_ONE);
        assert_eq!(wide, (2376, 13 * 35, 2.0));
        assert!(4 * 4752 * wide.1 as usize <= BUDGET_ONE);
        assert_eq!(page_size(300, 60, (16, 35), MAC, BUDGET_ONE), wide);
        assert_eq!(page_size(299, 60, (16, 35), MAC, BUDGET_ONE).0, 2368);
        // on a phone's, 7,425 px and 5 lines
        let (w, split_h, _) = page_size(400, 60, (25, 55), MAC, BUDGET_ONE);
        assert_eq!((w, split_h), (3712, 5 * 55));
        assert!(4 * 7425 * split_h as usize <= BUDGET_ONE);
        // and one of no size, or of any, is still a row of cells and a pane at most
        assert_eq!(page_size(95, 62, (16, 35), MAC, 1).1, 35);
        assert_eq!(page_size(95, 62, (16, 35), MAC, usize::MAX).1, 62 * 35);
    }

    #[test]
    fn the_page_is_297_columns_at_most_in_the_middle_of_the_pane() {
        // the pane's columns, the page's, and those left of its gutters
        for (cols, page, left) in [
            (0, 5, 0),
            (8, 5, 0),
            (95, 92, 0),
            (299, 296, 0),
            (300, 297, 0),
            (301, 297, 0),
            (302, 297, 1),
            (400, 297, 50),
            (u16::MAX, 297, 32617),
        ] {
            assert_eq!(
                (page_cols(cols, MAC), page_left(cols, MAC)),
                (page, left),
                "{cols}"
            );
        }
    }

    #[test]
    fn on_the_phone_one_column_of_paper_each_side() {
        assert_eq!(Device::Phone.gutters(), (1, 1));
        assert_eq!(Device::Mac.gutters(), (1, 2));
        // the pane's columns, the page's, and those left of its gutters
        for (cols, page, left) in [
            (0, 6, 0),
            (8, 6, 0),
            (44, 42, 0),
            (299, 297, 0),
            (300, 297, 0),
            (301, 297, 1),
            (400, 297, 50),
        ] {
            let phone = Device::Phone;
            assert_eq!(
                (page_cols(cols, phone), page_left(cols, phone)),
                (page, left),
                "{cols}"
            );
        }
        // the phone's pane, 44 × 18 cells of 25 × 55 px: 42 × 25 / 2 = 525 logical px
        let (w, split_h, scale) = page_size(44, 36, (25, 55), Device::Phone, BUDGET_ONE);
        assert_eq!((w, scale), (525, 2.0));
        // 9,000,000 / (4 × 1050) = 2142, down to whole cells: 38 rows, more
        // than the pane's 36, and the same with the keyboard up
        assert_eq!(split_h, 38 * 55);
        assert_eq!(
            page_size(44, 18, (25, 55), Device::Phone, BUDGET_ONE).1,
            2090
        );
        // the Mac holds them to the pane
        assert_eq!(page_size(44, 18, (25, 55), MAC, BUDGET_ONE).1, 18 * 55);
        // and still to a row of cells at least
        assert_eq!(page_size(44, 36, (25, 55), Device::Phone, 1).1, 55);
        // on the Mac's gutters the same pane gives a column less
        assert_eq!(page_size(44, 18, (25, 55), MAC, BUDGET_ONE).0, 512);
    }

    #[test]
    fn budgets_from_the_environment() {
        let from = |one: Option<&str>, all: Option<&str>| {
            Budgets::from_vars(|k| match k {
                "STET_BUDGET_ONE" => one.map(str::to_string),
                "STET_BUDGET_ALL" => all.map(str::to_string),
                _ => None,
            })
        };
        let default = Budgets {
            one: 9_000_000,
            all: 64 << 20,
        };
        assert_eq!(Budgets::default(), default);
        assert_eq!(from(None, None), (default, vec![]));
        // in bytes, each on its own
        let (b, bad) = from(Some("2000000"), Some(" 16777216\n"));
        assert_eq!((b.one, b.all), (2_000_000, 16 << 20));
        assert!(bad.is_empty(), "{bad:?}");
        assert_eq!(from(None, Some("1")).0, Budgets { all: 1, ..default });
        // an empty value is none
        assert_eq!(from(Some(""), Some(" ")), (default, vec![]));
        // 0 and what is no number keep the default, and say so
        let (b, bad) = from(Some("0"), Some("16M"));
        assert_eq!(b, default);
        assert_eq!(
            bad,
            [
                "STET_BUDGET_ONE=0 is not bytes: using 9000000",
                "STET_BUDGET_ALL=16M is not bytes: using 67108864"
            ]
        );
        for no in ["-1", "1.5", "1e6", "99999999999999999999999"] {
            let (b, bad) = from(Some(no), Some("5000000"));
            assert_eq!((b.one, b.all, bad.len()), (9_000_000, 5_000_000, 1), "{no}");
        }
    }
}

//! A frame: the rows on screen, each as its images or, until it has them,
//! its text, dimmed; the gutters' marks (`paintMarks` in `ui/rows.ts`); and
//! the bar on the bottom line (`drawBar` in `ui/app.ts`).
use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::style::{Color, Modifier, Style};
use ratatui_image::sliced::{SignedPosition, SlicedImage, SlicedProtocol};
use unicode_width::{UnicodeWidthChar, UnicodeWidthStr};

use crate::images::{Images, Placed, piece_name};
use crate::input::Mode;
use crate::page::Device;
use crate::page::{page_cols, page_left};
use crate::style::Colours;
use crate::view::View;

/// What the bar says when it has nothing else to say: the key hints, two
/// spaces between them.
pub const HINTS: &str = "}{ select  ⏎ quote  a note  zM outline  / search  p pdf  q quit";
/// The word at the right of the bar: a tap on it folds every section, or
/// opens them all.
pub const OUTLINE: &str = "outline";
/// The columns at the right of the bar that are the word's: its own, and
/// two to stand clear of the bar's text.
const OUTLINE_COLS: u16 = OUTLINE.len() as u16 + 2;
/// Where the next character of a prompt goes.
pub const CURSOR: char = '▏';
/// The selection bar, in the left gutter.
pub const SELECTED: &str = "▌";
/// A folded section, in the left gutter beside its head.
pub const FOLDED: &str = "▸";
/// An open section, while any is folded.
pub const OPEN: &str = "▾";
/// A block that changed on disk: amber, in the right gutter.
pub const CHANGED: (&str, Color) = ("▎", Color::Rgb(0xd8, 0x9a, 0x2b));
/// A block with a note: blue, after the changed mark.
pub const NOTED: (&str, Color) = ("●", Color::Rgb(0x3a, 0x6e, 0xa5));

/// A `#rrggbb` of the style, as the terminal's colour.
pub fn colour(hex: &str) -> Color {
    hex.parse().unwrap_or(Color::Reset)
}

/// The style's colours the terminal's cells take, for the page's mode: the
/// accent of the selection bar and the lit outline; on the phone, the paper
/// the page area is filled with and the muted colour of what is drawn on it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ink {
    pub accent: Color,
    pub paper: Color,
    pub muted: Color,
    /// The phone's bar's labels, while its image is not made.
    pub text: Color,
    /// The phone's bar's ground, as the style's image of it has.
    pub surface: Color,
}

impl Ink {
    pub fn of(colours: &Colours) -> Ink {
        Ink {
            accent: colour(&colours.accent),
            paper: colour(&colours.page),
            muted: colour(&colours.muted),
            text: colour(&colours.text),
            surface: colour(&colours.surface),
        }
    }
}

/// A button of the phone's bar: on the page the five that stand for keys,
/// while a line is typed the two that end it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Button {
    /// `{`
    Prev,
    /// `}`
    Next,
    /// `⏎`
    Quote,
    /// `a`
    Note,
    /// the word `outline`
    Outline,
    /// `p`
    Pdf,
    /// Esc
    Cancel,
    /// Enter: `send` for a note, `find` for a search
    Submit,
}

impl Button {
    pub fn label(self, mode: &Mode) -> &'static str {
        match self {
            Button::Prev => "↑",
            Button::Next => "↓",
            Button::Quote => "quote",
            Button::Note => "note",
            Button::Outline => OUTLINE,
            Button::Pdf => "pdf",
            Button::Cancel => "cancel",
            Button::Submit if matches!(mode, Mode::Search(..)) => "find",
            Button::Submit => "send",
        }
    }
}

/// The lines of the pane that are the bar, below the page.
pub const BAR: u16 = 1;
/// The columns of the phone's bar that are its two buttons while a line is
/// typed, at its right; the line typed has the rest.
pub const TYPING_BUTTONS: u16 = 18;

/// The phone's buttons for a bar `width` columns wide in `mode`, each with
/// its columns. On the page the five share every column, the ones left over
/// to the last; while a line is typed the two share the right
/// [`TYPING_BUTTONS`]. No column is between two: the bar's image draws its
/// hairlines inside the buttons'. None in a bar too narrow for a column
/// each.
pub fn buttons(width: u16, mode: &Mode) -> Vec<(std::ops::Range<u16>, Button)> {
    let (these, from): (&[Button], u16) = match mode {
        Mode::Normal { .. } => (
            &[
                Button::Prev,
                Button::Next,
                Button::Quote,
                Button::Note,
                Button::Outline,
                Button::Pdf,
            ],
            0,
        ),
        Mode::Prompt(..) | Mode::Search(..) => (
            &[Button::Cancel, Button::Submit],
            width.saturating_sub(TYPING_BUTTONS),
        ),
    };
    let n = these.len() as u16;
    let room = width - from;
    if room < n {
        return Vec::new();
    }
    let (each, over) = (room / n, room % n);
    let mut x = from;
    these
        .iter()
        .enumerate()
        .map(|(i, &b)| {
            let w = each + u16::from(i as u16 >= n - over);
            let at = x..x + w;
            x += w;
            (at, b)
        })
        .collect()
}

/// Each piece of each row that has its images, with the lines it takes. A
/// row hidden by a fold has none.
pub fn placed(view: &View) -> Vec<Placed<'_>> {
    let cell_h = u32::from(view.cell().1);
    let mut placed = Vec::new();
    for (i, v) in view.rows().iter().enumerate() {
        if !view.has_images(i) || view.hidden(i) {
            continue;
        }
        let mut top = view.row_top(i) as usize;
        for (n, (path, h)) in v.pieces.iter().enumerate() {
            let end = top + h.div_ceil(cell_h).max(1) as usize;
            placed.push(Placed {
                name: piece_name(&v.key, n),
                path,
                top,
                end,
            });
            top = end;
        }
    }
    placed
}

/// The columns of the bar of a pane `width` wide where a tap is one on
/// [`OUTLINE`], while the bar says `status` on the page: the last 9, or what
/// there is of them. None where the word is not drawn: in a pane too narrow
/// for it, and while a status too long to stand clear of it has the whole
/// bar.
pub fn outline_zone(width: u16, status: &str) -> std::ops::Range<u16> {
    let room = usize::from(width.saturating_sub(OUTLINE_COLS));
    if usize::from(width) < OUTLINE.len() || status_line(status).width() > room {
        return 0..0;
    }
    width.saturating_sub(OUTLINE_COLS)..width
}

/// A status as the bar says it: on one line.
fn status_line(status: &str) -> String {
    status.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The hints that fit whole in `width` columns, from the first.
fn hints(width: usize) -> &'static str {
    let mut end = 0;
    for (at, _) in HINTS.match_indices("  ").chain([(HINTS.len(), "")]) {
        if HINTS[..at].width() > width {
            break;
        }
        end = at;
    }
    &HINTS[..end]
}

/// The bar's line, `width` columns of it, and whether it is dimmed: the
/// prompt or the search being typed, else the status, else the key hints
/// that fit whole. A line being typed keeps its end in sight; a status
/// longer than `width` is cut by who draws it.
pub fn bar_text(mode: &Mode, status: &str, width: usize) -> (String, bool) {
    let typed = |label: String, text: &str| {
        let room = width.saturating_sub(label.width() + 1);
        (format!("{label}{}{CURSOR}", tail(text, room)), false)
    };
    match mode {
        Mode::Prompt(kind, text) => typed(format!("{}: ", kind.label()), text),
        Mode::Search(back, text) => typed(if *back { "?" } else { "/" }.to_string(), text),
        Mode::Normal { .. } if !status.is_empty() => (status_line(status), true),
        Mode::Normal { .. } => (hints(width).to_string(), true),
    }
}

/// The end of `text` that fits in `width` columns.
fn tail(text: &str, width: usize) -> &str {
    let mut used = 0;
    let mut from = text.len();
    for (at, c) in text.char_indices().rev() {
        used += c.width().unwrap_or(0);
        if used > width {
            break;
        }
        from = at;
    }
    &text[from..]
}

/// The marker of `STET_MARK`: the pane's top left cell as a solid block of
/// `rgb`, over whatever is there. It is text, so it reaches a remote screen
/// as text does, in the frame that carries it.
pub fn mark(f: &mut Frame, (r, g, b): (u8, u8, u8)) {
    let area = f.area();
    if area.width == 0 || area.height == 0 {
        return;
    }
    let colour = Color::Rgb(r, g, b);
    if let Some(cell) = f.buffer_mut().cell_mut((area.x, area.y)) {
        cell.set_symbol("█").set_fg(colour).set_bg(colour);
    }
}

/// Draws the pane: the page on all but the last line, the bar on that. `view`
/// is as tall as the page. `placed` is [`placed`] of `view`; returned are the
/// pieces whose images were drawn, which the caller tells [`Images::sent`].
/// On the phone the bar is `bar_image` once it is made, and a status shows
/// over the page's last line, not in the bar.
#[allow(clippy::too_many_arguments)]
pub fn frame<'a>(
    f: &mut Frame,
    view: &View,
    images: &Images,
    placed: &'a [Placed<'a>],
    mode: &Mode,
    status: &str,
    ink: Ink,
    bar_image: Option<(&SlicedProtocol, u16)>,
) -> Vec<&'a str> {
    let area = f.area();
    // the page and its gutters: in the middle of a pane wider than they are
    let device = view.device();
    let (gutter_l, gutter_r) = device.gutters();
    let left = page_left(area.width, device);
    let page = Rect {
        x: area.x + left,
        width: (page_cols(area.width, device) + gutter_l + gutter_r).min(area.width - left),
        height: area.height.saturating_sub(BAR),
        ..area
    };
    // on the phone the page and its gutters are paper, to the bar
    let paper = (device == Device::Phone).then_some(ink);
    if let Some(ink) = paper {
        f.buffer_mut()
            .set_style(page, Style::default().bg(ink.paper));
    }
    let drawn = rows(f, page, view, images, placed, paper);
    marks(f, page, view, ink.accent, paper);
    if let Some(ink) = paper {
        overlay(f, page, mode, status, ink);
    }
    match device {
        Device::Mac if area.height > 0 => bar(f, area, mode, status, view.outline(), ink.accent),
        Device::Phone if area.height > 0 => {
            phone_bar(f, area, mode, status, view.outline(), ink, bar_image)
        }
        _ => {}
    }
    drawn
}

/// The rows on screen, in `page`. A row's stand-in text is dimmed, or on
/// `paper` in its muted colour.
fn rows<'a>(
    f: &mut Frame,
    page: Rect,
    view: &View,
    images: &Images,
    placed: &'a [Placed<'a>],
    paper: Option<Ink>,
) -> Vec<&'a str> {
    let dim = match paper {
        Some(ink) => Style::default().fg(ink.muted),
        None => Style::default().add_modifier(Modifier::DIM),
    };
    let (top, vh) = (view.top() as usize, usize::from(page.height));
    let (gutter_l, gutter_r) = view.device().gutters();
    let width = usize::from(page.width.saturating_sub(gutter_l + gutter_r));
    let on_screen = |a: usize, b: usize| b > top && a < top + vh;
    // lines a..b of the page, as the text of row `ix`, which starts on `start`
    let text = |f: &mut Frame, ix: usize, start: usize, a: usize, b: usize| {
        let lines = view.lines(ix);
        for line in a.max(top)..b.min(top + vh) {
            if let Some(s) = lines.get(line - start) {
                let (x, y) = (page.x + 1, page.y + (line - top) as u16);
                f.buffer_mut().set_stringn(x, y, s, width, dim);
            }
        }
    };
    // the pieces whose images this frame draws
    let mut drawn: Vec<&str> = Vec::new();
    let mut pieces = placed.iter().peekable();
    for (ix, _, h) in view.visible() {
        let start = view.row_top(ix) as usize;
        let end = start + usize::from(h);
        if !view.has_images(ix) {
            text(f, ix, start, start, end);
            continue;
        }
        // `placed` is in the page's order: past the rows above
        while pieces.next_if(|p| p.top < start).is_some() {}
        while let Some(p) = pieces.next_if(|p| p.end <= end) {
            if !on_screen(p.top, p.end) {
                continue;
            }
            match images.get(&p.name) {
                Some(protocol) => {
                    let y = p.top as i64 - top as i64;
                    let at = SignedPosition::from((1, y as i16));
                    f.render_widget(SlicedImage::new(protocol, at), page);
                    drawn.push(&p.name);
                }
                // its text, where the image would be
                None => text(f, ix, start, p.top, p.end),
            }
        }
    }
    drawn
}

/// The gutters: the selection bar down the left of the selected row, the
/// changed mark down the right of a changed one, and the noted mark after
/// it, once, on the row's first line. The head of a folded section has its
/// hidden rows' marks too. On the first line of a head with a fold mark,
/// the left gutter has the mark: dimmed, or when the row is selected in the
/// bar's colour and in its place. On `paper`, the phone's, the fold marks
/// are in its muted colour, and there are no changed or noted marks.
fn marks(f: &mut Frame, page: Rect, view: &View, accent: Color, paper: Option<Ink>) {
    let (gutter_l, gutter_r) = view.device().gutters();
    if page.width < gutter_l + gutter_r {
        return;
    }
    let (changed_x, noted_x) = (page.x + page.width - 2, page.x + page.width - 1);
    let dim = match paper {
        Some(ink) => Style::default().fg(ink.muted),
        None => Style::default().add_modifier(Modifier::DIM),
    };
    let buf = f.buffer_mut();
    for (ix, y, h) in view.visible() {
        let (changed, noted) = match paper {
            Some(_) => (false, false),
            None => view.marks(ix),
        };
        let selected = view.selected() == Some(ix);
        let fold = view
            .fold_mark(ix)
            .map(|folded| if folded { FOLDED } else { OPEN });
        if !(selected || changed || noted || fold.is_some()) {
            continue;
        }
        let end = (y + i32::from(h)).min(i32::from(page.height));
        for line in y.max(0)..end {
            let at = page.y + line as u16;
            match (fold.filter(|_| line == y), selected) {
                (Some(mark), true) => buf.set_string(page.x, at, mark, Style::default().fg(accent)),
                (Some(mark), false) => buf.set_string(page.x, at, mark, dim),
                (None, true) => buf.set_string(page.x, at, SELECTED, Style::default().fg(accent)),
                (None, false) => {}
            }
            if changed {
                buf.set_string(changed_x, at, CHANGED.0, Style::default().fg(CHANGED.1));
            }
            if noted && line == y {
                buf.set_string(noted_x, at, NOTED.0, Style::default().fg(NOTED.1));
            }
        }
    }
}

/// On the phone, what stet has to say, over the page's last line: on the
/// paper, in the muted colour, from the column the text starts at. The cells
/// under it are the page's again in the next frame without it; their images
/// were never let go, so nothing is sent again. A line being typed is in the
/// bar, and says nothing here.
fn overlay(f: &mut Frame, page: Rect, mode: &Mode, status: &str, ink: Ink) {
    if status.is_empty() || page.height == 0 || !matches!(mode, Mode::Normal { .. }) {
        return;
    }
    let y = page.y + page.height - 1;
    let style = Style::default().bg(ink.paper).fg(ink.muted);
    let buf = f.buffer_mut();
    buf.set_style(
        Rect {
            y,
            height: 1,
            ..page
        },
        style,
    );
    // past the left gutter, where the page's text starts
    let width = usize::from(page.width.saturating_sub(2));
    buf.set_stringn(page.x + 1, y, status_line(status), width, style);
}

/// The phone's bar, on the last line of `area`, on the page's paper: the
/// bar's image from column `x` of `bar_image`, the style's typesetting of the
/// buttons; until it is made, each button's label in the style's `text`,
/// centred in its columns (the lit outline's in the accent). While a line is
/// typed, that line is left of the two buttons, as text.
fn phone_bar(
    f: &mut Frame,
    area: Rect,
    mode: &Mode,
    status: &str,
    outline: bool,
    ink: Ink,
    bar_image: Option<(&SlicedProtocol, u16)>,
) {
    let y = area.y + area.height - 1;
    let line = Rect {
        y,
        height: 1,
        ..area
    };
    let paper = Style::default().bg(ink.surface).fg(ink.text);
    f.buffer_mut().set_style(line, paper);
    let buttons = buttons(area.width, mode);
    if !matches!(mode, Mode::Normal { .. }) {
        let width = buttons.first().map_or(area.width, |(at, _)| at.start);
        // a column clear of the buttons
        let width = usize::from(width.saturating_sub(1));
        let typed = bar_text(mode, status, width).0;
        f.buffer_mut().set_stringn(area.x, y, typed, width, paper);
    }
    if let Some((protocol, x)) = bar_image {
        let at = Rect {
            x: area.x + x,
            width: area.width.saturating_sub(x),
            ..line
        };
        f.render_widget(SlicedImage::new(protocol, SignedPosition::from((0, 0))), at);
        return;
    }
    let buf = f.buffer_mut();
    for (at, b) in &buttons {
        let label = b.label(mode);
        let w = (label.width() as u16).min(at.end - at.start);
        let x = at.start + (at.end - at.start - w) / 2;
        let style = match (b, outline) {
            (Button::Outline, true) => paper.fg(ink.accent),
            _ => paper,
        };
        buf.set_stringn(area.x + x, y, label, usize::from(w), style);
    }
}

/// The bar, on the last line of `area`. On the page it ends in [`OUTLINE`]:
/// dimmed, or in the `accent` colour while the page is its `outline`; the
/// bar's text stops short of the word's columns. Where the word has no
/// place ([`outline_zone`]) the text has the whole bar. The first key of a
/// two-key binding shows left of the word, or with no word in the bar's
/// last column, as vim's showcmd does.
fn bar(f: &mut Frame, area: Rect, mode: &Mode, status: &str, outline: bool, accent: Color) {
    let y = area.y + area.height - 1;
    let dimmed = Style::default().add_modifier(Modifier::DIM);
    let (on_page, pending) = match mode {
        Mode::Normal { pending } => (true, *pending),
        _ => (false, None),
    };
    let word = on_page && !outline_zone(area.width, status).is_empty();
    // a pending key is in the word's clear columns; with no word it takes
    // the last column, and one to stand clear
    let kept = match (word, pending) {
        (true, _) => OUTLINE_COLS,
        (false, Some(_)) => 2,
        (false, None) => 0,
    };
    let width = usize::from(area.width.saturating_sub(kept));
    let (line, dim) = bar_text(mode, status, width);
    let style = if dim { dimmed } else { Style::default() };
    let buf = f.buffer_mut();
    buf.set_stringn(area.x, y, line, width, style);
    let word_x = area.width.saturating_sub(OUTLINE.len() as u16);
    if word {
        let style = if outline {
            Style::default().fg(accent)
        } else {
            dimmed
        };
        buf.set_string(area.x + word_x, y, OUTLINE, style);
    }
    // in a pane with no column left of the word, the key is not shown
    let key_x = if word {
        word_x.checked_sub(1)
    } else {
        area.width.checked_sub(1)
    };
    if let (Some(key), Some(x)) = (pending, key_x) {
        buf.set_string(area.x + x, y, key.to_string(), Style::default());
    }
}

#[cfg(test)]
mod tests {
    use ratatui::Terminal;
    use ratatui::backend::TestBackend;
    use ratatui::buffer::Buffer;
    use ratatui_image::picker::{Picker, ProtocolType};

    use super::*;
    use crate::images::Trouble;
    use crate::input::NoteKind;
    use crate::review::PREVIEW_HINT;
    use crate::view::RowView;

    /// The Mac's bar.
    const BAR: u16 = 1;
    const ACCENT: Color = Color::Rgb(0x8a, 0x33, 0x24);
    const PAPER: Color = Color::Rgb(0xfb, 0xf8, 0xf1);
    const MUTED: Color = Color::Rgb(0x6b, 0x66, 0x5e);
    const TEXT: Color = Color::Rgb(0x1f, 0x1d, 0x1a);
    const SURFACE: Color = Color::Rgb(0xef, 0xe9, 0xdd);
    const INK: Ink = Ink {
        accent: ACCENT,
        paper: PAPER,
        muted: MUTED,
        text: TEXT,
        surface: SURFACE,
    };

    fn row(id: &str, text: &str) -> RowView {
        RowView {
            id: id.to_string(),
            key: format!("k{id}"),
            kind: "flow".to_string(),
            heading: String::new(),
            text: text.to_string(),
            pieces: Vec::new(),
            changed: false,
            noted: false,
        }
    }

    /// A view of `rows` in a pane of `cols` × `lines`, the bar included.
    fn view(rows: Vec<RowView>, cols: u16, lines: u16) -> View {
        let mut view = View::new((0, 0), cols, lines - BAR);
        view.set_rows(rows);
        view
    }

    #[test]
    fn the_marker_is_the_top_left_cell_and_no_other() {
        let mut terminal = Terminal::new(TestBackend::new(6, 3)).unwrap();
        terminal
            .draw(|f| {
                f.buffer_mut().set_string(0, 0, "abcdef", Style::default());
                mark(f, (0, 255, 0));
            })
            .unwrap();
        let buffer = terminal.backend().buffer();
        let green = Color::Rgb(0, 255, 0);
        let cell = &buffer[(0, 0)];
        assert_eq!((cell.symbol(), cell.fg, cell.bg), ("█", green, green));
        // the cell beside it is as it was
        assert_eq!(buffer[(1, 0)].symbol(), "b");
        assert_ne!(buffer[(1, 0)].bg, green);
    }

    /// The frame of `view` in a pane of `cols` × `lines`.
    fn draw(view: &View, mode: &Mode, status: &str, cols: u16, lines: u16) -> Buffer {
        let mut terminal = Terminal::new(TestBackend::new(cols, lines)).unwrap();
        let images = Images::new(0);
        let placed = placed(view);
        terminal
            .draw(|f| {
                let drawn = frame(f, view, &images, &placed, mode, status, INK, None);
                assert!(drawn.is_empty());
            })
            .unwrap();
        terminal.backend().buffer().clone()
    }

    /// Line `y` of the buffer, as text.
    fn line(buf: &Buffer, y: u16) -> String {
        (0..buf.area.width)
            .map(|x| buf[(x, y)].symbol())
            .collect::<String>()
    }

    #[test]
    fn standin_when_no_image() {
        let v = view(vec![row("a", "alpha beta"), row("b", "gamma")], 40, 10);
        let buf = draw(&v, &Mode::default(), "", 40, 10);
        // the text starts after the selection gutter
        assert_eq!(line(&buf, 0).trim_end(), " alpha beta");
        assert_eq!(line(&buf, 1).trim_end(), "");
        assert_eq!(line(&buf, 2).trim_end(), " gamma");
        for x in 1..=10 {
            assert!(buf[(x, 0)].modifier.contains(Modifier::DIM), "column {x}");
        }
    }

    /// A row of two pieces, 7 lines and 3, with the text of the next row
    /// under it, scrolled 5 lines: the way from the pieces' heights in px
    /// to the placeholder cells, through `View::height`, `placed`,
    /// `Images::window` and `rows`.
    #[test]
    fn image_row_scrolled() {
        const CELL: (u16, u16) = (4, 8);
        let dir = std::env::temp_dir().join(format!("stet-rs-draw-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        // 20 columns: 17 of page, 68 px. Neither height is whole cells.
        let piece = |name: &str, h: u32| {
            let path = dir.join(name);
            image::RgbaImage::new(68, h).save(&path).unwrap();
            (path, h)
        };
        let mut pictured = row("a", "pictured");
        pictured.pieces = vec![piece("0.png", 6 * 8 + 1), piece("1.png", 2 * 8 + 5)];
        let mut v = View::new(CELL, 20, 8 - BAR);
        v.set_rows(vec![pictured, row("b", "after"), row("c", "last")]);
        v.scroll_by(5);
        assert_eq!(v.top(), 5);

        // view.rs, draw.rs and images.rs each count a piece's lines: the same
        let placed = placed(&v);
        let lines: Vec<(usize, usize)> = placed.iter().map(|p| (p.top, p.end)).collect();
        assert_eq!(lines, [(0, 7), (7, 10)]);
        assert_eq!((v.height(0), v.row_top(1)), (10, 10));
        let mut picker = Picker::halfblocks();
        picker.set_protocol_type(ProtocolType::Kitty);
        picker.set_font_size(CELL.into());
        let mut images = Images::new(usize::MAX);
        let mut out = Vec::new();
        let trouble = images.window(&placed, 5, 7, v.page_cols(), CELL, &picker, &mut out);
        assert_eq!(trouble, Trouble::default());
        let of = |n: usize| images.get(&placed[n].name).unwrap();
        assert_eq!((of(0).size().height, of(1).size().height), (7, 3));

        let mut terminal = Terminal::new(TestBackend::new(20, 8)).unwrap();
        terminal
            .draw(|f| {
                let drawn = frame(f, &v, &images, &placed, &Mode::default(), "", INK, None);
                assert_eq!(drawn, ["ka-0", "ka-1"]);
            })
            .unwrap();
        let buf = terminal.backend().buffer();
        // The first cell of a line of an image: the placeholder, then which
        // row of the image it is, as kitty's diacritic for that number.
        const ROWS: [char; 7] = [
            '\u{305}', '\u{30D}', '\u{30E}', '\u{310}', '\u{312}', '\u{33D}', '\u{33E}',
        ];
        let colour = |n: usize| {
            let [_, r, g, b] = of(n).kitty_id().unwrap().to_be_bytes();
            Color::Rgb(r, g, b)
        };
        // lines 0-1 are rows 5 and 6 of piece 0, lines 2-4 rows 0-2 of piece 1
        for (y, (n, image_row)) in [(0, 5), (0, 6), (1, 0), (1, 1), (1, 2)].iter().enumerate() {
            let y = y as u16;
            let symbol = buf[(1, y)].symbol();
            let (_, after) = symbol.split_once('\u{10EEEE}').expect("a placeholder");
            assert_eq!(after.chars().next(), Some(ROWS[*image_row]), "line {y}");
            // the image is the page's width, and out of the gutters
            for x in 1..=17 {
                assert!(buf[(x, y)].symbol().contains('\u{10EEEE}'), "{x},{y}");
                assert_eq!(buf[(x, y)].fg, colour(*n), "{x},{y}");
            }
            for x in [0, 18, 19] {
                assert_eq!(buf[(x, y)].symbol(), " ", "{x},{y}");
            }
        }
        // then the next row's text, and the bar
        assert_eq!(line(buf, 5).trim_end(), " after");
        assert_eq!(line(buf, 6).trim_end(), "");
        assert_eq!(line(buf, 7), "}{ select    outline");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn standin_keeps_out_of_the_gutters_and_the_bar() {
        // 12 columns: 9 of page; 4 lines: 3 of page
        let v = view(
            vec![row("a", "abcdefghijklmnopqrstuvwxyz0123456789")],
            12,
            4,
        );
        let buf = draw(&v, &Mode::default(), "", 12, 4);
        assert_eq!(line(&buf, 0), " abcdefghi  ");
        assert_eq!(line(&buf, 1), " jklmnopqr  ");
        assert_eq!(line(&buf, 2), " stuvwxyz0  ");
        // the fourth line of the text is under the bar, which has room for
        // no hint
        assert_eq!(line(&buf, 3), "     outline");
    }

    /// `view` as the phone shows it.
    fn on_phone(mut v: View, cols: u16, lines: u16) -> View {
        v.resize((0, 0), cols, lines - BAR, Device::Phone);
        v
    }

    #[test]
    fn on_the_phone_the_page_is_the_pane_less_two_columns() {
        let text = "abcdefghijklmnopqrstuvwxyz0123456789";
        let v = on_phone(view(vec![row("a", text)], 12, 5), 12, 5);
        assert_eq!(v.page_cols(), 10);
        let buf = draw(&v, &Mode::default(), "", 12, 5);
        // the text is wrapped to 10 columns, between one column each side
        assert_eq!(line(&buf, 0), " abcdefghij ");
        assert_eq!(line(&buf, 1), " klmnopqrst ");
        assert_eq!(line(&buf, 2), " uvwxyz0123 ");
        // and back on the Mac, to 9 again
        let mut v = v;
        v.resize((0, 0), 12, 3, Device::Mac);
        assert_eq!(v.page_cols(), 9);
        assert_eq!(v.lines(0)[0], "abcdefghi");
    }

    #[test]
    fn on_the_phone_a_wide_page_is_in_the_middle_of_its_pane() {
        let v = on_phone(view(vec![row("a", "alpha")], 401, 4), 401, 4);
        assert_eq!(v.page_cols(), 297);
        let buf = draw(&v, &Mode::default(), "", 401, 4);
        // 51 columns, the gutter, then the text
        assert_eq!(line(&buf, 0).trim_end(), format!("{}alpha", " ".repeat(52)));
    }

    #[test]
    fn marks() {
        let mut first = row("a", "alpha\nbeta");
        (first.changed, first.noted) = (true, true);
        let mut v = view(vec![first, row("b", "gamma")], 40, 10);
        v.select(Some(0));
        let buf = draw(&v, &Mode::default(), "", 40, 10);
        assert_eq!(buf[(0, 0)].symbol(), "▌");
        assert_eq!(buf[(38, 0)].symbol(), "▎");
        assert_eq!(buf[(39, 0)].symbol(), "●");
        assert_eq!(buf[(0, 0)].fg, ACCENT);
        assert_eq!(buf[(38, 0)].fg, CHANGED.1);
        assert_eq!(buf[(39, 0)].fg, NOTED.1);
        // the bars run down the row (two lines of text and the blank one);
        // the noted mark is there once
        for y in 1..3 {
            assert_eq!(buf[(0, y)].symbol(), "▌", "line {y}");
            assert_eq!(buf[(38, y)].symbol(), "▎", "line {y}");
            assert_eq!(buf[(39, y)].symbol(), " ", "line {y}");
        }
        // the next row has none
        for x in [0, 38, 39] {
            assert_eq!(buf[(x, 3)].symbol(), " ", "column {x}");
        }
    }

    /// A pane of 400 columns: the page is 297 of them, in the middle, its
    /// gutters beside it. 50 columns are left of them and 50 right.
    #[test]
    fn a_page_narrower_than_its_pane_is_in_the_middle() {
        let text = "x".repeat(298);
        let mut first = row("a", &text);
        (first.changed, first.noted) = (true, true);
        let mut v = view(vec![first, row("b", "gamma")], 400, 10);
        assert_eq!((v.page_cols(), v.lines(0).len()), (297, 2));
        v.select(Some(0));
        let buf = draw(&v, &Mode::default(), "", 400, 10);
        let blank = |n: usize| " ".repeat(n);
        assert_eq!(
            line(&buf, 0),
            format!("{}▌{}▎●{}", blank(50), "x".repeat(297), blank(50))
        );
        assert_eq!(
            line(&buf, 1),
            format!("{}▌x{}▎{}", blank(50), blank(296), blank(51))
        );
        assert_eq!(line(&buf, 3).trim_end(), format!("{} gamma", blank(50)));
        // the bar is the pane's
        assert!(line(&buf, 9).starts_with(HINTS));
    }

    /// The same pane, with an image: it is the page's 297 columns, the most
    /// kitty's placeholders can show, from the column after the selection
    /// gutter's.
    #[test]
    fn an_image_in_a_pane_wider_than_the_page() {
        const CELL: (u16, u16) = (2, 4);
        let dir = std::env::temp_dir().join(format!("stet-rs-draw-wide-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("0.png");
        image::RgbaImage::new(594, 8).save(&path).unwrap();
        let mut pictured = row("a", "pictured");
        pictured.pieces = vec![(path, 8)];
        let mut v = View::new(CELL, 400, 6 - BAR);
        v.set_rows(vec![pictured]);
        let placed = placed(&v);
        let mut picker = Picker::halfblocks();
        picker.set_protocol_type(ProtocolType::Kitty);
        picker.set_font_size(CELL.into());
        let mut images = Images::new(usize::MAX);
        let mut out = Vec::new();
        let trouble = images.window(&placed, 0, 5, v.page_cols(), CELL, &picker, &mut out);
        assert_eq!(trouble, Trouble::default());
        let size = images.get(&placed[0].name).unwrap().size();
        assert_eq!((size.width, size.height), (297, 2));
        let mut terminal = Terminal::new(TestBackend::new(400, 6)).unwrap();
        terminal
            .draw(|f| {
                let drawn = frame(f, &v, &images, &placed, &Mode::default(), "", INK, None);
                assert_eq!(drawn, ["ka-0"]);
            })
            .unwrap();
        let buf = terminal.backend().buffer();
        for y in 0..2 {
            for x in 0..400 {
                let image = buf[(x, y)].symbol().contains('\u{10EEEE}');
                assert_eq!(image, (51..348).contains(&x), "{x},{y}");
            }
        }
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn marks_stop_at_the_bar() {
        let mut only = row("a", "one\ntwo\nthree\nfour\nfive\nsix");
        only.changed = true;
        let mut v = view(vec![only], 60, 4);
        v.select(Some(0));
        v.scroll_by(1);
        let buf = draw(&v, &Mode::default(), "", 60, 4);
        assert_eq!(line(&buf, 0), format!("▌two{}▎ ", " ".repeat(54)));
        assert_eq!(buf[(0, 2)].symbol(), "▌");
        assert!(line(&buf, 3).starts_with("}{ select  "));
    }

    #[test]
    fn bar_hints() {
        let v = view(vec![row("a", "alpha")], 80, 10);
        let buf = draw(&v, &Mode::default(), "", 80, 10);
        assert!(
            line(&buf, 9)
                .starts_with("}{ select  ⏎ quote  a note  zM outline  / search  p pdf  q quit "),
            "{:?}",
            line(&buf, 9)
        );
        assert!(buf[(0, 9)].modifier.contains(Modifier::DIM));
        // 63 columns, and 9 for the word at the right: a pane of 72 has
        // them all, and one of 71 not the last
        assert_eq!(HINTS.width(), 63);
        let buf = draw(&v, &Mode::default(), "", 72, 10);
        assert_eq!(line(&buf, 9), format!("{HINTS}  outline"));
        let buf = draw(&v, &Mode::default(), "", 71, 10);
        assert_eq!(
            line(&buf, 9).trim_end(),
            format!("{}{}outline", &HINTS[..HINTS.len() - 8], " ".repeat(9))
        );
    }

    #[test]
    fn a_phone_s_bar_has_whole_hints_only() {
        let v = view(vec![row("a", "alpha")], 44, 10);
        let buf = draw(&v, &Mode::default(), "", 44, 10);
        // 35 columns for the hints: the fourth would be cut
        assert_eq!(
            line(&buf, 9),
            format!("{}{}outline", "}{ select  ⏎ quote  a note", " ".repeat(11))
        );
    }

    #[test]
    fn hints_fit_whole() {
        assert_eq!(hints(63), HINTS);
        assert_eq!(hints(usize::MAX), HINTS);
        assert_eq!(
            hints(62),
            "}{ select  ⏎ quote  a note  zM outline  / search  p pdf"
        );
        assert_eq!(
            hints(54),
            "}{ select  ⏎ quote  a note  zM outline  / search"
        );
        assert_eq!(hints(18), "}{ select  ⏎ quote");
        assert_eq!(hints(17), "}{ select");
        assert_eq!(hints(9), "}{ select");
        assert_eq!(hints(8), "");
        assert_eq!(hints(0), "");
    }

    #[test]
    fn bar_ends_in_outline() {
        let mut v = view(sections(), 40, 12);
        let buf = draw(&v, &Mode::default(), "", 40, 12);
        assert!(
            line(&buf, 11).ends_with("  outline"),
            "{:?}",
            line(&buf, 11)
        );
        // the page open: dimmed
        for x in 33..40 {
            assert!(buf[(x, 11)].modifier.contains(Modifier::DIM), "column {x}");
            assert_eq!(buf[(x, 11)].fg, Color::Reset, "column {x}");
        }
        // the outline: in the accent colour
        assert!(v.fold_all(true));
        let buf = draw(&v, &Mode::default(), "", 40, 12);
        assert!(line(&buf, 11).ends_with("  outline"));
        for x in 33..40 {
            assert!(!buf[(x, 11)].modifier.contains(Modifier::DIM), "column {x}");
            assert_eq!(buf[(x, 11)].fg, ACCENT, "column {x}");
        }
        // and with a status in the bar
        let buf = draw(&v, &Mode::default(), "a status", 40, 12);
        assert_eq!(line(&buf, 11), format!("a status{}outline", " ".repeat(25)));
    }

    #[test]
    fn bar_text_stands_clear_of_outline() {
        let v = view(vec![row("a", "alpha")], 40, 10);
        // a status that fits in the bar less the word's 9 columns
        let status = "x".repeat(31);
        let buf = draw(&v, &Mode::default(), &status, 40, 10);
        assert_eq!(line(&buf, 9), format!("{status}  outline"));
        // a prompt and a search have the whole bar, and no word
        let prompt = Mode::Prompt(NoteKind::Comment, "y".repeat(60));
        let buf = draw(&v, &prompt, "", 40, 10);
        assert_eq!(line(&buf, 9), format!("comment: {}▏", "y".repeat(30)));
        let search = Mode::Search(false, String::new());
        let buf = draw(&v, &search, "", 40, 10);
        assert_eq!(line(&buf, 9).trim_end(), "/▏");
    }

    #[test]
    fn a_status_too_long_for_the_word_has_the_whole_bar() {
        let v = view(vec![row("a", "alpha")], 40, 10);
        // a column more than fits beside the word
        let status = "x".repeat(32);
        let buf = draw(&v, &Mode::default(), &status, 40, 10);
        assert_eq!(line(&buf, 9).trim_end(), status);
        // longer than the bar, it is cut at the bar's end
        let buf = draw(&v, &Mode::default(), &"x".repeat(60), 40, 10);
        assert_eq!(line(&buf, 9), "x".repeat(40));
        // a phone's 44 columns: the hints of the review are whole
        let v = view(vec![row("a", "alpha")], 44, 10);
        for status in [PREVIEW_HINT, "select a block first: tap it, or } {"] {
            let buf = draw(&v, &Mode::default(), status, 44, 10);
            assert_eq!(line(&buf, 9).trim_end(), status);
            assert!(!line(&buf, 9).contains(OUTLINE));
            assert!(outline_zone(44, status).is_empty());
        }
        // a short one leaves the word
        let status = "outline: zR opens all";
        let buf = draw(&v, &Mode::default(), status, 44, 10);
        assert_eq!(line(&buf, 9), format!("{status}{}outline", " ".repeat(16)));
        assert_eq!(outline_zone(44, status), 35..44);
        // the width is of the status as the bar says it
        assert_eq!(outline_zone(40, &format!("{}  \n", "x".repeat(31))), 31..40);
    }

    #[test]
    fn outline_zone_is_the_last_nine_columns() {
        assert_eq!(outline_zone(40, ""), 31..40);
        assert_eq!(outline_zone(9, ""), 0..9);
        // narrower, the zone is what there is of the bar
        assert_eq!(outline_zone(8, ""), 0..8);
        // and none where the word is not drawn
        assert!(outline_zone(6, "").is_empty());
        assert!(outline_zone(0, "").is_empty());
        let v = view(vec![row("a", "alpha")], 8, 4);
        let buf = draw(&v, &Mode::default(), "", 7, 4);
        assert_eq!(line(&buf, 3), "outline");
        let buf = draw(&v, &Mode::default(), "", 6, 4);
        assert_eq!(line(&buf, 3), "      ");
    }

    #[test]
    fn bar_shows_the_status_instead_of_the_hints() {
        let v = view(vec![row("a", "alpha")], 60, 10);
        let buf = draw(&v, &Mode::default(), "search  wrapped\n", 60, 10);
        assert_eq!(
            line(&buf, 9),
            format!("search wrapped{}outline", " ".repeat(39))
        );
        assert!(buf[(0, 9)].modifier.contains(Modifier::DIM));
    }

    #[test]
    fn bar_shows_the_prompt_and_the_search() {
        let v = view(vec![row("a", "alpha")], 60, 10);
        let prompt = Mode::Prompt(NoteKind::Comment, "too long".to_string());
        // a prompt comes before a status
        let buf = draw(&v, &prompt, "a status", 60, 10);
        assert_eq!(line(&buf, 9).trim_end(), "comment: too long▏");
        assert!(!buf[(0, 9)].modifier.contains(Modifier::DIM));
        let revise = Mode::Prompt(NoteKind::Revise, String::new());
        assert_eq!(bar_text(&revise, "", 60).0, "revise: ▏");
        let search = |back| Mode::Search(back, "Tufte".to_string());
        assert_eq!(bar_text(&search(false), "", 60).0, "/Tufte▏");
        assert_eq!(bar_text(&search(true), "", 60).0, "?Tufte▏");
        // a line longer than the pane keeps its end, and the cursor, in sight
        let long = Mode::Prompt(NoteKind::Question, "abcdefghijklmnop".to_string());
        assert_eq!(bar_text(&long, "", 16).0, "question: lmnop▏");
        let buf = draw(&v, &long, "", 16, 10);
        assert_eq!(line(&buf, 9), "question: lmnop▏");
    }

    #[test]
    fn bar_shows_a_pending_key() {
        let v = view(vec![row("a", "alpha")], 60, 10);
        let mode = Mode::Normal { pending: Some('g') };
        let buf = draw(&v, &mode, "", 60, 10);
        // in the clear column left of the word, which is whole
        assert!(line(&buf, 9).ends_with(" goutline"), "{:?}", line(&buf, 9));
        assert!(!buf[(52, 9)].modifier.contains(Modifier::DIM));
        assert!(line(&buf, 9).starts_with("}{ select  "));
        // nor is it in the outline's colour
        let mut v = view(sections(), 60, 10);
        assert!(v.fold_all(true));
        let buf = draw(&v, &mode, "", 60, 10);
        assert_eq!(buf[(52, 9)].symbol(), "g");
        assert_eq!((buf[(52, 9)].fg, buf[(53, 9)].fg), (Color::Reset, ACCENT));
        // with no word, it is in the bar's last column, the text clear of it
        let status = "x".repeat(60);
        let buf = draw(&v, &mode, &status, 60, 10);
        assert_eq!(line(&buf, 9), format!("{} g", "x".repeat(58)));
        // a pane with no column left of the word shows the word
        let buf = draw(&v, &mode, "", 7, 10);
        assert_eq!(line(&buf, 9), "outline");
    }

    #[test]
    fn tail_is_by_columns() {
        assert_eq!(tail("abc", 5), "abc");
        assert_eq!(tail("abcdef", 3), "def");
        assert_eq!(tail("abc", 0), "");
        // a wide character that does not fit whole is left out
        assert_eq!(tail("a日本", 3), "本");
        assert_eq!(tail("a日本", 4), "日本");
    }

    #[test]
    fn a_pane_too_small_to_draw_in_is_not_a_panic() {
        let v = view(vec![row("a", "alpha")], 8, 2);
        for (cols, lines) in [(1, 1), (2, 2), (3, 1)] {
            draw(&v, &Mode::default(), "", cols, lines);
        }
    }

    /// A title, and two sections of a heading and a paragraph.
    fn sections() -> Vec<RowView> {
        let kind = |id: &str, kind: &str| RowView {
            kind: kind.to_string(),
            ..row(id, id)
        };
        vec![
            kind("t", "title"),
            kind("h1", "heading"),
            kind("b1", "flow"),
            kind("h2", "heading"),
            kind("b2", "flow"),
        ]
    }

    #[test]
    fn a_folded_heading_has_its_mark() {
        let mut v = view(sections(), 40, 12);
        // nothing folded: no marks
        let buf = draw(&v, &Mode::default(), "", 40, 12);
        for y in 0..11 {
            assert_eq!(buf[(0, y)].symbol(), " ", "line {y}");
        }
        assert!(v.toggle_fold(1));
        let buf = draw(&v, &Mode::default(), "", 40, 12);
        // t, h1 (its body hidden), h2, b2: two lines each
        assert_eq!(line(&buf, 2).trim_end(), "▸h1");
        assert_eq!(line(&buf, 4).trim_end(), "▾h2");
        for y in [2, 4] {
            assert!(buf[(0, y)].modifier.contains(Modifier::DIM), "line {y}");
            assert_eq!(buf[(0, y)].fg, Color::Reset, "line {y}");
        }
        // on the first line only, and not beside the title, which has no
        // rows of its own under it, nor a paragraph
        for y in [0, 1, 3, 5, 6, 7] {
            assert_eq!(buf[(0, y)].symbol(), " ", "line {y}");
        }
    }

    #[test]
    fn a_selected_heading_has_its_fold_mark_in_the_bar() {
        let mut v = view(sections(), 40, 12);
        assert!(v.fold_all(true));
        v.select(Some(1));
        let buf = draw(&v, &Mode::default(), "", 40, 12);
        // the mark in place of the bar on the first line, in its colour
        assert_eq!(buf[(0, 2)].symbol(), FOLDED);
        assert_eq!(buf[(0, 2)].fg, ACCENT);
        assert!(!buf[(0, 2)].modifier.contains(Modifier::DIM));
        assert_eq!(buf[(0, 3)].symbol(), SELECTED);
        assert_eq!(buf[(0, 3)].fg, ACCENT);
        // the other heading's is dimmed still
        assert_eq!(buf[(0, 4)].symbol(), FOLDED);
        assert!(buf[(0, 4)].modifier.contains(Modifier::DIM));
        // open, and selected
        assert!(v.toggle_fold(1));
        let buf = draw(&v, &Mode::default(), "", 40, 12);
        assert_eq!(buf[(0, 2)].symbol(), OPEN);
        assert_eq!(buf[(0, 2)].fg, ACCENT);
    }

    #[test]
    fn on_the_phone_the_page_is_paper_to_the_bar() {
        let v = on_phone(view(vec![row("a", "alpha")], 12, 6), 12, 6);
        let buf = draw(&v, &Mode::default(), "", 12, 6);
        // every cell above the bar: the gutters, the text, the lines below
        // the last row; the bar on the style's surface
        for y in 0..6 {
            for x in 0..12 {
                let ground = if y == 5 { SURFACE } else { PAPER };
                assert_eq!(buf[(x, y)].bg, ground, "({x}, {y})");
            }
        }
        // the stand-in text in the muted colour, not dimmed
        assert_eq!(line(&buf, 0).trim_end(), " alpha");
        assert_eq!(buf[(1, 0)].fg, MUTED);
        assert!(!buf[(1, 0)].modifier.contains(Modifier::DIM));
        // on the Mac nothing is painted
        let buf = draw(
            &view(vec![row("a", "alpha")], 12, 6),
            &Mode::default(),
            "",
            12,
            6,
        );
        assert!(buf.content.iter().all(|c| c.bg == Color::Reset));
    }

    #[test]
    fn on_the_phone_a_wide_pane_is_paper_beside_the_page_only() {
        let v = on_phone(view(vec![row("a", "alpha")], 401, 3), 401, 3);
        let buf = draw(&v, &Mode::default(), "", 401, 3);
        // 51 columns of the pane, the page and its gutters, 51 again
        assert_eq!(buf[(50, 0)].bg, Color::Reset);
        assert_eq!((buf[(51, 0)].bg, buf[(349, 0)].bg), (PAPER, PAPER));
        assert_eq!(buf[(350, 0)].bg, Color::Reset);
    }

    #[test]
    fn the_phones_buttons_share_the_pane() {
        let page = Mode::default();
        let at: Vec<_> = buttons(44, &page).into_iter().map(|(r, _)| r).collect();
        assert_eq!(at, [0..7, 7..14, 14..21, 21..28, 28..36, 36..44]);
        let typing = Mode::Prompt(NoteKind::Comment, String::new());
        assert_eq!(
            buttons(44, &typing),
            [(26..35, Button::Cancel), (35..44, Button::Submit)]
        );
        // the columns left over go to the last buttons
        let at: Vec<_> = buttons(46, &page).into_iter().map(|(r, _)| r).collect();
        assert_eq!(at, [0..7, 7..14, 14..22, 22..30, 30..38, 38..46]);
        // too narrow for a column each
        assert!(buttons(5, &page).is_empty());
        assert_eq!(buttons(6, &page).len(), 6);
        assert_eq!(
            buttons(10, &typing),
            [(0..5, Button::Cancel), (5..10, Button::Submit)]
        );
    }

    /// The phone's pane, 44 × `lines`, of one short row.
    fn phone(lines: u16) -> View {
        on_phone(view(vec![row("a", "alpha")], 44, lines), 44, lines)
    }

    #[test]
    fn on_the_phone_the_bar_is_one_line_of_six_buttons() {
        let buf = draw(&phone(8), &Mode::default(), "", 44, 8);
        assert_eq!(
            line(&buf, 7),
            "   ↑      ↓    quote  note  outline   pdf   "
        );
        // on the style's surface, the labels in the style's text
        for x in 0..44 {
            assert_eq!(buf[(x, 7)].bg, SURFACE, "column {x}");
        }
        assert_eq!(buf[(3, 7)].fg, TEXT);
        // no hints, and the page has every line above
        assert_eq!(line(&buf, 6).trim(), "");
        assert_eq!(buf[(0, 6)].bg, PAPER);
    }

    #[test]
    fn on_the_phone_the_lit_outline_is_in_the_accent() {
        let mut v = view(sections(), 44, 8);
        assert!(v.fold_all(true));
        let v = on_phone(v, 44, 8);
        let buf = draw(&v, &Mode::default(), "", 44, 8);
        // `outline` in 28..36: seven letters from 28
        assert_eq!(buf[(28, 7)].symbol(), "o");
        assert_eq!(buf[(28, 7)].fg, ACCENT);
        assert_eq!(buf[(16, 7)].fg, TEXT, "quote");
        assert_eq!(buf[(39, 7)].fg, TEXT, "pdf");
    }

    #[test]
    fn on_the_phone_a_line_being_typed_has_cancel_and_send() {
        let note = Mode::Prompt(NoteKind::Comment, "why?".to_string());
        let buf = draw(&phone(8), &note, "", 44, 8);
        let bar = line(&buf, 7);
        assert!(bar.starts_with("comment: why?▏"), "{bar}");
        assert_eq!(
            bar.split_whitespace().rev().take(2).collect::<Vec<_>>(),
            ["send", "cancel"]
        );
        let search = Mode::Search(false, "cache".to_string());
        let buf = draw(&phone(8), &search, "", 44, 8);
        let bar = line(&buf, 7);
        assert!(bar.starts_with("/cache▏"), "{bar}");
        assert!(bar.trim_end().ends_with("find"), "{bar}");
        // a long note keeps its end in sight, clear of the buttons
        let long = Mode::Prompt(NoteKind::Comment, "x".repeat(60) + "end");
        let buf = draw(&phone(8), &long, "", 44, 8);
        let left: String = (0..26).map(|x| buf[(x, 7)].symbol()).collect();
        assert!(left.trim_end().ends_with("end▏"), "{left}");
        assert_eq!(buf[(25, 7)].symbol(), " ");
    }

    /// The bar's image on the bar's line, in the columns from `x`, as kitty
    /// placeholders: the labels do not stand in once it is made.
    #[test]
    fn on_the_phone_the_bars_image_takes_the_labels_place() {
        const CELL: (u16, u16) = (4, 8);
        let dir = std::env::temp_dir().join(format!("stet-rs-draw-bar-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("bar.png");
        image::RgbaImage::new(44 * 4, 8).save(&path).unwrap();
        let mut picker = Picker::halfblocks();
        picker.set_protocol_type(ProtocolType::Kitty);
        picker.set_font_size(CELL.into());
        let mut images = Images::new(usize::MAX);
        assert!(images.show("bar-0", &path, 44, CELL, &picker));
        let bar = images.get("bar-0").unwrap();
        let v = phone(8);
        let draw_with = |mode: &Mode, x: u16| {
            let mut terminal = Terminal::new(TestBackend::new(44, 8)).unwrap();
            let none = Images::new(0);
            terminal
                .draw(|f| {
                    frame(f, &v, &none, &[], mode, "", INK, Some((bar, x)));
                })
                .unwrap();
            terminal.backend().buffer().clone()
        };
        let buf = draw_with(&Mode::default(), 0);
        assert!(!line(&buf, 7).contains("quote"), "no labels");
        assert!(
            buf[(0, 7)].symbol().contains('\u{10EEEE}'),
            "{:?}",
            buf[(0, 7)].symbol()
        );
        assert!(buf[(43, 7)].symbol().contains('\u{10EEEE}'));
        // typing: the line typed as text, the buttons' image from column 26
        let note = Mode::Prompt(NoteKind::Comment, "why?".to_string());
        let buf = draw_with(&note, 26);
        assert!(line(&buf, 7).starts_with("comment: why?▏"));
        assert!(!buf[(25, 7)].symbol().contains('\u{10EEEE}'));
        assert!(buf[(26, 7)].symbol().contains('\u{10EEEE}'));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn on_the_phone_a_message_is_over_the_page() {
        let buf = draw(&phone(8), &Mode::default(), "quoted to agent", 44, 8);
        // the page's last line, on the paper, muted
        assert_eq!(line(&buf, 6).trim_end(), " quoted to agent");
        assert_eq!((buf[(1, 6)].fg, buf[(1, 6)].bg), (MUTED, PAPER));
        assert_eq!(buf[(40, 6)].bg, PAPER);
        // the bar is untouched: its buttons
        assert!(line(&buf, 7).contains("quote"));
        assert!(!line(&buf, 7).contains("agent"));
        // gone, the page's last line is the page's
        let buf = draw(&phone(8), &Mode::default(), "", 44, 8);
        assert_eq!(line(&buf, 6).trim(), "");
        // a line being typed says it in the bar, and nothing over the page
        let note = Mode::Prompt(NoteKind::Comment, "why?".to_string());
        let buf = draw(&phone(8), &note, "quoted to agent", 44, 8);
        assert!(!line(&buf, 6).contains("quoted"));
        // a message as long as the pane is cut at the page's last column
        let long = "x".repeat(60);
        let buf = draw(&phone(8), &Mode::default(), &long, 44, 8);
        assert_eq!(line(&buf, 6), format!(" {} ", "x".repeat(42)));
    }

    #[test]
    fn on_the_mac_a_message_is_in_the_bar() {
        let buf = draw(
            &view(vec![row("a", "alpha")], 44, 8),
            &Mode::default(),
            "quoted to agent",
            44,
            8,
        );
        assert!(line(&buf, 7).starts_with("quoted to agent"));
        assert!(!line(&buf, 6).contains("quoted"));
    }

    #[test]
    fn on_the_phone_no_changed_or_noted_mark() {
        let mut first = row("a", "alpha\nbeta");
        (first.changed, first.noted) = (true, true);
        let mut v = on_phone(view(vec![first, row("b", "gamma")], 40, 10), 40, 10);
        v.select(Some(0));
        let buf = draw(&v, &Mode::default(), "", 40, 10);
        // the selection bar on the paper, in the accent
        assert_eq!(buf[(0, 0)].symbol(), SELECTED);
        assert_eq!((buf[(0, 0)].fg, buf[(0, 0)].bg), (ACCENT, PAPER));
        // the right margin is paper and nothing else
        for y in 0..3 {
            assert_eq!(buf[(39, y)].symbol(), " ", "line {y}");
            assert_eq!(buf[(39, y)].bg, PAPER, "line {y}");
            assert!(!line(&buf, y).contains(CHANGED.0), "line {y}");
            assert!(!line(&buf, y).contains(NOTED.0), "line {y}");
        }
        // the view keeps them, for the Mac
        assert_eq!(v.marks(0), (true, true));
    }

    #[test]
    fn on_the_phone_a_folded_heading_has_its_fold_mark_and_no_other() {
        let mut rows = sections();
        rows[2].changed = true;
        rows[2].noted = true;
        let mut v = on_phone(view(rows, 40, 12), 40, 12);
        assert!(v.fold_all(true));
        assert_eq!(v.marks(1), (true, true));
        let buf = draw(&v, &Mode::default(), "", 40, 12);
        assert_eq!(line(&buf, 2).trim_end(), "▸h1");
        assert_eq!((buf[(0, 2)].fg, buf[(0, 2)].bg), (MUTED, PAPER));
        assert!(!buf[(0, 2)].modifier.contains(Modifier::DIM));
        for y in 0..11 {
            assert!(!line(&buf, y).contains(CHANGED.0), "line {y}");
            assert!(!line(&buf, y).contains(NOTED.0), "line {y}");
        }
        // selected, its mark is in the accent
        v.select(Some(1));
        let buf = draw(&v, &Mode::default(), "", 40, 12);
        assert_eq!((buf[(0, 2)].symbol(), buf[(0, 2)].fg), (FOLDED, ACCENT));
    }

    #[test]
    fn a_fold_mark_scrolled_off_is_not_drawn_on_a_later_line() {
        let mut rows = sections();
        rows[1].text = "one\ntwo\nthree".to_string();
        let mut v = view(rows, 40, 5);
        assert!(v.fold_all(true));
        v.scroll_by(3);
        let buf = draw(&v, &Mode::default(), "", 40, 5);
        // h1's second line is the first of the pane
        assert_eq!(line(&buf, 0).trim_end(), " two");
        assert_eq!(line(&buf, 3).trim_end(), "▸h2");
    }

    #[test]
    fn a_folded_heading_carries_the_marks_of_its_rows() {
        let mut rows = sections();
        rows[2].changed = true;
        rows[4].noted = true;
        let mut v = view(rows, 40, 12);
        assert!(v.fold_all(true));
        let buf = draw(&v, &Mode::default(), "", 40, 12);
        // h1 on lines 2-3: its hidden paragraph changed
        for y in 2..4 {
            assert_eq!(buf[(38, y)].symbol(), CHANGED.0, "line {y}");
            assert_eq!(buf[(38, y)].fg, CHANGED.1, "line {y}");
            assert_eq!(buf[(39, y)].symbol(), " ", "line {y}");
        }
        // h2 on lines 4-5: its hidden paragraph has a note
        assert_eq!(buf[(39, 4)].symbol(), NOTED.0);
        assert_eq!(buf[(39, 4)].fg, NOTED.1);
        assert_eq!(buf[(38, 4)].symbol(), " ");
        // open, the marks are the paragraphs' again
        assert!(v.fold_all(false));
        let buf = draw(&v, &Mode::default(), "", 40, 12);
        assert_eq!(buf[(38, 2)].symbol(), " ");
        assert_eq!(buf[(38, 4)].symbol(), CHANGED.0);
        assert_eq!(buf[(39, 6)].symbol(), " ");
        assert_eq!(buf[(39, 8)].symbol(), NOTED.0);
    }

    #[test]
    fn a_hidden_row_has_no_piece_placed() {
        const CELL: (u16, u16) = (4, 8);
        let pictured = |id: &str, kind: &str| RowView {
            kind: kind.to_string(),
            pieces: vec![(format!("{id}.png").into(), 16)],
            ..row(id, id)
        };
        let mut v = View::new(CELL, 40, 10);
        v.set_rows(vec![
            pictured("h", "heading"),
            pictured("b", "flow"),
            pictured("g", "heading"),
        ]);
        let lines = |v: &View| -> Vec<(String, usize, usize)> {
            let placed = placed(v);
            placed.into_iter().map(|p| (p.name, p.top, p.end)).collect()
        };
        assert_eq!(lines(&v).len(), 3);
        assert!(v.fold_all(true));
        // the next heading's piece is where the hidden row's was
        assert_eq!(
            lines(&v),
            [(piece_name("kh", 0), 0, 2), (piece_name("kg", 0), 2, 4)]
        );
    }
}

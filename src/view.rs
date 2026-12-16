//! The scroll model: the rows of the page as lines of the pane. Where a row
//! is, what is on screen and which row a line of the screen belongs to are
//! arithmetic over the rows' heights, so none of it waits for a draw
//! (`ui/rows.ts`).
//!
//! Sections fold. A section is a head (a heading, the title, or the "Notes"
//! row) and the rows under it up to the next head; folded, those rows are
//! hidden: 0 lines tall, so the rest of the arithmetic leaves them out.
use std::collections::HashSet;
use std::path::PathBuf;

use unicode_width::UnicodeWidthChar;

use crate::page::{Device, page_cols};

/// One row of the page.
#[derive(Clone, Debug, PartialEq)]
pub struct RowView {
    /// Names the block: the scroll anchor, the selection and the marks go by it.
    pub id: String,
    /// Names the row's images.
    pub key: String,
    pub kind: String,
    /// The nearest heading or title at or above the row; [`View::set_rows`]
    /// fills it in.
    pub heading: String,
    /// What the row reads as, and shows until its images are there.
    pub text: String,
    /// The row's images on disk, each with its height in physical px. None
    /// yet: the row shows its text.
    pub pieces: Vec<(PathBuf, u32)>,
    pub changed: bool,
    pub noted: bool,
}

/// `text` in lines of at most `width` columns, cut where they are full.
pub fn wrap(text: &str, width: usize) -> Vec<String> {
    let width = width.max(1);
    let mut lines = Vec::new();
    for line in text.lines() {
        let (mut cur, mut used) = (String::new(), 0);
        for c in line.replace('\t', "    ").chars() {
            let w = c.width().unwrap_or(0);
            if used + w > width {
                lines.push(std::mem::take(&mut cur));
                used = 0;
            }
            cur.push(c);
            used += w;
        }
        lines.push(cur);
    }
    if lines.is_empty() {
        lines.push(String::new());
    }
    lines
}

/// Each row's `heading`: the text of the nearest heading or title at or above
/// it (`rowsOf` in `session.ts`).
fn set_headings(rows: &mut [RowView]) {
    let mut heading = String::new();
    for r in rows {
        if r.kind == "heading" || r.kind == "title" {
            heading = r.text.clone();
        }
        r.heading = heading.clone();
    }
}

/// Does a row of this kind head a section?
fn is_head(kind: &str) -> bool {
    matches!(kind, "heading" | "notes" | "title")
}

/// For each row, the head of the section whose body it is in. None for the
/// heads themselves, for the subtitle and the abstract, which are in no body,
/// and for the rows before the first head.
fn heads(rows: &[RowView]) -> Vec<Option<usize>> {
    let mut head = None;
    rows.iter()
        .enumerate()
        .map(|(ix, r)| {
            if is_head(&r.kind) {
                head = Some(ix);
                None
            } else if r.kind == "subtitle" || r.kind == "abstract" {
                None
            } else {
                head
            }
        })
        .collect()
}

/// A place in the page that outlives a new layout: a row, by id and failing
/// that by number, and the fraction of it above the top of the pane.
#[derive(Clone)]
struct Place {
    id: String,
    ix: usize,
    frac: f32,
}

/// The rows, and the pane's place over them.
pub struct View {
    /// A cell in pixels; 0 until the terminal says.
    cell: (u16, u16),
    /// The pane in cells.
    cols: u16,
    /// The device showing the pane, which decides the page's columns.
    device: Device,
    lines: u16,
    rows: Vec<RowView>,
    /// Each row's text, wrapped for the pane.
    wrapped: Vec<Vec<String>>,
    /// Each row's first line, and the line after the last row.
    tops: Vec<u32>,
    /// The first line on screen.
    top: u32,
    selected: Option<usize>,
    /// Is every section folded, but for the `toggled`?
    outline: bool,
    /// The ids of the heads whose sections are not as `outline` says.
    toggled: HashSet<String>,
    /// Each row's head, as [`heads`] gives it.
    head_of: Vec<Option<usize>>,
    /// Is each row hidden by a fold?
    hidden: Vec<bool>,
    /// The place folding all took the pane from, for opening all to go back
    /// to: until the reader scrolls, selects another row or toggles a
    /// section.
    kept: Option<Place>,
}

impl View {
    /// No rows yet, in a pane of `cols` × `rows` cells of `cell` pixels
    /// (`(0, 0)` while that is not known).
    pub fn new(cell: (u16, u16), cols: u16, rows: u16) -> View {
        View {
            cell,
            cols,
            device: Device::Mac,
            lines: rows,
            rows: Vec::new(),
            wrapped: Vec::new(),
            tops: vec![0],
            top: 0,
            selected: None,
            outline: false,
            toggled: HashSet::new(),
            head_of: Vec::new(),
            hidden: Vec::new(),
            kept: None,
        }
    }

    /// New rows. The row at the top of the pane stays there, and the selected
    /// row stays selected: each by its id, or where that is gone, the row now
    /// in its place. A head keeps its fold by its id; one that is new follows
    /// the others.
    pub fn set_rows(&mut self, mut rows: Vec<RowView>) {
        let keep = self.place();
        let selected = self.selected.map(|ix| (self.rows[ix].id.clone(), ix));
        set_headings(&mut rows);
        self.rows = rows;
        self.rewrap();
        let rows = &self.rows;
        self.toggled
            .retain(|id| rows.iter().any(|r| r.id == *id && is_head(&r.kind)));
        self.selected = selected.and_then(|(id, ix)| self.find(&id, ix));
        self.refold(keep);
    }

    /// Folds every section (`true`) or opens every one, forgetting single
    /// toggles. False when the document has no section with rows under it:
    /// folding does nothing then, and `outline` stays as it was. Opening
    /// always leaves `outline` false.
    ///
    /// Opening all goes back to the place folding all was asked at, which
    /// the folded page may be too short to show. A reader who has moved
    /// since is not taken back: the selected row, when it is on screen,
    /// stays on its line, and failing that the row at the top stays there.
    pub fn fold_all(&mut self, folded: bool) -> bool {
        let any = self.has_sections();
        if folded && !any {
            return false;
        }
        let kept = self.kept.take();
        let line = (self.selected.filter(|&ix| self.on_screen(ix)))
            .filter(|_| !folded && kept.is_none())
            .map(|ix| (ix, i64::from(self.tops[ix]) - i64::from(self.top)));
        let keep = kept.unwrap_or_else(|| self.place());
        if folded {
            self.kept = Some(keep.clone());
        }
        self.outline = folded;
        self.toggled.clear();
        self.refold(keep);
        if let Some((ix, line)) = line {
            self.scroll_to(i64::from(self.tops[ix]) - line);
        }
        any
    }

    /// Has the document a section with rows under its head?
    pub fn has_sections(&self) -> bool {
        self.head_of.iter().any(Option::is_some)
    }

    /// Folds or opens the section row `ix` is in. False when it is in none,
    /// or its section has no rows under its head.
    pub fn toggle_fold(&mut self, ix: usize) -> bool {
        let Some(head) = self.section(ix).filter(|&h| self.has_body(h)) else {
            return false;
        };
        self.kept = None;
        let keep = self.place();
        let id = &self.rows[head].id;
        if !self.toggled.remove(id) {
            self.toggled.insert(id.clone());
        }
        self.refold(keep);
        true
    }

    /// Opens the section that hides row `ix`, if one does.
    pub fn unfold_to(&mut self, ix: usize) {
        if self.hidden(ix) {
            self.toggle_fold(ix);
        }
    }

    /// Is every section folded unless toggled open? (`zM` was the last of
    /// the two.)
    pub fn outline(&self) -> bool {
        self.outline
    }

    /// Is row `ix` hidden by a fold?
    pub fn hidden(&self, ix: usize) -> bool {
        self.hidden.get(ix).is_some_and(|&h| h)
    }

    /// For a section's head with rows under it: Some(true) when folded,
    /// Some(false) when open while any section is folded. Otherwise None.
    pub fn fold_mark(&self, ix: usize) -> Option<bool> {
        if !self.has_body(ix) {
            return None;
        }
        let folded = self.folded(ix);
        (folded || self.hidden.contains(&true)).then_some(folded)
    }

    /// Row `ix`'s (changed, noted) marks: its own, and for the head of a
    /// folded section those of its hidden rows too.
    pub fn marks(&self, ix: usize) -> (bool, bool) {
        let own = &self.rows[ix];
        self.body(ix)
            .filter(|&b| self.hidden[b])
            .map(|b| &self.rows[b])
            .fold((own.changed, own.noted), |(changed, noted), r| {
                (changed || r.changed, noted || r.noted)
            })
    }

    /// The rows of `key` have their images. False if there is no such row.
    pub fn set_pieces(&mut self, key: &str, pieces: &[(PathBuf, u32)]) -> bool {
        let keep = self.place();
        let mut any = false;
        for r in self.rows.iter_mut().filter(|r| r.key == key) {
            r.pieces = pieces.to_vec();
            any = true;
        }
        self.retop(keep);
        any
    }

    /// The rows with these ids have a note, and no others.
    pub fn set_noted(&mut self, ids: &HashSet<String>) {
        for r in &mut self.rows {
            r.noted = ids.contains(&r.id);
        }
    }

    /// The rows with these ids are new since the file was last read, and no
    /// others.
    pub fn set_changed(&mut self, ids: &HashSet<String>) {
        for r in &mut self.rows {
            r.changed = ids.contains(&r.id);
        }
    }

    /// The pane or its cells have changed size, or another device shows it.
    pub fn resize(&mut self, cell: (u16, u16), cols: u16, rows: u16, device: Device) {
        let keep = self.place();
        let rewrap = cols != self.cols || device != self.device;
        (self.cell, self.cols, self.lines, self.device) = (cell, cols, rows, device);
        if rewrap {
            self.rewrap();
        }
        self.retop(keep);
    }

    pub fn rows(&self) -> &[RowView] {
        &self.rows
    }

    pub fn cell(&self) -> (u16, u16) {
        self.cell
    }

    /// The columns of the page.
    pub fn page_cols(&self) -> u16 {
        page_cols(self.cols, self.device)
    }

    /// The device showing the pane.
    pub fn device(&self) -> Device {
        self.device
    }

    /// Row `ix`'s text, wrapped for the pane.
    pub fn lines(&self, ix: usize) -> &[String] {
        &self.wrapped[ix]
    }

    /// The lines row `ix` takes: its images' rows of cells, or its wrapped
    /// text and a blank line. 0 when it is hidden.
    pub fn height(&self, ix: usize) -> u16 {
        if self.hidden(ix) {
            return 0;
        }
        let cell_h = u32::from(self.cell.1);
        let h = if self.has_images(ix) {
            let pieces = &self.rows[ix].pieces;
            pieces.iter().map(|(_, h)| h.div_ceil(cell_h).max(1)).sum()
        } else {
            self.wrapped[ix].len() as u32 + 1
        };
        h.min(u32::from(u16::MAX)) as u16
    }

    /// Is row `ix` shown as its images? Not before the cell size is known.
    pub fn has_images(&self, ix: usize) -> bool {
        self.cell.1 > 0 && !self.rows[ix].pieces.is_empty()
    }

    /// The first line of row `ix`; of `rows().len()`, the line after the last.
    pub fn row_top(&self, ix: usize) -> u32 {
        self.tops[ix]
    }

    /// The lines of the whole page.
    pub fn total(&self) -> u32 {
        self.tops[self.rows.len()]
    }

    /// The first line on screen.
    pub fn top(&self) -> u32 {
        self.top
    }

    /// Scrolls by `lines`, as far as the ends of the page.
    pub fn scroll_by(&mut self, lines: i32) {
        let from = self.top;
        self.scroll_to(i64::from(self.top) + i64::from(lines));
        if self.top != from {
            self.kept = None;
        }
    }

    /// The rows on screen: each with the line of the pane its first line is
    /// on (negative when that is above the pane) and its height. Not the
    /// hidden ones.
    pub fn visible(&self) -> Vec<(usize, i32, u16)> {
        let end = self.top + u32::from(self.lines);
        let first = self.row_of_line(self.top).unwrap_or(self.rows.len());
        (first..self.rows.len())
            .take_while(|&ix| self.tops[ix] < end)
            .filter(|&ix| !self.hidden(ix))
            .map(|ix| {
                let y = i64::from(self.tops[ix]) - i64::from(self.top);
                (ix, y as i32, self.height(ix))
            })
            .collect()
    }

    /// The row on line `y` of the pane.
    pub fn hit(&self, y: u16) -> Option<usize> {
        if y >= self.lines {
            return None;
        }
        self.row_of_line(self.top + u32::from(y))
    }

    /// Selects row `ix` (the last, if there are fewer), or none.
    pub fn select(&mut self, ix: Option<usize>) {
        let selected = match (ix, self.rows.len()) {
            (Some(ix), n) if n > 0 => Some(ix.min(n - 1)),
            _ => None,
        };
        self.reselect(selected);
    }

    pub fn selected(&self) -> Option<usize> {
        self.selected
    }

    /// Selects the next row after the selected one that is not hidden, and
    /// brings it on screen. With none selected, the row at the top of the pane.
    pub fn select_next(&mut self) {
        self.step(1);
    }

    /// Selects the last row before the selected one that is not hidden, and
    /// brings it on screen. With none selected, the row at the top of the pane.
    pub fn select_prev(&mut self) {
        self.step(-1);
    }

    /// Scrolls no further than it takes to show row `ix`: its top, when it is
    /// taller than the pane.
    pub fn reveal(&mut self, ix: usize) {
        if ix >= self.rows.len() {
            return;
        }
        let (top, end) = (i64::from(self.tops[ix]), i64::from(self.tops[ix + 1]));
        let vh = i64::from(self.lines);
        if top < i64::from(self.top) {
            self.scroll_to(top);
        } else if end > i64::from(self.top) + vh {
            self.scroll_to(top.min(end - vh));
        }
    }

    /// The row at the top of the pane, by id, and the fraction of it that is
    /// scrolled past.
    pub fn anchor(&self) -> (String, f32) {
        let place = self.place();
        (place.id, place.frac)
    }

    fn step(&mut self, by: isize) {
        let Some(last) = self.rows.len().checked_sub(1) else {
            return;
        };
        let ix = match self.selected {
            Some(from) => {
                let mut ix = from;
                loop {
                    let next = ix.saturating_add_signed(by).min(last);
                    if next == ix {
                        // nothing shown that way: stay
                        break from;
                    }
                    ix = next;
                    if !self.hidden(ix) {
                        break ix;
                    }
                }
            }
            None => self.row_of_line(self.top).unwrap_or(0),
        };
        self.reselect(Some(ix));
        self.reveal(ix);
    }

    /// The reader's choice of row. Another row than before is a move.
    fn reselect(&mut self, ix: Option<usize>) {
        if ix.is_some() && ix != self.selected {
            self.kept = None;
        }
        self.selected = ix;
    }

    /// Is any line of row `ix` in the pane?
    fn on_screen(&self, ix: usize) -> bool {
        self.tops[ix] < self.top + u32::from(self.lines) && self.tops[ix + 1] > self.top
    }

    fn scroll_to(&mut self, line: i64) {
        let max = self.total().saturating_sub(u32::from(self.lines));
        self.top = line.clamp(0, i64::from(max)) as u32;
    }

    /// The head of the section row `ix` is in: itself, when it is one.
    fn section(&self, ix: usize) -> Option<usize> {
        let row = self.rows.get(ix)?;
        if is_head(&row.kind) {
            Some(ix)
        } else {
            self.head_of[ix]
        }
    }

    /// The rows under head `head`; none when `head` is not a head.
    fn body(&self, head: usize) -> impl Iterator<Item = usize> + '_ {
        let rows = self.head_of.iter().enumerate().skip(head + 1);
        rows.take_while(move |&(ix, _)| !is_head(&self.rows[ix].kind))
            .filter(move |&(_, &h)| h == Some(head))
            .map(|(ix, _)| ix)
    }

    fn has_body(&self, head: usize) -> bool {
        self.body(head).next().is_some()
    }

    /// Is the section of head `head` folded?
    fn folded(&self, head: usize) -> bool {
        self.outline != self.toggled.contains(&self.rows[head].id)
    }

    /// Which rows are hidden, from the folds. A selected row that is now
    /// hidden gives the selection to its head, and `keep` goes back to the
    /// top of the pane.
    fn refold(&mut self, keep: Place) {
        self.head_of = heads(&self.rows);
        self.hidden = (self.head_of.iter())
            .map(|head| head.is_some_and(|h| self.folded(h)))
            .collect();
        if let Some(ix) = self.selected.filter(|&ix| self.hidden[ix]) {
            self.selected = self.head_of[ix];
        }
        self.retop(keep);
    }

    /// The row line `y` of the page is in. Of rows with the same top, the
    /// hidden ones and the one after them, it is the last, which is shown.
    fn row_of_line(&self, y: u32) -> Option<usize> {
        if y >= self.total() {
            return None;
        }
        // the last row whose top is at or above y
        Some(self.tops.partition_point(|&t| t <= y) - 1)
    }

    /// The row called `id`, or the one now at `ix`.
    fn find(&self, id: &str, ix: usize) -> Option<usize> {
        let last = self.rows.len().checked_sub(1)?;
        let same = |r: &RowView| r.id == id;
        // mostly where it was
        if self.rows.get(ix).is_some_and(same) {
            return Some(ix);
        }
        Some(self.rows.iter().position(same).unwrap_or(ix.min(last)))
    }

    fn place(&self) -> Place {
        let Some(ix) = self.row_of_line(self.top) else {
            return Place {
                id: String::new(),
                ix: 0,
                frac: 0.0,
            };
        };
        let past = (self.top - self.tops[ix]) as f32;
        Place {
            id: self.rows[ix].id.clone(),
            ix,
            frac: past / f32::from(self.height(ix)),
        }
    }

    fn rewrap(&mut self) {
        let width = usize::from(self.page_cols());
        self.wrapped = self.rows.iter().map(|r| wrap(&r.text, width)).collect();
    }

    /// The rows' tops from their heights, and `keep` back at the top of the
    /// pane (as far as the ends of the page allow): its head, when its row is
    /// hidden.
    fn retop(&mut self, keep: Place) {
        let mut tops = Vec::with_capacity(self.rows.len() + 1);
        let mut y = 0u32;
        for ix in 0..self.rows.len() {
            tops.push(y);
            y += u32::from(self.height(ix));
        }
        tops.push(y);
        self.tops = tops;
        let line = self.find(&keep.id, keep.ix).map_or(0, |ix| {
            let (ix, frac) = match self.head_of[ix] {
                Some(head) if self.hidden[ix] => (head, 0.0),
                _ => (ix, keep.frac),
            };
            let h = u32::from(self.height(ix));
            let past = (frac * h as f32).round() as u32;
            self.tops[ix] + past.min(h.saturating_sub(1))
        });
        self.scroll_to(i64::from(line));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(id: &str, pieces: &[u32]) -> RowView {
        RowView {
            id: id.to_string(),
            key: format!("k{id}"),
            kind: "flow".to_string(),
            heading: String::new(),
            text: id.to_string(),
            pieces: pieces
                .iter()
                .map(|&h| (PathBuf::from(format!("{id}.png")), h))
                .collect(),
            changed: false,
            noted: false,
        }
    }

    /// Rows of the given heights in lines, in a pane of `rows` lines, cells
    /// of 16×35 px.
    fn view(heights: &[u32], rows: u16) -> View {
        let mut v = View::new((16, 35), 80, rows);
        v.set_rows(
            heights
                .iter()
                .enumerate()
                .map(|(i, h)| row(&format!("r{i}"), &[h * 35]))
                .collect(),
        );
        v
    }

    #[test]
    fn heights_from_pieces() {
        let mut v = View::new((16, 35), 80, 24);
        v.set_rows(vec![row("a", &[710, 300])]);
        // ceil(710 / 35) + ceil(300 / 35) = 21 + 9
        assert_eq!(v.height(0), 30);
    }

    #[test]
    fn height_of_the_stand_in_text() {
        // 80 columns less the gutters: 77 to a line
        let mut v = View::new((16, 35), 80, 24);
        let mut r = row("a", &[]);
        r.text = format!("{}\nsecond", "x".repeat(100));
        v.set_rows(vec![r]);
        // two lines of the first, one of the second, and a blank one
        assert_eq!(v.height(0), 4);
        assert_eq!(v.lines(0).len(), 3);
        // pieces count for nothing before the cell size is known
        let mut v = View::new((0, 0), 80, 24);
        v.set_rows(vec![row("a", &[710])]);
        assert_eq!(v.height(0), 2);
    }

    #[test]
    fn wraps_by_columns() {
        assert_eq!(wrap("abcdef", 4), ["abcd", "ef"]);
        assert_eq!(wrap("ab\n\ncd", 4), ["ab", "", "cd"]);
        assert_eq!(wrap("", 4), [""]);
        // a wide character is two columns
        assert_eq!(wrap("日本語", 4), ["日本", "語"]);
        assert_eq!(wrap("\tx", 8), ["    x"]);
    }

    #[test]
    fn visible_clips() {
        let mut v = view(&[10, 10, 10], 15);
        v.scroll_by(5);
        assert_eq!(v.top(), 5);
        assert_eq!(v.visible(), [(0, -5, 10), (1, 5, 10)]);
    }

    #[test]
    fn hit_maps_y() {
        let mut v = view(&[10, 10, 10], 15);
        v.scroll_by(5);
        assert_eq!(v.hit(0), Some(0));
        assert_eq!(v.hit(6), Some(1));
        // not below the pane
        assert_eq!(v.hit(15), None);
        // nor below the last row
        assert_eq!(view(&[3], 15).hit(3), None);
        assert_eq!(view(&[], 15).hit(0), None);
    }

    #[test]
    fn tall_row_scrolls_through() {
        let mut v = view(&[100], 20);
        v.scroll_by(50);
        assert_eq!(v.visible(), [(0, -50, 100)]);
    }

    #[test]
    fn scroll_stops_at_the_ends() {
        let mut v = view(&[10, 10, 10], 15);
        v.scroll_by(-3);
        assert_eq!(v.top(), 0);
        v.scroll_by(1000);
        assert_eq!(v.top(), 15);
        v.scroll_by(i32::MIN);
        assert_eq!(v.top(), 0);
        // a page shorter than the pane does not scroll
        let mut v = view(&[4], 15);
        v.scroll_by(2);
        assert_eq!(v.top(), 0);
    }

    #[test]
    fn anchor_names_the_top_row() {
        let mut v = view(&[10, 10, 10], 15);
        assert_eq!(v.anchor(), ("r0".to_string(), 0.0));
        v.scroll_by(15);
        assert_eq!(v.anchor(), ("r1".to_string(), 0.5));
        assert_eq!(view(&[], 15).anchor(), (String::new(), 0.0));
    }

    #[test]
    fn anchor_survives_set_rows() {
        let rows = |ids: &[&str]| ids.iter().map(|id| row(id, &[350])).collect::<Vec<_>>();
        let mut v = View::new((16, 35), 80, 15);
        v.set_rows(rows(&["a", "b", "c", "d"]));
        v.scroll_by(13);
        assert_eq!(v.anchor(), ("b".to_string(), 0.3));
        v.set_rows(rows(&["new", "a", "b", "c", "d"]));
        assert_eq!(v.anchor(), ("b".to_string(), 0.3));
        assert_eq!(v.top(), 23);
        // the same part of a row that has grown
        let mut grown = rows(&["new", "a", "b", "c", "d"]);
        grown[2] = row("b", &[700]);
        v.set_rows(grown);
        assert_eq!(v.top(), 26);
        // a row that is gone: the row in its place
        v.set_rows(rows(&["new", "a", "x", "c", "d"]));
        assert_eq!(v.anchor(), ("x".to_string(), 0.3));
    }

    #[test]
    fn anchor_survives_resize() {
        let mut v = view(&[10, 10, 10], 15);
        v.scroll_by(13);
        // cells half as tall: every row is twice the lines
        v.resize((16, 18), 80, 15, Device::Mac);
        assert_eq!(v.height(1), 20);
        assert_eq!(v.top(), 26);
        // a taller pane than the page is left of it
        v.resize((16, 35), 80, 25, Device::Mac);
        assert_eq!(v.top(), 5);
    }

    #[test]
    fn select_next_stops_at_end() {
        let mut v = view(&[10, 10, 10], 15);
        v.select(Some(2));
        v.select_next();
        assert_eq!(v.selected(), Some(2));
        v.select_prev();
        assert_eq!(v.selected(), Some(1));
        v.select(Some(0));
        v.select_prev();
        assert_eq!(v.selected(), Some(0));
    }

    #[test]
    fn selection_starts_at_the_top_row_and_is_shown() {
        let mut v = view(&[10, 10, 10, 10], 15);
        v.scroll_by(12);
        // with none, the row at the top of the pane
        v.select_next();
        assert_eq!(v.selected(), Some(1));
        // a row above the pane comes to its top
        assert_eq!(v.top(), 10);
        v.select_next();
        v.select_next();
        assert_eq!(v.selected(), Some(3));
        // a row below it, to its bottom
        assert_eq!(v.top(), 25);
        v.select(Some(9));
        assert_eq!(v.selected(), Some(3));
        v.select(None);
        assert_eq!(v.selected(), None);
        let mut v = view(&[], 15);
        v.select_next();
        assert_eq!(v.selected(), None);
    }

    #[test]
    fn selection_survives_set_rows() {
        let rows = |ids: &[&str]| ids.iter().map(|id| row(id, &[350])).collect::<Vec<_>>();
        let mut v = View::new((16, 35), 80, 15);
        v.set_rows(rows(&["a", "b", "c"]));
        v.select(Some(1));
        v.set_rows(rows(&["new", "a", "b", "c"]));
        assert_eq!(v.selected(), Some(2));
        // its block is gone: the row in its place
        v.set_rows(rows(&["new", "a"]));
        assert_eq!(v.selected(), Some(1));
        v.set_rows(Vec::new());
        assert_eq!(v.selected(), None);
    }

    #[test]
    fn headings_are_the_nearest_above() {
        let mut rows: Vec<RowView> = ["t", "p0", "h", "p1", "p2"].map(|id| row(id, &[35])).into();
        rows[0].kind = "title".to_string();
        rows[0].text = "The title".to_string();
        rows[2].kind = "heading".to_string();
        rows[2].text = "A heading".to_string();
        let mut v = View::new((16, 35), 80, 15);
        v.set_rows(rows);
        let headings: Vec<&str> = v.rows().iter().map(|r| r.heading.as_str()).collect();
        assert_eq!(
            headings,
            [
                "The title",
                "The title",
                "A heading",
                "A heading",
                "A heading"
            ]
        );
    }

    #[test]
    fn pieces_arrive_by_key() {
        let mut v = view(&[10, 10, 10], 15);
        v.scroll_by(15);
        v.set_pieces("kr0", &[(PathBuf::from("x.png"), 700)]);
        assert_eq!(v.height(0), 20);
        // the reading position stays
        assert_eq!(v.anchor(), ("r1".to_string(), 0.5));
        assert_eq!(v.top(), 25);
        assert_eq!(v.row_top(1), 20);
        assert_eq!(v.row_top(3), 40);
    }

    /// Rows of one image of 2 lines each, of the given ids and kinds.
    fn kinds(rows: &[(&str, &str)]) -> Vec<RowView> {
        rows.iter()
            .map(|&(id, kind)| RowView {
                kind: kind.to_string(),
                ..row(id, &[70])
            })
            .collect()
    }

    fn doc() -> Vec<RowView> {
        kinds(&[
            ("t", "title"),
            ("a", "abstract"),
            ("i", "flow"),
            ("h1", "heading"),
            ("b1", "flow"),
            ("b2", "flow"),
            ("h2", "heading"),
            ("h3", "heading"),
            ("b3", "flow"),
            ("n", "notes"),
            ("n1", "note"),
        ])
    }

    /// `rows` in a pane of 4 lines.
    fn folds(rows: Vec<RowView>) -> View {
        let mut v = View::new((16, 35), 80, 4);
        v.set_rows(rows);
        v
    }

    #[test]
    fn folding_all_leaves_the_top_layers() {
        let mut v = folds(doc());
        assert!(v.fold_all(true));
        v.resize((16, 35), 80, 40, Device::Mac);
        let shown: Vec<&str> = v
            .visible()
            .iter()
            .map(|&(ix, ..)| v.rows()[ix].id.as_str())
            .collect();
        assert_eq!(shown, ["t", "a", "h1", "h2", "h3", "n"]);
        assert_eq!(v.total(), 12);
        assert!(v.outline());
        // each shown row is where the ones above it end
        assert_eq!(v.visible()[2], (3, 4, 2));
        assert_eq!(v.hit(4), Some(3));
        assert_eq!(v.hit(6), Some(6));
        assert_eq!(v.height(4), 0);
        assert!(v.fold_all(false));
        assert!(!v.outline());
        assert_eq!(v.total(), 22);
    }

    #[test]
    fn a_section_toggles_alone() {
        let mut v = folds(doc());
        v.fold_all(true);
        assert!(v.toggle_fold(3)); // h1
        assert!(!v.hidden(4) && !v.hidden(5) && v.hidden(8));
        assert!(v.toggle_fold(4)); // from a row of its body
        assert!(v.hidden(4));
        assert!(!v.toggle_fold(6)); // h2 has nothing under it
        // the abstract is in no section; the title's is the rows after it
        assert!(!v.toggle_fold(1));
        assert!(v.toggle_fold(0));
        assert!(!v.hidden(2) && !v.hidden(1));
        // fold_all forgets the single toggles
        v.fold_all(true);
        assert!(v.hidden(2));
    }

    #[test]
    fn marks_tell_folded_open_and_empty() {
        let mut v = folds(doc());
        assert_eq!(v.fold_mark(3), None); // nothing folded: no marks
        v.toggle_fold(3);
        assert_eq!(v.fold_mark(3), Some(true));
        assert_eq!(v.fold_mark(7), Some(false)); // h3, open, has rows
        assert_eq!(v.fold_mark(6), None); // h2, empty
        assert_eq!(v.fold_mark(0), Some(false)); // the title heads "i"
        assert_eq!(v.fold_mark(4), None); // not a head
        assert_eq!(v.fold_mark(9), Some(false)); // the notes are a section
    }

    #[test]
    fn a_folded_head_carries_its_rows_marks() {
        let mut v = folds(doc());
        v.set_changed(&HashSet::from(["b2".to_string()]));
        v.set_noted(&HashSet::from(["b1".to_string()]));
        assert_eq!(v.marks(3), (false, false));
        assert_eq!(v.marks(5), (true, false));
        v.toggle_fold(3);
        assert_eq!(v.marks(3), (true, true));
        // a note is not the last heading's: h3 folded has nothing of n1's
        v.set_changed(&HashSet::from(["n1".to_string()]));
        v.fold_all(true);
        assert_eq!(v.marks(7), (false, false));
        assert_eq!(v.marks(9), (true, false));
    }

    #[test]
    fn the_selection_and_the_place_go_to_the_head() {
        let mut v = folds(doc());
        v.select(Some(5)); // b2
        v.scroll_by(10); // top is in b2
        assert_eq!(v.anchor().0, "b2");
        v.fold_all(true);
        assert_eq!(v.selected(), Some(3));
        assert_eq!(v.anchor(), ("h1".to_string(), 0.0));
        v.select_next();
        assert_eq!(v.selected(), Some(6)); // steps over b1, b2
        v.select_prev();
        assert_eq!(v.selected(), Some(3));
        v.select_prev();
        assert_eq!(v.selected(), Some(1)); // and over i
        // the last shown row is the end: n1 is hidden
        v.select(Some(9));
        v.select_next();
        assert_eq!(v.selected(), Some(9));
    }

    /// `doc()` with twenty rows more under h3, in a pane of `lines` lines:
    /// 31 rows of 2 lines, x0 the 9th. Its outline is 12 lines.
    fn long(lines: u16) -> View {
        let mut rows = doc();
        let more: Vec<_> = (0..20).map(|i| (format!("x{i}"), "flow")).collect();
        let more: Vec<_> = more.iter().map(|(id, kind)| (id.as_str(), *kind)).collect();
        rows.splice(9..9, kinds(&more));
        let mut v = View::new((16, 35), 80, lines);
        v.set_rows(rows);
        v
    }

    #[test]
    fn opening_all_goes_back_to_where_folding_all_was_asked() {
        // the outline is shorter than the pane: it is shown from its top
        let mut v = long(20);
        v.scroll_by(31);
        let before = (v.anchor(), v.top());
        assert_eq!(before, (("x6".to_string(), 0.5), 31));
        assert!(v.fold_all(true));
        assert_eq!(v.top(), 0);
        // a scroll that moves nothing, and folding all again, keep it
        v.scroll_by(5);
        assert!(v.fold_all(true));
        v.fold_all(false);
        assert_eq!((v.anchor(), v.top()), before);
        // the same with a row selected: its head has the selection after
        v.select(Some(15));
        v.fold_all(true);
        assert_eq!((v.selected(), v.top()), (Some(7), 0));
        v.fold_all(false);
        assert_eq!((v.anchor(), v.top()), before);
        // and from the body of a section in an outline longer than the pane
        let mut v = long(4);
        v.scroll_by(31);
        v.fold_all(true);
        assert_eq!(v.anchor(), ("h3".to_string(), 0.0));
        v.fold_all(false);
        assert_eq!((v.anchor(), v.top()), before);
    }

    #[test]
    fn a_reader_who_moved_in_the_outline_is_not_taken_back() {
        let mut v = long(4);
        v.scroll_by(31);
        v.fold_all(true);
        assert_eq!(v.top(), 8); // h3
        v.scroll_by(-4);
        assert_eq!(v.anchor(), ("h1".to_string(), 0.0));
        v.fold_all(false);
        assert_eq!((v.anchor(), v.top()), (("h1".to_string(), 0.0), 6));
        // nor one who opened a section there
        let mut v = long(20);
        v.scroll_by(31);
        v.fold_all(true);
        assert!(v.toggle_fold(3));
        v.fold_all(false);
        assert_eq!(v.top(), 0);
    }

    #[test]
    fn a_row_selected_in_the_outline_stays_on_its_line_when_all_open() {
        // by steps: t, a, h1, h2, h3
        let mut v = long(20);
        v.scroll_by(31);
        v.fold_all(true);
        for _ in 0..5 {
            v.select_next();
        }
        assert_eq!((v.selected(), v.row_top(7), v.top()), (Some(7), 8, 0));
        v.fold_all(false);
        assert_eq!((v.selected(), v.row_top(7), v.top()), (Some(7), 14, 6));
        // by a tap
        let mut v = long(20);
        v.scroll_by(31);
        v.fold_all(true);
        v.select(Some(7));
        v.fold_all(false);
        assert_eq!((v.row_top(7), v.top()), (14, 6));
        // one that is off screen does not hold the pane: the top row does
        let mut v = long(4);
        v.toggle_fold(3);
        v.select(Some(29));
        v.scroll_by(10); // h3, under the folded h1
        v.fold_all(false);
        assert_eq!(v.anchor(), ("h3".to_string(), 0.0));
    }

    #[test]
    fn the_place_stays_on_a_row_that_is_not_hidden() {
        let mut v = folds(doc());
        v.scroll_by(15); // a line into h3
        assert_eq!(v.anchor(), ("h3".to_string(), 0.5));
        v.toggle_fold(3); // b1, b2 above it go
        assert_eq!(v.anchor(), ("h3".to_string(), 0.5));
        assert_eq!(v.top(), 11);
    }

    #[test]
    fn a_reworded_heading_follows_the_default() {
        let mut v = folds(doc());
        v.fold_all(true);
        v.toggle_fold(3); // h1 open
        let mut rows = doc();
        rows[3].id = "h1x".to_string();
        v.set_rows(rows);
        assert!(v.hidden(4)); // folded again, by the default
        v.fold_all(false);
        v.select(Some(4));
        let mut rows = doc();
        rows.remove(4); // the selected row is gone
        v.set_rows(rows);
        assert!(v.selected().is_some_and(|ix| !v.hidden(ix)));
    }

    #[test]
    fn new_rows_under_a_folded_head_are_hidden() {
        let mut v = folds(doc());
        v.toggle_fold(7); // h3
        v.select(Some(6)); // h2, empty
        // h2 becomes a paragraph of h1's: h1 is open, so it shows
        let mut rows = doc();
        rows[6].kind = "flow".to_string();
        v.set_rows(rows);
        assert_eq!(v.selected(), Some(6));
        // h1 folded: the selection and the place fall to it
        v.toggle_fold(3);
        assert_eq!(v.selected(), Some(3));
        // a row that comes into a folded section is hidden with it
        let mut rows = doc();
        rows.insert(9, kinds(&[("b4", "flow")]).remove(0));
        v.set_rows(rows);
        assert!(v.hidden(8) && v.hidden(9));
    }

    #[test]
    fn headings_of_the_same_text_fold_apart() {
        // ids as unique_ids makes them: "h" and "h-1"
        let mut v = folds(kinds(&[
            ("h", "heading"),
            ("b1", "flow"),
            ("h-1", "heading"),
            ("b2", "flow"),
        ]));
        v.toggle_fold(0);
        assert!(v.hidden(1) && !v.hidden(3));
    }

    #[test]
    fn a_document_with_no_head_folds_nothing() {
        let mut v = folds(kinds(&[("p1", "flow"), ("p2", "flow")]));
        assert!(!v.fold_all(true));
        assert!(!v.outline());
        assert!(!v.toggle_fold(0));
        assert_eq!(v.total(), 4);
        // rows before the first head are in no section
        let mut v = folds(kinds(&[("p1", "flow"), ("h", "heading"), ("p2", "flow")]));
        assert!(v.fold_all(true));
        assert!(!v.hidden(0) && v.hidden(2));
        assert!(!v.toggle_fold(0));
    }

    #[test]
    fn opening_all_leaves_the_outline_whatever_the_rows() {
        let mut v = folds(doc());
        assert!(v.fold_all(true));
        assert!(v.toggle_fold(8));
        // the file again, with no sections: the outline is kept for them
        v.set_rows(kinds(&[("p1", "flow"), ("p2", "flow")]));
        assert!(v.outline() && !v.has_sections());
        // nothing to open, but asked for: sections that come back are open
        assert!(!v.fold_all(false));
        assert!(!v.outline());
        v.set_rows(doc());
        assert!(v.has_sections());
        assert!((0..v.rows().len()).all(|ix| !v.hidden(ix)));
    }

    #[test]
    fn unfold_to_opens_the_section_of_a_hidden_row() {
        let mut v = folds(doc());
        v.fold_all(true);
        v.unfold_to(8); // b3
        assert!(!v.hidden(8) && v.hidden(4));
        // a row that is shown: nothing to open
        v.unfold_to(3);
        assert!(v.hidden(4));
        v.unfold_to(8);
        assert!(!v.hidden(8));
    }
}

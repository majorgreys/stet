//! What the keys and the mouse do: scrolling, the selection, the folds, the
//! search, and the quotes and notes of the review.
use std::time::Instant;

use super::App;
use crate::draw::{self, Button};
use crate::input::{self, Action, Mode, NoteKind};
use crate::page::{Device, page_left};
use crate::review::PREVIEW_HINT;
use crate::view::RowView;

/// The lines the pane keeps of the last one when it scrolls by a page.
const PAGE: f32 = 0.85;
const SELECT_HINT: &str = "select a block first: tap it, or } {";
const NO_SECTIONS: &str = "no sections to fold";
const NO_SECTION: &str = "no section here";
const OUTLINE_HINT: &str = "outline: zR opens all";

impl App {
    // ---- keys and the mouse ----

    /// Does what a key or the mouse asked for. True to quit.
    pub(super) fn act(&mut self, action: Action) -> bool {
        let lines = f32::from(self.page_lines());
        match action {
            Action::Quit => return true,
            Action::Scroll(by) => self.view.scroll_by(by),
            Action::Wheel(notches) => {
                let cell_h = self.cell.map_or(0, |cell| cell.1);
                self.view.scroll_by(notches * input::wheel_rows(cell_h));
            }
            Action::HalfPage(by) => self
                .view
                .scroll_by(by * (lines / 2.0).round().max(1.0) as i32),
            Action::Page(by) => self
                .view
                .scroll_by(by * (lines * PAGE).round().max(1.0) as i32),
            Action::Top => self.view.scroll_by(i32::MIN),
            Action::Bottom => self.view.scroll_by(i32::MAX),
            Action::SelectNext => self.view.select_next(),
            Action::SelectPrev => self.view.select_prev(),
            Action::Press { y, .. } => self.clicks.press(y),
            Action::Release { x, y } => {
                if let Some((x, y)) = self.clicks.release(x, y) {
                    return self.tap(x, y);
                }
            }
            Action::Pdf => self.pdf(),
            Action::Quote => match self.view.selected() {
                Some(ix) => self.quote(ix),
                None => self.say(SELECT_HINT),
            },
            Action::Note(kind) => match self.view.selected() {
                None => self.say(SELECT_HINT),
                // nobody to send it to: not typed for nothing
                Some(_) if !self.review.has_agent() => self.say(PREVIEW_HINT),
                Some(ix) => {
                    self.mode = Mode::Prompt(kind, String::new());
                    self.unsay();
                    // a guard: a fold never leaves the selection hidden
                    self.view.unfold_to(ix);
                    self.view.reveal(ix);
                }
            },
            Action::CycleKind => {
                if let Mode::Prompt(kind, _) = &mut self.mode {
                    *kind = kind.next();
                }
            }
            Action::Type(c) => {
                if let Mode::Prompt(_, text) | Mode::Search(_, text) = &mut self.mode {
                    text.push(c);
                }
            }
            Action::Backspace => match &mut self.mode {
                // nothing left to rub out: the search is closed, as in vim
                Mode::Search(_, text) if text.is_empty() => self.mode = Mode::default(),
                Mode::Prompt(_, text) | Mode::Search(_, text) => {
                    text.pop();
                }
                Mode::Normal { .. } => {}
            },
            Action::Cancel => match self.mode {
                Mode::Normal { .. } => self.view.select(None),
                _ => self.mode = Mode::default(),
            },
            Action::Submit => match std::mem::take(&mut self.mode) {
                Mode::Prompt(kind, text) => {
                    if let (Some(ix), false) = (self.view.selected(), text.trim().is_empty()) {
                        self.note(ix, kind, &text);
                    }
                }
                Mode::Search(back, text) => {
                    // an empty pattern is the last one again, as in vim
                    let last = self.search.take().map(|(pat, _)| pat);
                    let pat = Some(text).filter(|t| !t.is_empty()).or(last);
                    if let Some(pat) = pat {
                        self.find(&pat, back);
                        self.search = Some((pat, back));
                    }
                }
                Mode::Normal { .. } => {}
            },
            Action::Search(back) => {
                self.mode = Mode::Search(back, String::new());
                self.unsay();
            }
            Action::SearchNext(reverse) => match self.search.clone() {
                Some((pat, back)) => self.find(&pat, back != reverse),
                None => self.say("no search yet: / or ?"),
            },
            Action::FoldAll => match self.view.fold_all(true) {
                true => self.say(OUTLINE_HINT),
                false => self.say(NO_SECTIONS),
            },
            Action::UnfoldAll => {
                self.view.fold_all(false);
                self.unsay();
            }
            Action::ToggleFold => match self.view.selected() {
                Some(ix) => self.toggle_fold(ix),
                None => self.say(SELECT_HINT),
            },
            Action::ToggleFoldAt(ix) => self.toggle_fold(ix),
        }
        false
    }

    /// A tap on column `x` of line `y` of the pane. On the bar's word it
    /// folds every section, or opens them all when they are folded. On the
    /// fold mark of a heading, or left of it, or within [`input::FOLD_ZONE`]
    /// of the page's left, it folds or opens the heading's section. On any
    /// other place of a row it selects the row, or quotes the selected one.
    /// On the phone the bar is buttons, and a tap on one does what its key
    /// does. While a line is typed only the phone's buttons take a tap.
    /// True to quit, which no tap asks for.
    fn tap(&mut self, x: u16, y: u16) -> bool {
        let (cols, lines) = self.size;
        let device = self.view.device();
        let typing = !matches!(self.mode, Mode::Normal { .. });
        if y >= lines.saturating_sub(draw::BAR) {
            if device == Device::Phone {
                return self.press(cols, x);
            }
            if typing || !draw::outline_zone(cols, self.bar()).contains(&x) {
                return false;
            }
            return self.act(self.outline_toggle());
        }
        if typing {
            return false;
        }
        let Some(ix) = self.view.hit(y) else {
            return false;
        };
        let on_mark = x < page_left(cols, self.view.device()) + input::FOLD_ZONE;
        if on_mark && self.view.fold_mark(ix).is_some() {
            return self.act(Action::ToggleFoldAt(ix));
        }
        if self.view.selected() == Some(ix) {
            self.quote(ix);
        } else {
            // a guard: `hit` gives no hidden row
            self.view.unfold_to(ix);
            self.view.select(Some(ix));
        }
        false
    }

    /// The word `outline`, or its button: fold all, or open all while folded.
    fn outline_toggle(&self) -> Action {
        match self.view.outline() {
            true => Action::UnfoldAll,
            false => Action::FoldAll,
        }
    }

    /// A tap on column `x` of the phone's bar, `cols` wide: the button
    /// there does what its key does; a gap between two does nothing.
    fn press(&mut self, cols: u16, x: u16) -> bool {
        let Some((_, button)) = draw::buttons(cols, &self.mode)
            .into_iter()
            .find(|(at, _)| at.contains(&x))
        else {
            return false;
        };
        self.act(match button {
            Button::Prev => Action::SelectPrev,
            Button::Next => Action::SelectNext,
            Button::Quote => Action::Quote,
            Button::Note => Action::Note(NoteKind::Comment),
            Button::Outline => self.outline_toggle(),
            Button::Pdf => Action::Pdf,
            Button::Cancel => Action::Cancel,
            Button::Submit => Action::Submit,
        })
    }

    /// Folds or opens the section row `ix` is in, or says it is in none:
    /// that the page has none, when that is why.
    fn toggle_fold(&mut self, ix: usize) {
        if self.view.toggle_fold(ix) {
            self.unsay();
        } else if self.view.has_sections() {
            self.say(NO_SECTION);
        } else {
            self.say(NO_SECTIONS);
        }
    }

    /// Selects and shows the next block (the one before, going `back`) whose
    /// text has `pat` in it, from the selected block on, or with none from
    /// the top of the pane. Past the end of the page it goes on from the
    /// other end, and says so. Every block is searched, those a fold hides
    /// too: the section of a match is opened.
    fn find(&mut self, pat: &str, back: bool) {
        let from = match self.view.selected() {
            Some(ix) => ix as i64 + if back { -1 } else { 1 },
            None => self.view.hit(0).unwrap_or(0) as i64 - i64::from(back),
        };
        match search(self.view.rows(), pat, from, back) {
            Some((ix, wrapped)) => {
                self.view.unfold_to(ix);
                self.view.select(Some(ix));
                self.view.reveal(ix);
                if wrapped {
                    self.say("search wrapped");
                } else {
                    self.unsay();
                }
            }
            None => self.say(&format!("not found: {pat}")),
        }
    }

    /// A paste goes to the line being typed, as one line: its newlines and
    /// tabs are spaces. On the page it is nothing (`ui/app.ts:727-734`).
    pub(super) fn paste(&mut self, pasted: &str) {
        if let Mode::Prompt(_, text) | Mode::Search(_, text) = &mut self.mode {
            text.push_str(&input::pasted(pasted));
            self.dirty = true;
        }
    }

    // ---- the review ----

    /// Row `ix` goes to the agent as a quote.
    fn quote(&mut self, ix: usize) {
        let status = self.review.quote(&self.view.rows()[ix], ix, Instant::now());
        self.sent(&status);
    }

    /// A note of `kind` on row `ix` goes to the agent.
    fn note(&mut self, ix: usize, kind: NoteKind, text: &str) {
        let status = self.review.submit(&self.view.rows()[ix], ix, kind, text);
        self.sent(&status);
    }

    /// Something went to the agent, or did not, as `status` says: the bar
    /// says so, and the rows show what the file now has notes on. No status
    /// is one tap's second quote: nothing happened.
    fn sent(&mut self, status: &str) {
        if status.is_empty() {
            return;
        }
        self.say(status);
        self.noted = self.review.load_noted();
        self.view.set_noted(&self.noted);
    }
}

/// The first of `rows` from row `from` on (backwards when `back`) whose text
/// has `pat` in it, and whether finding it took going round the end of the
/// page. Capitals in `pat` make them count; without any they do not.
fn search(rows: &[RowView], pat: &str, from: i64, back: bool) -> Option<(usize, bool)> {
    let n = rows.len() as i64;
    if pat.is_empty() || n == 0 {
        return None;
    }
    let fold = !pat.chars().any(char::is_uppercase);
    let hit = |row: &RowView| match fold {
        true => row.text.to_lowercase().contains(pat),
        false => row.text.contains(pat),
    };
    let dir = if back { -1 } else { 1 };
    (0..n)
        .map(|step| from + dir * step)
        .find(|at| hit(&rows[at.rem_euclid(n) as usize]))
        .map(|at| (at.rem_euclid(n) as usize, at < 0 || at >= n))
}

#[cfg(test)]
mod tests {
    use std::path::Path;
    use std::sync::mpsc;
    use std::{fs, io};

    use ratatui_image::picker::Picker;

    use super::*;
    use crate::app::testing::*;
    use crate::doc;
    use crate::out::Out;
    use crate::page::Budgets;
    use crate::page::Device;
    use crate::render::Renderer;
    use crate::review::Review;

    #[test]
    fn keys_scroll_and_select() {
        // 5 lines of page over 8 of rows
        let (mut app, _rx) = app(DOC, 6, None);
        assert_eq!((app.view.total(), app.view.top()), (8, 0));
        keys(&mut app, "j");
        assert_eq!(app.view.top(), 2);
        keys(&mut app, "G");
        assert_eq!(app.view.top(), 3);
        keys(&mut app, "gg");
        assert_eq!(app.view.top(), 0);
        // half of 5 lines, rounded
        app.act(Action::HalfPage(1));
        assert_eq!(app.view.top(), 3);
        app.act(Action::Page(-1));
        assert_eq!(app.view.top(), 0);
        app.act(Action::Page(1));
        assert_eq!(app.view.top(), 3);
        keys(&mut app, "gg}}");
        assert_eq!(app.view.selected(), Some(1));
        keys(&mut app, "{");
        assert_eq!(app.view.selected(), Some(0));
        assert!(!key(&mut app, KeyCode::Esc));
        assert_eq!(app.view.selected(), None);
        assert!(key(&mut app, KeyCode::Char('q')));
    }

    #[test]
    fn only_what_changes_the_screen_draws_a_frame() {
        let (mut app, _rx) = app(DOC, 12, None);
        app.dirty = false;
        mouse(&mut app, MouseEventKind::Moved, 3);
        keys(&mut app, "x");
        assert!(!app.dirty);
        // the pending key shows in the bar
        keys(&mut app, "g");
        assert!(app.dirty);
    }

    #[test]
    fn click_selects_then_quotes() {
        let (mut app, _rx) = app(DOC, 12, None);
        tap(&mut app, 2);
        assert_eq!(app.view.selected(), Some(1));
        assert_eq!(app.status, "");
        // on another row: that one is selected
        tap(&mut app, 5);
        assert_eq!(app.view.selected(), Some(2));
        assert_eq!(app.status, "");
        // on the selected row: quoted, which with no agent only says so
        tap(&mut app, 4);
        assert_eq!(app.view.selected(), Some(2));
        assert_eq!(app.status, PREVIEW_HINT);
    }

    /// A pane wider than the page: the page is 297 columns in the middle of
    /// it, and a tap on a row's line selects it from the margin too (the
    /// tap of `tap` is on column 20, and the page starts on column 50).
    #[test]
    fn a_tap_beside_a_page_narrower_than_its_pane_selects() {
        let (mut app, _rx) = app(DOC, 12, None);
        app.resized((400, 12));
        assert_eq!(app.view.page_cols(), 297);
        tap(&mut app, 4);
        assert_eq!(app.view.selected(), Some(2));
    }

    /// The same pane, and a heading with a fold mark: the margin left of
    /// the page is the mark's, as far as the fourth column after it.
    #[test]
    fn a_tap_beside_a_page_narrower_than_its_pane_folds_at_a_mark() {
        let (mut app, _rx) = app(LAYERED, 20, None);
        app.resized((400, 20));
        keys(&mut app, "zM");
        let one = app.view.row_top(2) as u16;
        tap(&mut app, one);
        assert!(!app.view.hidden(3));
        assert_eq!(app.view.selected(), None);
        // the gutter is column 50
        tap_at(&mut app, 54, one);
        assert!(app.view.hidden(3));
        assert_eq!(app.view.selected(), None);
        tap_at(&mut app, 55, one);
        assert!(app.view.hidden(3));
        assert_eq!(app.view.selected(), Some(2));
        // the margin right of the page selects, as the page does
        app.view.select(None);
        tap_at(&mut app, 399, one);
        assert_eq!(app.view.selected(), Some(2));
    }

    #[test]
    fn one_tap_as_several_events() {
        let (down, up) = (
            MouseEventKind::Down(MouseButton::Left),
            MouseEventKind::Up(MouseButton::Left),
        );
        let (mut app, _rx) = app(DOC, 12, None);
        // a release without its press
        mouse(&mut app, up, 2);
        assert_eq!(app.view.selected(), None);
        // a drag
        mouse(&mut app, down, 2);
        mouse(&mut app, up, 6);
        assert_eq!(app.view.selected(), None);
        // a tap, and its release again: selected, not quoted
        tap(&mut app, 2);
        mouse(&mut app, up, 2);
        assert_eq!((app.view.selected(), app.status.as_str()), (Some(1), ""));
        // below the last row, and on the bar: nothing
        tap(&mut app, 9);
        tap(&mut app, 11);
        assert_eq!((app.view.selected(), app.status.as_str()), (Some(1), ""));
    }

    #[test]
    fn quote_and_note_want_a_selection() {
        let (mut app, _rx) = app(DOC, 12, Some("block:1"));
        assert!(!key(&mut app, KeyCode::Enter));
        assert_eq!(app.status, SELECT_HINT);
        app.unsay();
        keys(&mut app, "a");
        assert_eq!(app.status, SELECT_HINT);
        assert_eq!(app.mode, Mode::default());
    }

    #[test]
    fn prompt_types_a_note() {
        let (mut app, _rx) = app(DOC, 12, Some("block:1"));
        keys(&mut app, "}a");
        assert_eq!(app.mode, Mode::Prompt(NoteKind::Comment, String::new()));
        // keys are text now, q and all
        keys(&mut app, "why q?x");
        assert!(!key(&mut app, KeyCode::Backspace));
        assert!(!key(&mut app, KeyCode::Tab));
        assert_eq!(
            app.mode,
            Mode::Prompt(NoteKind::Question, "why q?".to_string())
        );
        assert!(!key(&mut app, KeyCode::Tab));
        assert!(!key(&mut app, KeyCode::Tab));
        assert_eq!(
            app.mode,
            Mode::Prompt(NoteKind::Comment, "why q?".to_string())
        );
        // the page is not clicked under a prompt
        tap(&mut app, 4);
        assert_eq!(app.view.selected(), Some(0));
        assert!(!key(&mut app, KeyCode::Enter));
        assert_eq!(app.mode, Mode::default());
        // c opens it for a revision; Esc leaves it and keeps the selection
        keys(&mut app, "c");
        assert_eq!(app.mode, Mode::Prompt(NoteKind::Revise, String::new()));
        assert!(!key(&mut app, KeyCode::Esc));
        assert_eq!(app.mode, Mode::default());
        assert_eq!(app.view.selected(), Some(0));
    }

    #[test]
    fn a_tap_on_the_selection_quotes_it_once() {
        let (mut app, _rx, fake, dir) = reviewing(DOC, 12, Some("AG"));
        tap(&mut app, 2);
        assert_eq!(fake.calls().len(), 0);
        // the tap again, which a phone may send twice
        tap(&mut app, 2);
        tap(&mut app, 2);
        let sent = "\x1b[200~[review plan.md § Title]\n> alpha one\n\n\x1b[201~";
        assert_eq!(fake.calls(), [["send", "-b", "AG", sent]]);
        assert_eq!(app.status, "quoted to agent");
        // the row has its mark, by the id the file has it under
        let noted: Vec<bool> = app.view.rows().iter().map(|r| r.noted).collect();
        assert_eq!(noted, [false, true, false, false]);
        let log = fs::read_to_string(dir.join("plan.md.review.jsonl")).unwrap();
        let entry: serde_json::Value = serde_json::from_str(log.trim()).unwrap();
        assert_eq!(entry["key"], app.view.rows()[1].id.as_str());
        assert_eq!(
            (&entry["kind"], &entry["block"]),
            (&"quote".into(), &1.into())
        );
        // a new layout keeps the mark
        app.resized((30, 12));
        assert!(app.view.rows()[1].noted);
    }

    #[test]
    fn the_prompt_sends_a_note() {
        let (mut app, _rx, fake, dir) = reviewing(DOC, 12, Some("AG"));
        keys(&mut app, "}}a");
        keys(&mut app, " why?");
        assert!(!key(&mut app, KeyCode::Tab));
        assert!(!key(&mut app, KeyCode::Enter));
        assert_eq!(
            fake.calls(),
            [
                vec![
                    "send",
                    "-b",
                    "AG",
                    "[review plan.md § Title] question on \"alpha one\": why?"
                ],
                vec!["send-key", "-b", "AG", "enter"]
            ]
        );
        assert_eq!(app.status, "question sent to agent, saved");
        assert!(app.view.rows()[1].noted);
        // an empty note is not one
        keys(&mut app, "a ");
        assert!(!key(&mut app, KeyCode::Enter));
        assert_eq!(fake.calls().len(), 2);
        // the marks are there the next time the file is opened
        let review = Review::new(&dir.join("plan.md"), None, fake.clone());
        let (tx, _rx2) = mpsc::channel();
        let (_, meter) = Out::new(Box::new(io::sink()), None, None);
        let mut again = App::new(
            review,
            dir.join("plan.md"),
            doc::parse(DOC, Path::new(".")),
            Renderer::spawn(tx),
            Picker::halfblocks(),
            meter,
            Budgets::default(),
        );
        again.resized((40, 12));
        let noted: Vec<bool> = again.view.rows().iter().map(|r| r.noted).collect();
        assert_eq!(noted, [false, true, false, false]);
    }

    #[test]
    fn a_paste_into_the_prompt_is_one_line() {
        let (mut app, _rx, fake, _dir) = reviewing(DOC, 12, Some("AG"));
        keys(&mut app, "}a");
        keys(&mut app, "see ");
        app.dirty = false;
        paste(&mut app, "one\r\ntwo\n\n\tthree\x1b[201~\x07 jq");
        // not sent by its newline, and none of it a key of the page
        assert_eq!(
            app.mode,
            Mode::Prompt(NoteKind::Comment, "see one two three[201~ jq".to_string())
        );
        assert_eq!(fake.calls().len(), 0);
        assert_eq!(app.view.selected(), Some(0));
        assert!(app.dirty);
    }

    #[test]
    fn a_paste_leaves_out_c1_controls() {
        let (mut note, _rx, _fake, _dir) = reviewing(DOC, 12, Some("AG"));
        keys(&mut note, "}a");
        paste(&mut note, "a\u{9b}201~b");
        assert_eq!(
            note.mode,
            Mode::Prompt(NoteKind::Comment, "a201~b".to_string())
        );
        let (mut search, _rx) = app(DOC, 12, None);
        keys(&mut search, "/");
        paste(&mut search, "Be\u{9b}ta");
        assert_eq!(search.mode, Mode::Search(false, "Beta".to_string()));
    }

    #[test]
    fn a_paste_into_the_search_is_one_line() {
        let (mut app, _rx) = app(DOC, 12, None);
        keys(&mut app, "/");
        paste(&mut app, "Beta\ntwo\n");
        assert_eq!(app.mode, Mode::Search(false, "Beta two ".to_string()));
        assert!(!key(&mut app, KeyCode::Backspace));
        assert!(!key(&mut app, KeyCode::Enter));
        assert_eq!(app.view.selected(), Some(2));
    }

    #[test]
    fn a_paste_on_the_page_is_ignored() {
        let (mut app, _rx, fake, _dir) = reviewing(DOC, 12, Some("AG"));
        keys(&mut app, "}");
        let top = app.view.top();
        app.dirty = false;
        // every one of these is a key of the page
        paste(&mut app, "y\nj}a why\nq");
        assert_eq!(app.mode, Mode::default());
        assert_eq!((app.view.selected(), app.view.top()), (Some(0), top));
        assert_eq!(fake.calls().len(), 0);
        assert_eq!(app.status, "");
        assert!(!app.dirty);
    }

    #[test]
    fn no_prompt_without_an_agent() {
        let (mut app, _rx) = app(DOC, 12, None);
        keys(&mut app, "}a");
        assert_eq!(app.mode, Mode::default());
        assert_eq!(app.status, PREVIEW_HINT);
    }

    #[test]
    fn search_selects_the_next_match() {
        let rows = |app: &App| app.view.rows().to_vec();
        let (mut app, _rx) = app(DOC, 12, None);
        assert_eq!(
            rows(&app).iter().map(|r| &r.text[..]).collect::<Vec<_>>(),
            ["Title", "alpha one", "Beta two", "gamma three"]
        );
        // from the top of the pane; case does not count
        keys(&mut app, "/beta");
        assert_eq!(app.mode, Mode::Search(false, "beta".to_string()));
        assert!(!key(&mut app, KeyCode::Enter));
        assert_eq!(app.mode, Mode::default());
        assert_eq!((app.view.selected(), app.status.as_str()), (Some(2), ""));
        // n: from the block after, round the end
        keys(&mut app, "n");
        assert_eq!(app.view.selected(), Some(2));
        assert_eq!(app.status, "search wrapped");
        // a capital makes case count
        keys(&mut app, "/Alpha");
        assert_eq!(app.status, "");
        assert!(!key(&mut app, KeyCode::Enter));
        assert_eq!(app.view.selected(), Some(2));
        assert_eq!(app.status, "not found: Alpha");
        // every row has an "a" but "Title": forwards, backwards, and N against it
        keys(&mut app, "/a");
        assert!(!key(&mut app, KeyCode::Enter));
        assert_eq!((app.view.selected(), app.status.as_str()), (Some(3), ""));
        keys(&mut app, "N");
        assert_eq!(app.view.selected(), Some(2));
        keys(&mut app, "n");
        assert_eq!((app.view.selected(), app.status.as_str()), (Some(3), ""));
        keys(&mut app, "n");
        assert_eq!(app.view.selected(), Some(1));
        assert_eq!(app.status, "search wrapped");
        keys(&mut app, "?");
        assert_eq!(app.status, "");
        assert!(!key(&mut app, KeyCode::Enter));
        // an empty pattern is the last one, in the new direction
        assert_eq!(app.view.selected(), Some(3));
        assert_eq!(app.status, "search wrapped");
        keys(&mut app, "n");
        assert_eq!((app.view.selected(), app.status.as_str()), (Some(2), ""));
        // Esc, and Backspace on an empty search, leave it
        keys(&mut app, "/x");
        assert!(!key(&mut app, KeyCode::Backspace));
        assert_eq!(app.mode, Mode::Search(false, String::new()));
        assert!(!key(&mut app, KeyCode::Backspace));
        assert_eq!(app.mode, Mode::default());
        keys(&mut app, "/x");
        assert!(!key(&mut app, KeyCode::Esc));
        assert_eq!(app.mode, Mode::default());
        assert_eq!(app.view.selected(), Some(2));
    }

    const LAYERED: &str = "# T\n\nabs\n\n## One\n\nalpha\n\n## Two\n\nbeta\n";

    #[test]
    fn zm_folds_and_zr_opens() {
        let (mut app, _rx) = app(LAYERED, 20, None);
        keys(&mut app, "zM");
        assert!(app.view.hidden(3) && app.view.hidden(5));
        assert_eq!(app.status, "outline: zR opens all");
        keys(&mut app, "zR");
        assert!(!app.view.hidden(3) && !app.view.hidden(5));
        assert_eq!(app.status, "");
    }

    #[test]
    fn tab_toggles_the_selected_section() {
        let (mut app, _rx) = app(LAYERED, 20, None);
        keys(&mut app, "}}}"); // T, abs, One
        key(&mut app, KeyCode::Tab);
        assert!(app.view.hidden(3) && !app.view.hidden(5));
        // za is the same key: open again
        keys(&mut app, "za");
        assert!(!app.view.hidden(3));
        assert_eq!(app.status, "");
    }

    #[test]
    fn a_toggle_wants_a_selection_and_a_section() {
        let (mut app, _rx) = app(LAYERED, 20, None);
        key(&mut app, KeyCode::Tab);
        assert_eq!(app.status, SELECT_HINT);
        assert!(!app.view.hidden(3));
        // the abstract is in no section
        keys(&mut app, "}}");
        assert_eq!(app.view.rows()[1].kind, "abstract");
        key(&mut app, KeyCode::Tab);
        assert_eq!(app.status, "no section here");
        assert!(!app.view.hidden(3) && !app.view.hidden(5));
    }

    #[test]
    fn a_toggle_on_a_page_with_no_sections_says_so() {
        let (mut app, _rx) = app("alpha\n\nbeta\n", 20, None);
        keys(&mut app, "}");
        key(&mut app, KeyCode::Tab);
        assert_eq!(app.status, "no sections to fold");
        app.unsay();
        keys(&mut app, "za");
        assert_eq!(app.status, "no sections to fold");
    }

    #[test]
    fn a_toggle_at_a_row_folds_its_section_whatever_is_selected() {
        let (mut app, _rx) = app(LAYERED, 20, None);
        assert!(!app.act(Action::ToggleFoldAt(4)));
        assert!(app.view.hidden(5) && !app.view.hidden(3));
        assert_eq!(app.view.selected(), None);
        assert!(!app.act(Action::ToggleFoldAt(1)));
        assert_eq!(app.status, "no section here");
    }

    #[test]
    fn a_search_opens_the_section_it_finds_in() {
        let (mut app, _rx) = app(LAYERED, 20, None);
        keys(&mut app, "zM/beta");
        key(&mut app, KeyCode::Enter);
        assert_eq!(app.view.selected(), Some(5));
        assert!(!app.view.hidden(5) && app.view.hidden(3));
    }

    #[test]
    fn a_folded_heading_is_quoted_as_before() {
        let (mut app, _rx, fake, _dir) = reviewing(LAYERED, 20, Some("AG"));
        keys(&mut app, "zM}}}y");
        assert_eq!(app.view.selected(), Some(2));
        assert!(app.view.hidden(3));
        let sent = "\x1b[200~[review plan.md]\n> One\n\n\x1b[201~";
        assert_eq!(fake.calls(), [["send", "-b", "AG", sent]]);
        assert_eq!(app.status, "quoted to agent");
    }

    #[test]
    fn folding_a_page_with_no_sections_says_so() {
        let (mut app, _rx) = app("alpha\n\nbeta\n", 20, None);
        keys(&mut app, "zM");
        assert_eq!(app.status, "no sections to fold");
        assert!(!app.view.outline());
    }

    /// The line of the heading "One", the page not scrolled.
    fn one(app: &App) -> u16 {
        assert_eq!(app.view.top(), 0);
        app.view.row_top(2) as u16
    }

    /// On the phone the page has one column right of it, not two, so in a
    /// pane of 401 columns its gutter is column 51, not 50: the zone follows.
    #[test]
    fn on_the_phone_the_fold_zone_starts_at_the_pages_gutter() {
        let (mut app, _rx) = app(LAYERED, 20, None);
        app.resized((401, 20));
        assert_eq!(page_left(401, app.view.device()), 50);
        app.view.resize((0, 0), 401, 19, Device::Phone);
        assert_eq!(page_left(401, app.view.device()), 51);
        keys(&mut app, "zM");
        let one = app.view.row_top(2) as u16;
        tap_at(&mut app, 55, one);
        assert!(!app.view.hidden(3));
        assert_eq!(app.view.selected(), None);
        tap_at(&mut app, 56, one);
        assert!(!app.view.hidden(3));
        assert_eq!(app.view.selected(), Some(2));
        // a pane of the phone's size: the zone is the first five columns
        app.resized((44, 20));
        app.view.select(None);
        keys(&mut app, "zM");
        assert!(app.view.hidden(3));
        let one = app.view.row_top(2) as u16;
        tap_at(&mut app, 4, one);
        assert!(!app.view.hidden(3));
        assert_eq!(app.view.selected(), None);
    }

    /// The phone's bar, 44 columns: its line, and a column inside each
    /// button (0..8, 8..17, 17..26, 26..35, 35..44; typing, 26..35 and
    /// 35..44).
    const LOW: u16 = 35;
    const PREV: u16 = 3;
    const NEXT: u16 = 10;
    const QUOTE: u16 = 17;
    const NOTE: u16 = 24;
    const OUTLINE: u16 = 32;
    const CANCEL: u16 = 30;
    const SEND: u16 = 40;

    #[test]
    fn on_the_phone_the_arrows_step_through_the_blocks() {
        let (mut app, _rx, _) = on_phone(DOC, None);
        assert_eq!(app.page_lines(), 35);
        tap_at(&mut app, NEXT, LOW);
        assert_eq!(app.view.selected(), Some(0));
        tap_at(&mut app, NEXT, LOW);
        assert_eq!(app.view.selected(), Some(1));
        tap_at(&mut app, PREV, LOW);
        assert_eq!(app.view.selected(), Some(0));
        // every column is a button's: the first and the last of ↑ and ↓
        tap_at(&mut app, 7, LOW);
        assert_eq!(app.view.selected(), Some(1));
        tap_at(&mut app, 6, LOW);
        assert_eq!(app.view.selected(), Some(0));
        tap_at(&mut app, 13, LOW);
        assert_eq!(app.view.selected(), Some(1));
        tap_at(&mut app, 0, LOW);
        assert_eq!(app.view.selected(), Some(0));
    }

    #[test]
    fn on_the_phone_quote_is_a_button_and_a_message_leaves_the_others() {
        let (mut app, _rx, fake) = on_phone(DOC, Some("AG"));
        tap_at(&mut app, NEXT, LOW);
        tap_at(&mut app, QUOTE, LOW);
        assert_eq!(app.status, "quoted to agent");
        assert!(fake.calls().iter().any(|c| c[0] == "send"));
        // under the message, the next button still works
        tap_at(&mut app, NEXT, LOW);
        assert_eq!(app.view.selected(), Some(1));
    }

    #[test]
    fn on_the_phone_note_needs_a_block() {
        let (mut app, _rx, _) = on_phone(DOC, Some("AG"));
        tap_at(&mut app, NOTE, LOW);
        assert_eq!(app.status, SELECT_HINT);
        assert_eq!(app.mode, Mode::default());
    }

    #[test]
    fn on_the_phone_outline_is_a_button() {
        let (mut app, _rx, _) = on_phone(LAYERED, None);
        tap_at(&mut app, OUTLINE, LOW);
        assert!(app.view.outline());
        assert!(app.view.hidden(3));
        tap_at(&mut app, OUTLINE, LOW);
        assert!(!app.view.outline());
        assert!(!app.view.hidden(3));
    }

    #[test]
    fn on_the_phone_a_note_is_sent_by_button() {
        let (mut app, _rx, fake) = on_phone(DOC, Some("AG"));
        tap_at(&mut app, NEXT, LOW);
        tap_at(&mut app, NOTE, LOW);
        assert_eq!(app.mode, Mode::Prompt(NoteKind::Comment, String::new()));
        keys(&mut app, "why?");
        // a tap on the page under the prompt does nothing
        tap_at(&mut app, 20, 2);
        assert_eq!(app.view.selected(), Some(0));
        tap_at(&mut app, SEND, LOW);
        assert_eq!(app.mode, Mode::default());
        let sent: Vec<String> = fake.calls().into_iter().flatten().collect();
        assert!(sent.iter().any(|a| a.contains("why?")), "{sent:?}");
    }

    #[test]
    fn on_the_phone_a_tap_on_the_line_typed_does_nothing() {
        let (mut app, _rx, fake) = on_phone(DOC, Some("AG"));
        tap_at(&mut app, NEXT, LOW);
        tap_at(&mut app, NOTE, LOW);
        keys(&mut app, "why?");
        let typing = app.mode.clone();
        // the typed line is the bar's left 26 columns, up to the buttons
        for x in [0, 10, 25] {
            tap_at(&mut app, x, LOW);
            assert_eq!(app.mode, typing, "column {x}");
        }
        assert!(fake.calls().iter().all(|c| c[0] != "send"), "nothing sent");
        // the buttons still take a tap: cancel's first column
        tap_at(&mut app, 26, LOW);
        assert_eq!(app.mode, Mode::default());
    }

    #[test]
    fn on_the_phone_a_search_is_given_up_by_button() {
        let (mut app, _rx, _) = on_phone(DOC, None);
        keys(&mut app, "/cache");
        assert_eq!(app.mode, Mode::Search(false, "cache".to_string()));
        tap_at(&mut app, CANCEL, LOW);
        assert_eq!(app.mode, Mode::default());
        assert_eq!(app.view.selected(), None);
    }

    const SHOW: &str = "client.keyboard.show";
    const HIDE: &str = "client.keyboard.hide";

    #[test]
    fn on_the_phone_a_tap_puts_the_keyboard_down() {
        let (mut app, _rx, fake) = on_phone(DOC, None);
        tap(&mut app, 2);
        assert_eq!(app.view.selected(), Some(1));
        assert_eq!(keyboard_calls(&fake, 1), [HIDE]);
        // the client is the phone's
        let call = fake.calls().into_iter().find(|c| c[0] == "-C").unwrap();
        assert_eq!(call, ["-C", "phone", "do", HIDE]);
        // and a tap on a button too
        tap_at(&mut app, NEXT, LOW);
        assert_eq!(keyboard_calls(&fake, 2), [HIDE, HIDE]);
    }

    #[test]
    fn on_the_phone_a_note_brings_the_keyboard_up_and_send_takes_it_down() {
        let (mut app, _rx, fake) = on_phone(DOC, Some("AG"));
        tap_at(&mut app, NEXT, LOW);
        tap_at(&mut app, NOTE, LOW);
        assert_eq!(keyboard_calls(&fake, 2), [HIDE, SHOW]);
        keys(&mut app, "why?");
        tap_at(&mut app, SEND, LOW);
        assert_eq!(keyboard_calls(&fake, 3), [HIDE, SHOW, HIDE]);
    }

    #[test]
    fn on_the_phone_a_search_by_key_brings_the_keyboard_up_and_esc_down() {
        let (mut app, _rx, fake) = on_phone(DOC, None);
        keys(&mut app, "/ca");
        assert_eq!(keyboard_calls(&fake, 1), [SHOW]);
        key(&mut app, KeyCode::Esc);
        assert_eq!(keyboard_calls(&fake, 2), [SHOW, HIDE]);
        // keys on the page ask nothing
        keys(&mut app, "}}");
        assert_eq!(keyboard_calls(&fake, 3), [SHOW, HIDE]);
    }

    #[test]
    fn on_the_mac_the_keyboard_is_not_asked_for() {
        let (mut app, _rx, fake, _dir) = reviewing(DOC, 12, Some("AG"));
        tap(&mut app, 2);
        keys(&mut app, "a");
        key(&mut app, KeyCode::Esc);
        assert!(keyboard_calls(&fake, 1).is_empty());
    }

    #[test]
    fn a_phone_that_refuses_changes_nothing() {
        let asleep = "Error: \"iPhone\" is waiting to reconnect";
        let (mut app, _rx, fake) = on_phone_with(DOC, None, Some(asleep));
        tap(&mut app, 2);
        assert_eq!(keyboard_calls(&fake, 1), [HIDE]);
        assert_eq!(app.view.selected(), Some(1));
        assert_eq!(app.status, "");
    }

    #[test]
    fn a_tap_on_the_mark_folds_and_does_not_select() {
        let (mut app, _rx) = app(LAYERED, 20, None);
        keys(&mut app, "zM");
        let one = one(&app);
        tap_at(&mut app, 0, one);
        assert!(!app.view.hidden(3));
        assert_eq!(app.view.selected(), None);
        tap_at(&mut app, 4, one); // the zone's last column
        assert!(app.view.hidden(3));
        assert_eq!(app.view.selected(), None);
    }

    #[test]
    fn a_tap_on_the_mark_of_the_selected_heading_does_not_quote() {
        let (mut app, _rx, fake, _dir) = reviewing(LAYERED, 20, Some("AG"));
        keys(&mut app, "zM}}}");
        assert_eq!(app.view.selected(), Some(2));
        let one = one(&app);
        tap_at(&mut app, 0, one);
        assert!(!app.view.hidden(3));
        assert!(fake.calls().is_empty());
    }

    #[test]
    fn a_tap_right_of_the_zone_selects_as_before() {
        let (mut app, _rx) = app(LAYERED, 20, None);
        keys(&mut app, "zM");
        let one = one(&app);
        tap_at(&mut app, 5, one);
        assert_eq!(app.view.selected(), Some(2));
        assert!(app.view.hidden(3));
    }

    #[test]
    fn a_tap_in_the_zone_of_a_heading_with_no_mark_selects() {
        let (mut app, _rx) = app(LAYERED, 20, None); // nothing folded: no marks
        let one = one(&app);
        tap_at(&mut app, 0, one);
        assert_eq!(app.view.selected(), Some(2));
    }

    #[test]
    fn a_tap_in_the_zone_of_a_row_with_no_mark_selects() {
        let (mut app, _rx) = app(LAYERED, 20, None);
        keys(&mut app, "zM");
        // the abstract, while the headings have their marks
        let abs = app.view.row_top(1) as u16;
        tap_at(&mut app, 0, abs);
        assert_eq!(app.view.selected(), Some(1));
        assert!(app.view.hidden(3));
    }

    #[test]
    fn a_tap_on_outline_folds_all_and_again_opens_all() {
        let (mut app, _rx) = app(LAYERED, 20, None);
        tap_at(&mut app, 38, 19); // the bar is the last line
        assert!(app.view.outline() && app.view.hidden(3));
        assert_eq!(app.status, "outline: zR opens all");
        tap_at(&mut app, 31, 19); // the zone's first column
        assert!(!app.view.outline());
        assert_eq!(app.status, "");
        tap_at(&mut app, 30, 19); // left of it: nothing
        assert!(!app.view.outline());
        assert_eq!(app.view.selected(), None);
    }

    /// Three sections of twelve paragraphs: 82 lines, and an outline of 10.
    fn long() -> String {
        let mut src = "# T\n\nabs\n".to_string();
        for name in ["One", "Two", "Three"] {
            src += &format!("\n## {name}\n");
            for i in 0..12 {
                src += &format!("\n{name} {i}\n");
            }
        }
        src
    }

    /// The row of the heading "Three" in [`long`], and the line of the pane
    /// it is on.
    fn three(app: &App) -> (usize, i64) {
        let ix = (app.view.rows().iter())
            .position(|r| r.text.contains("Three"))
            .unwrap();
        (
            ix,
            i64::from(app.view.row_top(ix)) - i64::from(app.view.top()),
        )
    }

    #[test]
    fn zr_goes_back_to_where_zm_was_pressed() {
        let (mut app, _rx) = app(&long(), 20, None);
        app.act(Action::Page(1));
        app.act(Action::Page(1));
        let before = (app.view.anchor(), app.view.top());
        assert!(before.1 > 20);
        keys(&mut app, "zM");
        assert_eq!(app.view.top(), 0);
        keys(&mut app, "zR");
        assert_eq!((app.view.anchor(), app.view.top()), before);
    }

    #[test]
    fn a_heading_selected_in_the_outline_is_on_screen_after_zr() {
        let (mut app, _rx) = app(&long(), 20, None);
        app.act(Action::Page(1));
        keys(&mut app, "zM}}}}}");
        let (ix, line) = three(&app);
        assert_eq!((app.view.selected(), line), (Some(ix), 8));
        keys(&mut app, "zR");
        assert_eq!(three(&app), (ix, 8));
        assert_eq!(app.view.selected(), Some(ix));
    }

    #[test]
    fn a_heading_tapped_in_the_outline_is_on_screen_after_a_tap_on_outline() {
        let (mut app, _rx) = app(&long(), 20, None);
        app.act(Action::Page(1));
        tap_at(&mut app, 38, 19);
        assert!(app.view.outline());
        tap_at(&mut app, 20, 8);
        let (ix, line) = three(&app);
        assert_eq!((app.view.selected(), line), (Some(ix), 8));
        tap_at(&mut app, 33, 19);
        assert!(!app.view.outline());
        assert_eq!(three(&app), (ix, 8));
        // and by the key
        tap_at(&mut app, 38, 19);
        keys(&mut app, "{");
        keys(&mut app, "zR");
        let two = ix - 13;
        assert_eq!(app.view.selected(), Some(two));
        assert_eq!(app.view.row_top(two) - app.view.top(), 6);
    }

    #[test]
    fn a_tap_on_outline_of_a_page_with_no_sections_says_so() {
        let (mut app, _rx) = app("alpha\n\nbeta\n", 20, None);
        tap_at(&mut app, 38, 19);
        assert_eq!(app.status, "no sections to fold");
        assert!(!app.view.outline());
    }

    /// A phone's 44 columns: a status too long to stand clear of the word
    /// has the whole bar, and the word's place is not the word's then.
    #[test]
    fn outline_is_not_tapped_under_a_status_that_has_the_whole_bar() {
        let (mut app, _rx) = app(LAYERED, 20, None);
        app.resized((44, 20));
        let one = one(&app);
        tap(&mut app, one);
        tap(&mut app, one);
        assert_eq!(app.status, PREVIEW_HINT);
        tap_at(&mut app, 40, 19);
        assert!(!app.view.outline() && !app.view.hidden(3));
        assert_eq!(app.status, PREVIEW_HINT);
        // a status that leaves the word: a tap on it opens all
        keys(&mut app, "zM");
        assert_eq!(app.status, "outline: zR opens all");
        assert!(app.view.outline());
        tap_at(&mut app, 40, 19);
        assert!(!app.view.outline() && !app.view.hidden(3));
    }

    #[test]
    fn outline_is_not_tapped_under_a_prompt() {
        let (mut app, _rx) = app(LAYERED, 20, None);
        keys(&mut app, "/");
        tap_at(&mut app, 38, 19);
        assert!(!app.view.outline());
        assert_eq!(app.mode, Mode::Search(false, String::new()));
    }

    #[test]
    fn search_again_wants_a_search() {
        let (mut app, _rx) = app(DOC, 12, None);
        keys(&mut app, "n");
        assert_eq!(app.status, "no search yet: / or ?");
        // an empty first search is none
        app.unsay();
        keys(&mut app, "/");
        assert!(!key(&mut app, KeyCode::Enter));
        assert_eq!((app.view.selected(), app.status.as_str()), (None, ""));
    }

    #[test]
    fn search_brings_the_match_on_screen() {
        let (mut app, _rx) = app(DOC, 4, None);
        keys(&mut app, "/gamma");
        assert!(!key(&mut app, KeyCode::Enter));
        assert_eq!(app.view.selected(), Some(3));
        // 3 lines of page: the row's two are the last of them
        assert_eq!(app.view.top(), 5);
    }
}

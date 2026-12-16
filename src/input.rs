//! Keys and the mouse, as what they ask for (`onKey` and `onMouse` in
//! `ui/app.ts`). What an action does is the app's business.
use crossterm::event::{
    Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers, MouseButton, MouseEvent, MouseEventKind,
};

/// The columns from the left of the page, its gutter the first, where a tap
/// on a heading with a fold mark is one on the mark: it is one cell, and a
/// finger is wider.
pub const FOLD_ZONE: u16 = 5;
/// The lines `j` and `k` scroll by.
const STEP: i32 = 2;
/// The lines a notch of the wheel scrolls by where the cells are short, as a
/// Mac's are.
const WHEEL: i32 = 3;
/// A cell this many pixels tall or taller is a tall one: a notch of the wheel
/// scrolls by one line of them. A phone's are (25×55 px, where three lines
/// are a jump of 165 px); a Mac's are not (16×35 px).
const TALL_CELL: u16 = 48;

/// The lines a notch of the wheel scrolls by, where a cell is `cell_h` pixels
/// tall. Zero is a height not known yet.
pub fn wheel_rows(cell_h: u16) -> i32 {
    if cell_h >= TALL_CELL { 1 } else { WHEEL }
}

/// What a note says about its block.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoteKind {
    Comment,
    Question,
    Revise,
}

impl NoteKind {
    /// As the prompt and the note sent to the agent name it.
    pub fn label(self) -> &'static str {
        match self {
            NoteKind::Comment => "comment",
            NoteKind::Question => "question",
            NoteKind::Revise => "revise",
        }
    }

    /// The kind `Tab` turns this one into.
    pub fn next(self) -> NoteKind {
        match self {
            NoteKind::Comment => NoteKind::Question,
            NoteKind::Question => NoteKind::Revise,
            NoteKind::Revise => NoteKind::Comment,
        }
    }
}

/// What the keys go to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Mode {
    /// The page. `pending` is the first key of a two-key binding (`gg`, `zM`).
    Normal { pending: Option<char> },
    /// A note being typed.
    Prompt(NoteKind, String),
    /// A search being typed; backwards when true.
    Search(bool, String),
}

impl Default for Mode {
    fn default() -> Mode {
        Mode::Normal { pending: None }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    /// By lines.
    Scroll(i32),
    /// By notches of the wheel: 1 down, -1 up. `wheel_rows` is the lines in one.
    Wheel(i32),
    /// By half panes: 1 down, -1 up.
    HalfPage(i32),
    /// By panes: 1 down, -1 up.
    Page(i32),
    Top,
    Bottom,
    SelectNext,
    SelectPrev,
    /// The left button went down on column `x` of line `y` of the pane.
    Press {
        x: u16,
        y: u16,
    },
    /// The left button came up on column `x` of line `y` of the pane.
    Release {
        x: u16,
        y: u16,
    },
    /// Send the selected block as a quote.
    Quote,
    /// Make a PDF of the document and open it on the reader's device.
    Pdf,
    /// Open the prompt for a note on the selected block.
    Note(NoteKind),
    /// The prompt's next kind.
    CycleKind,
    /// A character for the prompt or the search.
    Type(char),
    Backspace,
    /// Send the note, or run the search.
    Submit,
    /// Leave the prompt or the search; on the page, drop the selection.
    Cancel,
    /// Open the search; backwards when true.
    Search(bool),
    /// The last search again; against its direction when true.
    SearchNext(bool),
    /// Fold every section: the outline.
    FoldAll,
    /// Open every section.
    UnfoldAll,
    /// Fold or open the selected row's section.
    ToggleFold,
    /// Fold or open the section of this row.
    ToggleFoldAt(usize),
    Quit,
}

/// What `ev` asks for in `mode`. The first key of a two-key binding asks for
/// nothing and is kept in `pending`; the next key completes it or drops both.
pub fn action(ev: &Event, mode: &mut Mode) -> Option<Action> {
    match ev {
        Event::Key(key) if key.kind != KeyEventKind::Release => match mode {
            Mode::Normal { pending } => normal(key, pending),
            Mode::Prompt(..) => typing(key, true),
            Mode::Search(..) => typing(key, false),
        },
        Event::Mouse(m) => match mode {
            Mode::Normal { pending } => {
                let action = mouse(m);
                if action.is_some() {
                    // a click is not the second key
                    *pending = None;
                }
                action
            }
            // the page is not clicked while a line is being typed: only the
            // phone's buttons are, and `tap` sees to that
            _ => match m.kind {
                MouseEventKind::Down(MouseButton::Left) | MouseEventKind::Up(MouseButton::Left) => {
                    mouse(m)
                }
                _ => None,
            },
        },
        _ => None,
    }
}

fn mouse(m: &MouseEvent) -> Option<Action> {
    Some(match m.kind {
        MouseEventKind::Down(MouseButton::Left) => Action::Press {
            x: m.column,
            y: m.row,
        },
        MouseEventKind::Up(MouseButton::Left) => Action::Release {
            x: m.column,
            y: m.row,
        },
        MouseEventKind::ScrollDown => Action::Wheel(1),
        MouseEventKind::ScrollUp => Action::Wheel(-1),
        _ => return None,
    })
}

/// A key on the page.
fn normal(key: &KeyEvent, pending: &mut Option<char>) -> Option<Action> {
    use Action::*;
    let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
    let alt = key.modifiers.contains(KeyModifiers::ALT);
    let first = pending.take();
    if ctrl {
        return Some(match key.code {
            KeyCode::Char('c') => Quit,
            KeyCode::Char('d') => HalfPage(1),
            KeyCode::Char('u') => HalfPage(-1),
            KeyCode::Char('f') => Page(1),
            KeyCode::Char('b') => Page(-1),
            _ => return None,
        });
    }
    if alt {
        return None;
    }
    if let Some(first) = first {
        // not a binding: both keys are dropped
        return Some(match (first, key.code) {
            ('g', KeyCode::Char('g')) => Top,
            ('g', KeyCode::Char('e')) => Bottom,
            (']', KeyCode::Char('p')) => SelectNext,
            ('[', KeyCode::Char('p')) => SelectPrev,
            ('Z', KeyCode::Char('Z')) => Quit,
            ('z', KeyCode::Char('M')) => FoldAll,
            ('z', KeyCode::Char('R')) => UnfoldAll,
            ('z', KeyCode::Char('a')) => ToggleFold,
            _ => return None,
        });
    }
    Some(match key.code {
        KeyCode::Char(c @ ('g' | ']' | '[' | 'Z' | 'z')) => {
            *pending = Some(c);
            return None;
        }
        KeyCode::Char('j') | KeyCode::Down => Scroll(STEP),
        KeyCode::Char('k') | KeyCode::Up => Scroll(-STEP),
        KeyCode::Char(' ') | KeyCode::PageDown => Page(1),
        KeyCode::Char('b') | KeyCode::PageUp => Page(-1),
        KeyCode::Home => Top,
        KeyCode::Char('G') | KeyCode::End => Bottom,
        KeyCode::Char('}') => SelectNext,
        KeyCode::Char('{') => SelectPrev,
        KeyCode::Char('y') | KeyCode::Enter => Quote,
        KeyCode::Char('a') => Note(NoteKind::Comment),
        KeyCode::Char('c') => Note(NoteKind::Revise),
        KeyCode::Char('/') => Search(false),
        KeyCode::Char('?') => Search(true),
        KeyCode::Char('n') => SearchNext(false),
        KeyCode::Char('N') => SearchNext(true),
        KeyCode::Tab => ToggleFold,
        KeyCode::Esc => Cancel,
        KeyCode::Char('p') => Pdf,
        KeyCode::Char('q') => Quit,
        _ => return None,
    })
}

/// A key in the prompt (`prompt`) or the search.
fn typing(key: &KeyEvent, prompt: bool) -> Option<Action> {
    use Action::*;
    let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
    let alt = key.modifiers.contains(KeyModifiers::ALT);
    Some(match key.code {
        KeyCode::Char('c') if ctrl => Quit,
        KeyCode::Esc => Cancel,
        KeyCode::Enter => Submit,
        KeyCode::Tab if prompt => CycleKind,
        KeyCode::Backspace => Backspace,
        KeyCode::Char(c) if !ctrl && !alt && !c.is_control() => Type(c),
        _ => return None,
    })
}

/// Pasted text as it goes into the prompt or the search: on one line, each
/// run of newlines and tabs a space, and no other control characters
/// (`ui/app.ts:728`). Unlike there, the C1 controls U+0080 to U+009F go too,
/// as in `review::clean`: a note is sent as typed input, where U+009B is CSI.
pub fn pasted(text: &str) -> String {
    let mut line = String::new();
    let mut gap = false;
    for c in text.chars() {
        if matches!(c, '\r' | '\n' | '\t') {
            if !gap {
                line.push(' ');
            }
            gap = true;
        } else {
            gap = false;
            if !matches!(c, '\0'..='\x1f' | '\x7f' | '\u{80}'..='\u{9f}') {
                line.push(c);
            }
        }
    }
    line
}

/// Pairs a release of the button with its press: a tap is both, on the same
/// line or the next, whatever their columns. A phone sends one tap as
/// several events, and a drag is not a tap (`ui/app.ts:744-755`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Clicks {
    press: Option<u16>,
}

impl Clicks {
    /// The button went down on line `y`.
    pub fn press(&mut self, y: u16) {
        self.press = Some(y);
    }

    /// The button came up on column `x` of line `y`: that place, when it is
    /// a tap. Not when no press came first, nor when the press was more than
    /// a line away.
    pub fn release(&mut self, x: u16, y: u16) -> Option<(u16, u16)> {
        let press = self.press.take()?;
        (press.abs_diff(y) <= 1).then_some((x, y))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pasted_text_is_one_line() {
        assert_eq!(pasted("a\r\nb\n\n\tc\td"), "a b c d");
        assert_eq!(pasted("\x1b[201~x\x07\x7f\0y\n"), "[201~xy ");
        // a control character does not join the gaps either side of it
        assert_eq!(pasted("a\n\x07\nb"), "a  b");
        assert_eq!(pasted("déjà vu — ½"), "déjà vu — ½");
        // the C1 controls go too: U+009B is CSI in one character
        assert_eq!(pasted("a\u{9b}201~b"), "a201~b");
        assert_eq!(pasted("x\u{85}\u{9d}y"), "xy");
    }

    fn key(code: KeyCode, mods: KeyModifiers) -> Event {
        Event::Key(KeyEvent::new(code, mods))
    }

    fn ch(c: char) -> Event {
        key(KeyCode::Char(c), KeyModifiers::NONE)
    }

    fn ctrl(c: char) -> Event {
        key(KeyCode::Char(c), KeyModifiers::CONTROL)
    }

    fn mouse_at(kind: MouseEventKind, row: u16) -> Event {
        Event::Mouse(MouseEvent {
            kind,
            column: 7,
            row,
            modifiers: KeyModifiers::NONE,
        })
    }

    /// One key on the page, nothing pending.
    fn on_page(ev: Event) -> Option<Action> {
        action(&ev, &mut Mode::default())
    }

    #[test]
    fn keys_map() {
        use Action::*;
        assert_eq!(on_page(ch('j')), Some(Scroll(2)));
        assert_eq!(on_page(ch('k')), Some(Scroll(-2)));
        assert_eq!(on_page(ctrl('d')), Some(HalfPage(1)));
        assert_eq!(on_page(ctrl('u')), Some(HalfPage(-1)));
        assert_eq!(on_page(ch(' ')), Some(Page(1)));
        assert_eq!(on_page(ch('b')), Some(Page(-1)));
        assert_eq!(on_page(ch('G')), Some(Bottom));
        assert_eq!(
            on_page(key(KeyCode::Char('G'), KeyModifiers::SHIFT)),
            Some(Bottom)
        );
        assert_eq!(on_page(ch('}')), Some(SelectNext));
        assert_eq!(on_page(ch('{')), Some(SelectPrev));
        assert_eq!(
            on_page(key(KeyCode::Enter, KeyModifiers::NONE)),
            Some(Quote)
        );
        assert_eq!(on_page(ch('y')), Some(Quote));
        assert_eq!(on_page(ch('a')), Some(Note(NoteKind::Comment)));
        assert_eq!(on_page(ch('c')), Some(Note(NoteKind::Revise)));
        assert_eq!(on_page(ch('/')), Some(Search(false)));
        assert_eq!(on_page(ch('?')), Some(Search(true)));
        assert_eq!(on_page(ch('n')), Some(SearchNext(false)));
        assert_eq!(on_page(ch('N')), Some(SearchNext(true)));
        assert_eq!(on_page(key(KeyCode::Esc, KeyModifiers::NONE)), Some(Cancel));
        assert_eq!(on_page(ch('q')), Some(Quit));
        assert_eq!(on_page(ctrl('c')), Some(Quit));
        assert_eq!(on_page(ch('x')), None);

        // g waits for the second key
        let mut mode = Mode::default();
        assert_eq!(action(&ch('g'), &mut mode), None);
        assert_eq!(mode, Mode::Normal { pending: Some('g') });
        assert_eq!(action(&ch('g'), &mut mode), Some(Top));
        assert_eq!(mode, Mode::default());
        // not a binding: both keys are dropped
        assert_eq!(action(&ch('g'), &mut mode), None);
        assert_eq!(action(&ch('j'), &mut mode), None);
        assert_eq!(mode, Mode::default());
        assert_eq!(action(&ch('j'), &mut mode), Some(Scroll(2)));

        // the prompt takes the keys as text
        let mut mode = Mode::Prompt(NoteKind::Comment, String::new());
        let tab = key(KeyCode::Tab, KeyModifiers::NONE);
        assert_eq!(action(&tab, &mut mode), Some(CycleKind));
        assert_eq!(action(&ch('q'), &mut mode), Some(Type('q')));
        assert_eq!(
            action(&key(KeyCode::Char('G'), KeyModifiers::SHIFT), &mut mode),
            Some(Type('G'))
        );
        assert_eq!(
            action(&key(KeyCode::Backspace, KeyModifiers::NONE), &mut mode),
            Some(Backspace)
        );
        assert_eq!(
            action(&key(KeyCode::Enter, KeyModifiers::NONE), &mut mode),
            Some(Submit)
        );
        assert_eq!(
            action(&key(KeyCode::Esc, KeyModifiers::NONE), &mut mode),
            Some(Cancel)
        );
        assert_eq!(action(&ctrl('c'), &mut mode), Some(Quit));
        assert_eq!(action(&ctrl('d'), &mut mode), None);
        // and so does the search, which has no kinds
        let mut mode = Mode::Search(false, String::new());
        assert_eq!(action(&ch('n'), &mut mode), Some(Type('n')));
        assert_eq!(action(&tab, &mut mode), None);
    }

    #[test]
    fn fold_keys_map() {
        use Action::*;
        // z waits for the second key, as g does
        for (second, asked) in [('M', FoldAll), ('R', UnfoldAll), ('a', ToggleFold)] {
            let mut mode = Mode::default();
            assert_eq!(action(&ch('z'), &mut mode), None);
            assert_eq!(mode, Mode::Normal { pending: Some('z') });
            assert_eq!(action(&ch(second), &mut mode), Some(asked), "z{second}");
            assert_eq!(mode, Mode::default());
        }
        // M and R come with Shift held
        let mut mode = Mode::Normal { pending: Some('z') };
        let shifted = key(KeyCode::Char('M'), KeyModifiers::SHIFT);
        assert_eq!(action(&shifted, &mut mode), Some(FoldAll));
        // not a binding: both keys are dropped
        let mut mode = Mode::default();
        assert_eq!(action(&ch('z'), &mut mode), None);
        assert_eq!(action(&ch('x'), &mut mode), None);
        assert_eq!(mode, Mode::default());
        // Tab on the page is za; in the prompt it is still the next kind
        let tab = key(KeyCode::Tab, KeyModifiers::NONE);
        assert_eq!(on_page(tab.clone()), Some(ToggleFold));
        let mut mode = Mode::Prompt(NoteKind::Comment, String::new());
        assert_eq!(action(&tab, &mut mode), Some(CycleKind));
    }

    #[test]
    fn key_releases_are_not_keys() {
        let mut release = KeyEvent::new(KeyCode::Char('q'), KeyModifiers::NONE);
        release.kind = KeyEventKind::Release;
        assert_eq!(on_page(Event::Key(release)), None);
    }

    #[test]
    fn mouse_maps() {
        use Action::*;
        let down = MouseEventKind::Down(MouseButton::Left);
        let up = MouseEventKind::Up(MouseButton::Left);
        assert_eq!(on_page(mouse_at(down, 5)), Some(Press { x: 7, y: 5 }));
        assert_eq!(on_page(mouse_at(up, 6)), Some(Release { x: 7, y: 6 }));
        assert_eq!(
            on_page(mouse_at(MouseEventKind::ScrollDown, 0)),
            Some(Wheel(1))
        );
        assert_eq!(
            on_page(mouse_at(MouseEventKind::ScrollUp, 0)),
            Some(Wheel(-1))
        );
        // the other buttons, and the mouse only moving, are nothing
        for kind in [
            MouseEventKind::Down(MouseButton::Right),
            MouseEventKind::Up(MouseButton::Middle),
            MouseEventKind::Drag(MouseButton::Left),
            MouseEventKind::Moved,
        ] {
            assert_eq!(on_page(mouse_at(kind, 5)), None, "{kind:?}");
        }
        // a click is not the second key of gg
        let mut mode = Mode::Normal { pending: Some('g') };
        assert_eq!(
            action(&mouse_at(down, 5), &mut mode),
            Some(Press { x: 7, y: 5 })
        );
        assert_eq!(mode, Mode::default());
        // under a prompt or a search a tap is passed on, for the phone's
        // buttons (`tap` takes no other), and the wheel is not
        for mut mode in [
            Mode::Prompt(NoteKind::Comment, String::new()),
            Mode::Search(false, String::new()),
        ] {
            let typing = mode.clone();
            assert_eq!(
                action(&mouse_at(down, 5), &mut mode),
                Some(Press { x: 7, y: 5 })
            );
            assert_eq!(
                action(&mouse_at(up, 5), &mut mode),
                Some(Release { x: 7, y: 5 })
            );
            assert_eq!(
                action(&mouse_at(MouseEventKind::ScrollDown, 5), &mut mode),
                None
            );
            assert_eq!(mode, typing);
        }
    }

    #[test]
    fn wheel_is_one_row_on_tall_cells() {
        // the phone: 25×55 px
        assert_eq!(wheel_rows(55), 1);
        assert_eq!(wheel_rows(48), 1);
        assert_eq!(wheel_rows(u16::MAX), 1);
    }

    #[test]
    fn wheel_is_three_rows_on_the_mac() {
        // the Mac: 16×35 px
        assert_eq!(wheel_rows(35), 3);
        assert_eq!(wheel_rows(47), 3);
        // and before the terminal has said
        assert_eq!(wheel_rows(0), 3);
        // j and k are two lines whatever the cell
        assert_eq!(on_page(ch('j')), Some(Action::Scroll(2)));
        assert_eq!(on_page(ch('k')), Some(Action::Scroll(-2)));
    }

    #[test]
    fn kinds_cycle() {
        let kinds = [NoteKind::Comment, NoteKind::Question, NoteKind::Revise];
        assert_eq!(kinds.map(NoteKind::next), [kinds[1], kinds[2], kinds[0]]);
        assert_eq!(
            kinds.map(NoteKind::label),
            ["comment", "question", "revise"]
        );
    }

    #[test]
    fn release_without_press_ignored() {
        let mut clicks = Clicks::default();
        assert_eq!(clicks.release(4, 7), None);
        // a press is used up by its release
        clicks.press(7);
        assert_eq!(clicks.release(4, 7), Some((4, 7)));
        assert_eq!(clicks.release(4, 7), None);
    }

    #[test]
    fn drag_ignored() {
        let mut clicks = Clicks::default();
        clicks.press(3);
        assert_eq!(clicks.release(4, 7), None);
        clicks.press(7);
        assert_eq!(clicks.release(4, 7), Some((4, 7)));
        // a line off is still a tap, either way; two are not
        clicks.press(7);
        assert_eq!(clicks.release(4, 8), Some((4, 8)));
        clicks.press(7);
        assert_eq!(clicks.release(4, 6), Some((4, 6)));
        clicks.press(7);
        assert_eq!(clicks.release(4, 9), None);
        // the drag used the press up
        assert_eq!(clicks.release(4, 3), None);
    }

    #[test]
    fn a_tap_is_where_the_button_came_up() {
        // the line rule is the lines': the release may be columns away
        let mut clicks = Clicks::default();
        clicks.press(7);
        assert_eq!(clicks.release(39, 8), Some((39, 8)));
        clicks.press(7);
        assert_eq!(clicks.release(0, 7), Some((0, 7)));
    }
}

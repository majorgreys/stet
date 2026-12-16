//! What the tests of the app share: an app with no terminal, and keys and
//! the mouse for it.
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver};

use crossterm::event::Event;
use ratatui_image::picker::Picker;

use super::App;
use crate::doc;
use crate::msg::Msg;
use crate::out::Out;
use crate::page::Budgets;
use crate::render::Renderer;
use crate::review::Review;
use crate::style::Dirs;
use crate::typeset::Settings;

pub(super) use crate::review::tests::{Fake, temp_dir};
pub(super) use crossterm::event::{
    KeyCode, KeyEvent, KeyModifiers, MouseButton, MouseEvent, MouseEventKind,
};

/// An app showing `src` in a pane of 40 × `lines`, the terminal not yet
/// having said its cell size: every row is its text. The receiver is the
/// render thread's, which lives as long as it.
pub(super) fn app(src: &str, lines: u16, agent: Option<&str>) -> (App, Receiver<Msg>) {
    let (app, rx, _, _) = reviewing(src, lines, agent);
    (app, rx)
}

/// The same, with the Rex its review sends through, which only records,
/// and the directory its `plan.md.review.jsonl` is written in.
pub(super) fn reviewing(
    src: &str,
    lines: u16,
    agent: Option<&str>,
) -> (App, Receiver<Msg>, Arc<Fake>, PathBuf) {
    let (tx, rx) = mpsc::channel();
    let (_, meter) = Out::new(Box::new(io::sink()), None, None);
    let (dir, fake) = (temp_dir("app"), Arc::new(Fake::default()));
    let review = Review::new(
        &dir.join("plan.md"),
        agent.map(str::to_string),
        fake.clone(),
    );
    let mut app = App::new(
        review.unfocused(),
        dir.join("plan.md"),
        doc::parse(src, Path::new(".")),
        Renderer::spawn(tx.clone()),
        Picker::halfblocks(),
        meter,
        Budgets::default(),
    );
    app.tx = Some(tx);
    app.resized((40, lines));
    (app, rx, fake, dir)
}

/// An app showing `src` in a pane of 40 × `lines` named `ME`, shown by the
/// clients `owners` in turn (the last for good): `mac`, the Mac app, or
/// `phone`, the iOS app. The terminal has not said its cell size yet.
pub(super) fn shown_by(src: &str, lines: u16, owners: &[&str]) -> (App, Receiver<Msg>) {
    let (app, rx, _) = shown_to(src, lines, owners, None, None);
    (app, rx)
}

/// An app showing `src` on the phone, in its pane of 44 × 36 cells of 25 ×
/// 55 px, sending to `agent`, with the Rex it runs.
pub(super) fn on_phone(src: &str, agent: Option<&str>) -> (App, Receiver<Msg>, Arc<Fake>) {
    on_phone_with(src, agent, None)
}

/// The same, with a Rex that refuses the phone's actions with `refuse`.
pub(super) fn on_phone_with(
    src: &str,
    agent: Option<&str>,
    refuse: Option<&str>,
) -> (App, Receiver<Msg>, Arc<Fake>) {
    let (mut app, rx, fake) = shown_to(src, 36, &["phone"], agent, refuse);
    app.resized((44, 36));
    app.sized((25, 55), &mut io::sink());
    (app, rx, fake)
}

/// [`shown_by`], sending to `agent`, with the Rex it runs.
pub(super) fn shown_to(
    src: &str,
    lines: u16,
    owners: &[&str],
    agent: Option<&str>,
    refuse: Option<&str>,
) -> (App, Receiver<Msg>, Arc<Fake>) {
    let (tx, rx) = mpsc::channel();
    let (_, meter) = Out::new(Box::new(io::sink()), None, None);
    let dir = temp_dir("device");
    let fake = Fake {
        owners: std::sync::Mutex::new(
            (!owners.is_empty())
                .then(|| {
                    (
                        "ME".to_string(),
                        owners.iter().map(|o| o.to_string()).collect(),
                    )
                })
                .into_iter()
                .collect(),
        ),
        platforms: vec![
            ("mac".to_string(), "macos".to_string()),
            ("phone".to_string(), "ios".to_string()),
        ],
        refuse: refuse.map(str::to_string),
        ..Fake::default()
    };
    let fake = Arc::new(fake);
    let review = Review::new(
        &dir.join("plan.md"),
        agent.map(str::to_string),
        fake.clone(),
    )
    .unfocused()
    .in_pane("ME");
    let mut app = App::new(
        review,
        dir.join("plan.md"),
        doc::parse(src, Path::new(".")),
        Renderer::spawn(tx.clone()),
        Picker::halfblocks(),
        meter,
        Budgets::default(),
    );
    app.dir = dir;
    app.tx = Some(tx);
    app.resized((40, lines));
    (app, rx, fake)
}

/// An app showing `src` in the style `flag` asks for (`""` is no flag) among
/// those of `dirs`, as it is once the terminal has said its cell size: with a
/// typesetter, and a folder of its own for the images. Nothing of the
/// environment chooses its style. Nobody listens to its render thread.
pub(super) fn styled(src: &str, dirs: &Dirs, flag: &str) -> App {
    let (mut app, _rx) = app(src, 12, None);
    app.dir = temp_dir("styled");
    app.dirs = dirs.clone();
    app.style_flag = (!flag.is_empty()).then(|| flag.to_string());
    app.env_style = None;
    app.typeset(Settings::from_env(640, 384, 1.0), &mut io::sink());
    app.restyle(&mut io::sink());
    app
}

pub(super) fn paste(app: &mut App, text: &str) {
    assert!(!app.handle(Msg::Term(Event::Paste(text.to_string())), &mut io::sink()));
}

/// Four rows of two lines each: on lines 0, 2, 4 and 6 of the page.
pub(super) const DOC: &str = "# Title\n\nalpha one\n\nBeta two\n\ngamma three\n";

pub(super) fn key(app: &mut App, code: KeyCode) -> bool {
    let ev = Event::Key(KeyEvent::new(code, KeyModifiers::NONE));
    app.handle(Msg::Term(ev), &mut io::sink())
}

pub(super) fn keys(app: &mut App, text: &str) {
    for c in text.chars() {
        assert!(!key(app, KeyCode::Char(c)), "{c} quit");
    }
}

/// The mouse on line `row`, at a column of the page's text.
pub(super) fn mouse(app: &mut App, kind: MouseEventKind, row: u16) {
    mouse_at(app, kind, 20, row);
}

fn mouse_at(app: &mut App, kind: MouseEventKind, column: u16, row: u16) {
    let ev = Event::Mouse(MouseEvent {
        kind,
        column,
        row,
        modifiers: KeyModifiers::NONE,
    });
    assert!(!app.handle(Msg::Term(ev), &mut io::sink()));
}

/// A tap on line `row`, at a column of the page's text.
pub(super) fn tap(app: &mut App, row: u16) {
    tap_at(app, 20, row);
}

/// A tap on column `x` of line `y`.
pub(super) fn tap_at(app: &mut App, x: u16, y: u16) {
    mouse_at(app, MouseEventKind::Down(MouseButton::Left), x, y);
    mouse_at(app, MouseEventKind::Up(MouseButton::Left), x, y);
}

/// The keyboard requests the phone's client `phone` has had, in order,
/// once `n` of them have come from their threads (2 s at most).
pub(super) fn keyboard_calls(fake: &Fake, n: usize) -> Vec<String> {
    let calls = || -> Vec<String> {
        fake.calls()
            .into_iter()
            .filter(|c| c.len() == 4 && c[0] == "-C" && c[2] == "do")
            .map(|c| c[3].clone())
            .filter(|a| a.starts_with("client.keyboard."))
            .collect()
    };
    let until = std::time::Instant::now() + std::time::Duration::from_secs(2);
    while calls().len() < n && std::time::Instant::now() < until {
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    calls()
}

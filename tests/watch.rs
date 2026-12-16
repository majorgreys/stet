//! The file watch: one `Msg::FileChanged` per save of the file, however the
//! save is made, and which blocks a new reading of it marks as changed. And
//! the watch of the config folder: a `Msg::StyleChanged` for a style, a font
//! or the config file, and for nothing else.
use std::collections::HashSet;
use std::fs;
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::time::{Duration, Instant};

use stet::msg::Msg;
use stet::watch::{changed_ids, watch, watch_config};

/// Long enough for a loaded machine's file events; a test that passes does
/// not wait for it.
const SOON: Duration = Duration::from_secs(10);
/// What a second event, if there were one, would have come within: several
/// times the debounce.
const QUIET: Duration = Duration::from_millis(600);

/// A fresh directory for one test.
fn dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("stet-rs-watch-{}-{name}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn strings(ids: &[&str]) -> Vec<String> {
    ids.iter().map(|s| s.to_string()).collect()
}

#[test]
fn fires_on_rename_save() {
    let dir = dir("rename");
    let (f, tmp) = (dir.join("f"), dir.join("f.tmp"));
    fs::write(&f, "one\n").unwrap();
    let (tx, rx) = mpsc::channel();
    watch(&f, tx);
    // as an editor or an agent saves: beside the file, then onto it
    fs::write(&tmp, "one and two\n").unwrap();
    let saved = Instant::now();
    fs::rename(&tmp, &f).unwrap();
    // it says when it saw the change, the debounce not counted out
    let Ok(Msg::FileChanged(seen)) = rx.recv_timeout(SOON) else {
        panic!("no event for the save");
    };
    let got = Instant::now();
    assert!(seen <= got - Duration::from_millis(100));
    assert!(
        seen + Duration::from_millis(100) >= saved,
        "before the save"
    );
    // one save is one event
    assert!(matches!(
        rx.recv_timeout(QUIET),
        Err(RecvTimeoutError::Timeout)
    ));
    // and the file is still followed, though it is another file now
    fs::write(&f, "three\n").unwrap();
    assert!(matches!(rx.recv_timeout(SOON), Ok(Msg::FileChanged(_))));
}

#[test]
fn other_files_do_not_fire() {
    let dir = dir("other");
    let f = dir.join("f");
    fs::write(&f, "one\n").unwrap();
    let (tx, rx) = mpsc::channel();
    watch(&f, tx);
    fs::write(dir.join("f.review.jsonl"), "{}\n").unwrap();
    assert!(matches!(
        rx.recv_timeout(QUIET),
        Err(RecvTimeoutError::Timeout)
    ));
    // a delete is a change: the app says it cannot read the file
    fs::remove_file(&f).unwrap();
    assert!(matches!(rx.recv_timeout(SOON), Ok(Msg::FileChanged(_))));
}

#[test]
fn changed_ids_only_new() {
    let changed = changed_ids(&strings(&["a", "b"]), &strings(&["a", "c"]));
    assert_eq!(changed, HashSet::from(["c".to_string()]));
    // nothing new: a block taken out, or the blocks in another order
    assert!(changed_ids(&strings(&["a", "b"]), &strings(&["b"])).is_empty());
    assert!(changed_ids(&strings(&["a", "b"]), &strings(&["b", "a"])).is_empty());
}

/// One or more `StyleChanged` came, and then no more.
fn style_changed(rx: &Receiver<Msg>, what: &str) {
    assert!(
        matches!(rx.recv_timeout(SOON), Ok(Msg::StyleChanged(_))),
        "no event for {what}"
    );
    quiet(rx, what);
}

/// Nothing comes, whatever came before being read out first.
fn quiet(rx: &Receiver<Msg>, what: &str) {
    loop {
        match rx.recv_timeout(QUIET) {
            Ok(Msg::StyleChanged(_)) => {}
            Err(RecvTimeoutError::Timeout) => return,
            other => panic!("{what}: {other:?}"),
        }
    }
}

/// A watch also reports writes from just before it began: let them pass.
fn settle() {
    std::thread::sleep(Duration::from_millis(300));
}

#[test]
fn the_config_folder_fires_for_styles_fonts_and_the_config_file() {
    let dir = dir("config").join("stet");
    let (styles, fonts) = (dir.join("styles"), dir.join("fonts"));
    fs::create_dir_all(&styles).unwrap();
    fs::create_dir_all(&fonts).unwrap();
    fs::write(styles.join("mine.typ"), "// one\n").unwrap();
    fs::write(dir.join("config.toml"), "style = \"mine\"\n").unwrap();
    settle();
    let (tx, rx) = mpsc::channel();
    watch_config(&dir, tx);
    // what is beside the config file is not stet's
    fs::write(dir.join("notes.txt"), "notes\n").unwrap();
    assert!(
        matches!(rx.recv_timeout(QUIET), Err(RecvTimeoutError::Timeout)),
        "notes.txt"
    );
    // a style saved as an editor saves: beside the file, then onto it
    fs::write(styles.join("mine.typ.tmp"), "// two\n").unwrap();
    let saved = Instant::now();
    fs::rename(styles.join("mine.typ.tmp"), styles.join("mine.typ")).unwrap();
    let Ok(Msg::StyleChanged(seen)) = rx.recv_timeout(SOON) else {
        panic!("no event for the save of the style");
    };
    // it says when it saw the change, the debounce not counted out
    assert!(seen <= Instant::now() - Duration::from_millis(100));
    assert!(
        seen + Duration::from_millis(100) >= saved,
        "before the save"
    );
    quiet(&rx, "the style");
    fs::write(dir.join("config.toml"), "style = \"house\"\n").unwrap();
    style_changed(&rx, "config.toml");
    // a style may read any file beside it
    fs::write(styles.join("palette.json"), "{}\n").unwrap();
    style_changed(&rx, "styles/palette.json");
    fs::write(fonts.join("Face.ttf"), "not a font\n").unwrap();
    style_changed(&rx, "a font");
    // a style taken away is a change too
    fs::remove_file(styles.join("mine.typ")).unwrap();
    style_changed(&rx, "the style deleted");
    fs::write(dir.join("notes.txt"), "more notes\n").unwrap();
    quiet(&rx, "notes.txt");
}

/// The styles folder is often a link into a folder of dotfiles: what is saved
/// there is a change of style.
#[cfg(unix)]
#[test]
fn a_styles_folder_that_is_a_link_is_followed() {
    let base = dir("linked");
    let (dir, real) = (base.join("stet"), base.join("dotfiles"));
    fs::create_dir_all(&dir).unwrap();
    fs::create_dir_all(&real).unwrap();
    std::os::unix::fs::symlink(&real, dir.join("styles")).unwrap();
    fs::write(real.join("mine.typ"), "// one\n").unwrap();
    settle();
    let (tx, rx) = mpsc::channel();
    watch_config(&dir, tx);
    fs::write(real.join("mine.typ"), "// two\n").unwrap();
    style_changed(&rx, "the style behind the link");
}

/// No config folder: nothing is watched, and none is made.
#[test]
fn a_config_folder_that_is_not_there_is_not_made() {
    let dir = dir("none").join("stet");
    let (tx, rx) = mpsc::channel();
    watch_config(&dir, tx);
    assert!(!dir.exists());
    // the watch holds no sender: nothing can ever come
    assert!(matches!(
        rx.recv_timeout(QUIET),
        Err(RecvTimeoutError::Disconnected)
    ));
}

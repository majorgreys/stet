//! The watch thread: tells the UI thread when the document changes on disk,
//! and which blocks of a new reading of it are new; and when a style, a font
//! or the config file does.
use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::mpsc::Sender;
use std::time::{Duration, Instant, SystemTime};

use notify_debouncer_mini::notify::RecursiveMode;
use notify_debouncer_mini::{DebounceEventResult, DebouncedEventBatch, new_debouncer};

use crate::log::log;
use crate::msg::Msg;

/// A save is often several events: they are one if no 100 ms pass between them.
const DEBOUNCE: Duration = Duration::from_millis(100);

/// The file as last seen, by time and size; `None` when it is not there.
fn stamp(file: &Path) -> Option<(SystemTime, u64)> {
    let meta = fs::metadata(file).ok()?;
    Some((meta.modified().ok()?, meta.len()))
}

/// Sends `Msg::FileChanged` on `tx` whenever `file` has changed: written in
/// place, replaced by a rename, deleted or made again; with it the time the
/// change was seen. Start it before the file is first read: a change after
/// that reading is then one this reports. It is the file's
/// directory that is watched, so a file replaced by another is still followed
/// (`ui/app.ts`, `watchFile`). The watch lasts as long as the process.
pub fn watch(file: &Path, tx: Sender<Msg>) {
    let Some(name) = file.file_name().map(|n| n.to_os_string()) else {
        return log("watch failed: not a file");
    };
    let dir = match file.parent() {
        Some(dir) if !dir.as_os_str().is_empty() => dir.to_path_buf(),
        _ => PathBuf::from("."),
    };
    let file = file.to_path_buf();
    // The watch also reports writes from just before it began, and other
    // files of the directory: only a file that is not as it was is a change.
    let mut seen = stamp(&file);
    let handler = move |res: DebounceEventResult| {
        let ours = match res {
            Ok(DebouncedEventBatch::Events(events)) => events
                .iter()
                .any(|e| e.path.file_name() == Some(name.as_os_str())),
            // events were missed: ours may have been one of them
            Ok(_) => true,
            Err(e) => {
                log(&format!("watch error: {e}"));
                false
            }
        };
        let now = stamp(&file);
        if ours && now != seen {
            seen = now;
            // The debouncer reports a path once its events have been over
            // for `DEBOUNCE`, and does not say when they were: the last of
            // them was seen that long ago.
            let at = Instant::now();
            let at = at.checked_sub(DEBOUNCE).unwrap_or(at);
            // Nobody listening: the UI thread is on its way out.
            let _ = tx.send(Msg::FileChanged(at));
        }
    };
    let watching = new_debouncer(DEBOUNCE, handler).and_then(|mut debouncer| {
        debouncer
            .watcher()
            .watch(&dir, RecursiveMode::NonRecursive)?;
        Ok(debouncer)
    });
    match watching {
        // Dropped, it would stop: it is to run until the process ends.
        Ok(debouncer) => std::mem::forget(debouncer),
        Err(e) => log(&format!("watch failed: {e}")),
    }
}

/// Sends `Msg::StyleChanged` on `tx` whenever something changes that the
/// style may be made of: anything under `dir`'s `styles` or `fonts` (a style
/// may read any file beside it, and the fonts are part of what it is), or its
/// `config.toml`; with it the time the change was seen. `dir` is stet's
/// config folder, watched with all that is in it; a `styles` or `fonts` that
/// is a link to a folder elsewhere is watched there too. A `dir` that is not
/// there is not watched and not made: a style made after that needs a new
/// pane. Like `watch`, it also reports writes from just before it began, and
/// it lasts as long as the process.
pub fn watch_config(dir: &Path, tx: Sender<Msg>) {
    // Events name files by their real paths, which a path through a link is not.
    let Ok(dir) = fs::canonicalize(dir) else {
        return;
    };
    let config = dir.join("config.toml");
    // Where the styles and the fonts are, or would be; and where they really
    // are, if that is somewhere else.
    let mut ours = vec![dir.join("styles"), dir.join("fonts")];
    let linked: Vec<PathBuf> = ours
        .iter()
        .filter_map(|folder| fs::canonicalize(folder).ok())
        .filter(|real| !real.starts_with(&dir))
        .collect();
    ours.extend(linked.iter().cloned());
    let handler = move |res: DebounceEventResult| {
        let changed = match res {
            Ok(DebouncedEventBatch::Events(events)) => events
                .iter()
                .any(|e| e.path == config || ours.iter().any(|folder| e.path.starts_with(folder))),
            // events were missed: ours may have been among them
            Ok(_) => true,
            Err(e) => {
                log(&format!("watch error: {e}"));
                false
            }
        };
        if changed {
            // as in `watch`: the last event was seen `DEBOUNCE` ago
            let at = Instant::now();
            let at = at.checked_sub(DEBOUNCE).unwrap_or(at);
            let _ = tx.send(Msg::StyleChanged(at));
        }
    };
    let watching = new_debouncer(DEBOUNCE, handler).and_then(|mut debouncer| {
        debouncer.watcher().watch(&dir, RecursiveMode::Recursive)?;
        for folder in &linked {
            debouncer
                .watcher()
                .watch(folder, RecursiveMode::Recursive)?;
        }
        Ok(debouncer)
    });
    match watching {
        Ok(debouncer) => std::mem::forget(debouncer),
        Err(e) => log(&format!("watch failed: {e}")),
    }
}

/// The ids of `new` that `old` does not have: the blocks a new reading of the
/// file added or rewrote (`setRows` in `session.ts`).
pub fn changed_ids(old: &[String], new: &[String]) -> HashSet<String> {
    let old: HashSet<&String> = old.iter().collect();
    new.iter().filter(|id| !old.contains(id)).cloned().collect()
}

//! The event log: one line per event in the file `STET_LOG` names, for the
//! checks that drive stet from outside. Nothing is written without it.
use std::fs::File;
use std::io::Write;
use std::sync::{Mutex, OnceLock};

static LOG: OnceLock<Option<Mutex<File>>> = OnceLock::new();

/// Writes one line to `STET_LOG`: `start`, `cell W H`, `show KEY-N KITTYID`,
/// `delete KEY-N KITTYID` (piece N of the row whose images are named KEY),
/// `retypeset MS`, `idle`, `status TEXT`, `style NAME MS` (a style was loaded, and
/// how long that took), `config: …` (a line of config.toml that is not read),
/// `styles/NAME.typ is ignored: NAME is built in`, `font not found: FAMILY` (a page
/// names a family no font is there for; once per family), and `panic …`, `watch failed: …` or
/// `watch error: …` when that is what happened. The file is started afresh
/// by the first event of a run.
pub fn log(event: &str) {
    let file = LOG.get_or_init(|| {
        std::env::var_os("STET_LOG")
            .filter(|path| !path.is_empty())
            .and_then(|path| File::create(path).ok())
            .map(Mutex::new)
    });
    if let Some(file) = file {
        // A panic while the lock was held must not silence the panic's own line.
        let mut file = file.lock().unwrap_or_else(|e| e.into_inner());
        let _ = writeln!(file, "{}", event.replace(['\n', '\r'], " "));
    }
}

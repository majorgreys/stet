//! The review: a block goes to the agent's pane as a quote or a note, and
//! every one sent is a line of `FILE.review.jsonl` (`review.ts`).
use std::collections::HashSet;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock, mpsc};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use serde::Serialize;

use crate::input::NoteKind;
use crate::log::log;
use crate::page::Device;
use crate::rex::{Rex, device_of, keyboard_action, owner_of};
use crate::view::RowView;

/// What a quote or a note says when there is no agent to send it to.
pub const PREVIEW_HINT: &str = "preview — no agent (STET_AGENT or --agent)";

/// One tap can arrive as several releases: a block is quoted once in this.
const QUOTE_ONCE: Duration = Duration::from_millis(2000);
/// Between the tries to show the agent's pane.
const FOCUS_PAUSE: Duration = Duration::from_millis(400);

/// Sends quotes and notes on the rows of `file` to the pane `agent`.
pub struct Review {
    /// The file as it was named to stet: the jsonl says it so.
    file: PathBuf,
    /// `FILE.review.jsonl`, wherever stet goes from here.
    log: PathBuf,
    agent: Option<String>,
    rex: Arc<dyn Rex>,
    /// The block last quoted, and when.
    last: Option<(String, Instant)>,
    /// This pane (`REX_BLOCK`): whoever shows it is shown the agent's pane
    /// after a send.
    me: Option<String>,
    /// The phone's keyboard requests, to the thread that sends them.
    keyboard: OnceLock<mpsc::Sender<(String, bool)>>,
}

/// A line of `FILE.review.jsonl`, its fields in the order `review.ts` writes
/// them.
#[derive(Serialize)]
struct Entry<'a> {
    ts: String,
    file: &'a str,
    kind: &'a str,
    block: usize,
    key: &'a str,
    heading: &'a str,
    excerpt: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    text: Option<&'a str>,
}

/// Document text goes into the agent's prompt: an `ESC [ 201 ~` in it would
/// end the bracketed paste and a CR would submit what follows. Of the control
/// characters only newline and tab are kept.
///
/// A deliberate difference from `review.ts`, which strips C0 and DEL only:
/// the C1 controls U+0080 to U+009F go too. U+009B is CSI in one character,
/// so `U+009B 201~` could end the paste as `ESC [ 201 ~` does.
fn clean(text: &str) -> String {
    text.chars()
        .filter(|c| {
            !matches!(
                c,
                '\0'..='\x08' | '\x0b'..='\x1f' | '\x7f' | '\u{80}'..='\u{9f}'
            )
        })
        .collect()
}

/// What JavaScript's `\s` and `trim` take for white space.
fn is_space(c: char) -> bool {
    matches!(
        c,
        '\t' | '\n' | '\x0b' | '\x0c' | '\r' | ' ' | '\u{a0}' | '\u{1680}' | '\u{2000}'
            ..='\u{200a}'
                | '\u{2028}'
                | '\u{2029}'
                | '\u{202f}'
                | '\u{205f}'
                | '\u{3000}'
                | '\u{feff}'
    )
}

/// `text` with each run of white space one space, and none at its ends.
fn single_spaced(text: &str) -> String {
    text.split(is_space)
        .filter(|w| !w.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

/// A block on one line: its lines (table rows, list items, code) joined with
/// " / ".
pub fn one_line(text: &str) -> String {
    text.split('\n')
        .map(|l| {
            l.split(is_space)
                .filter(|w| !w.is_empty())
                .collect::<Vec<_>>()
                .join(" ")
        })
        .filter(|l| !l.is_empty())
        .collect::<Vec<_>>()
        .join(" / ")
}

/// The first `n` UTF-16 code units of `text`, as JavaScript's `slice(0, n)`
/// counts them; a character that would be cut in two is left out.
fn first_units(text: &str, n: usize) -> &str {
    let mut units = 0;
    for (at, c) in text.char_indices() {
        units += c.len_utf16();
        if units > n {
            return &text[..at];
        }
    }
    text
}

/// `secs` and `millis` since 1970 as JavaScript's `toISOString` writes them.
fn iso(secs: u64, millis: u32) -> String {
    let (days, rem) = (secs / 86400, secs % 86400);
    // the civil date of a day number (Howard Hinnant's `civil_from_days`)
    let z = days as i64 + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    format!(
        "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}.{millis:03}Z",
        rem / 3600,
        rem % 3600 / 60,
        rem % 60
    )
}

impl Review {
    /// The review of `file`, sent to `agent` through `rex`. With no agent it
    /// is a preview: nothing is sent or written.
    pub fn new(file: &Path, agent: Option<String>, rex: Arc<dyn Rex>) -> Review {
        let log = std::path::absolute(file).unwrap_or_else(|_| file.to_path_buf());
        let mut log = log.into_os_string();
        log.push(".review.jsonl");
        Review {
            file: file.to_path_buf(),
            log: PathBuf::from(log),
            agent,
            rex,
            last: None,
            me: std::env::var("REX_BLOCK").ok().filter(|b| !b.is_empty()),
            keyboard: OnceLock::new(),
        }
    }

    /// As if in no pane: nothing is focused behind a test's back.
    #[cfg(test)]
    pub(crate) fn unfocused(mut self) -> Review {
        self.me = None;
        self
    }

    /// In the pane `me`, as `REX_BLOCK` would say.
    #[cfg(test)]
    pub(crate) fn in_pane(mut self, me: &str) -> Review {
        self.me = Some(me.to_string());
        self
    }

    /// The `rex` commands run so far, when `rex` is the tests' fake.
    #[cfg(test)]
    pub(crate) fn rex_runs(&self) -> usize {
        self.rex.runs()
    }

    /// The device showing this pane, as Rex says, and on the phone its
    /// client: the Mac when Rex does not say, and in no pane.
    pub fn device(&self) -> (Device, Option<String>) {
        match &self.me {
            Some(me) => device_of(&*self.rex, me),
            None => (Device::Mac, None),
        }
    }

    /// Asks the phone `client` to show its keyboard, or to hide it, without
    /// waiting: a refusal (Remote Control off, the phone asleep) is dropped.
    /// The requests go out one after another, in the order asked, from a
    /// thread of their own, so a hide never overtakes the show after it.
    pub fn keyboard(&self, client: &str, show: bool) {
        let tx = self.keyboard.get_or_init(|| {
            let (tx, rx) = mpsc::channel::<(String, bool)>();
            let rex = self.rex.clone();
            let _ = thread::Builder::new()
                .name("stet-keyboard".into())
                .spawn(move || {
                    for (client, show) in rx {
                        let (code, _, err) = rex.run(&["-C", &client, "do", keyboard_action(show)]);
                        if code != 0 {
                            log(&format!("keyboard: {}", err.trim()));
                        }
                    }
                });
            tx
        });
        let _ = tx.send((client.to_string(), show));
    }

    /// False in a preview.
    /// The `rex` the review runs, for what else the app asks of it.
    pub fn rex(&self) -> Arc<dyn Rex> {
        self.rex.clone()
    }

    pub fn has_agent(&self) -> bool {
        self.agent.is_some()
    }

    /// `[review NAME § HEADING]`, each run of white space in NAME and HEADING
    /// one space: a note is sent as typed input, where a tab is the Tab key.
    fn tag(&self, heading: &str, text: &str) -> String {
        let heading = clean(heading);
        // (a file's name can hold anything, a newline too)
        let name = self.file.file_name().unwrap_or_default().to_string_lossy();
        let name = single_spaced(&clean(&name));
        // the heading itself is told by its own text, before the spaces change
        let own = heading == text;
        let heading = single_spaced(&heading);
        if heading.is_empty() || own {
            format!("[review {name}]")
        } else {
            format!("[review {name} § {heading}]")
        }
    }

    /// The ids of the blocks that have a quote or a note in the file.
    pub fn load_noted(&self) -> HashSet<String> {
        // (one bad byte in the file is one bad line, not the end of the marks)
        let bytes = fs::read(&self.log).unwrap_or_default();
        String::from_utf8_lossy(&bytes)
            .lines()
            .filter_map(|l| serde_json::from_str::<serde_json::Value>(l).ok())
            .filter_map(|entry| entry.get("key")?.as_str().map(str::to_string))
            .collect()
    }

    /// Sends `row`, the `ix`th, to the agent as a quote left unsubmitted in
    /// its prompt. The status to show; none for a quote of the same block
    /// within 2 s of the last.
    pub fn quote(&mut self, row: &RowView, ix: usize, now: Instant) -> String {
        let Some(agent) = self.agent.clone() else {
            return PREVIEW_HINT.to_string();
        };
        if let Some((id, at)) = &self.last
            && *id == row.id
            && now.saturating_duration_since(*at) < QUOTE_ONCE
        {
            return String::new();
        }
        self.last = Some((row.id.clone(), now));
        let body = clean(&row.text);
        let quote: Vec<String> = body.split('\n').map(|l| format!("> {l}")).collect();
        let text = format!(
            "{}\n{}\n\n",
            self.tag(&row.heading, &body),
            quote.join("\n")
        );
        let paste = format!("\x1b[200~{text}\x1b[201~");
        let (code, _, err) = self.rex.run(&["send", "-b", &agent, &paste]);
        if code != 0 {
            return format!("send failed: {}", err.trim());
        }
        let saved = self.append("quote", row, ix, None);
        self.focus(agent);
        match saved {
            Ok(()) => "quoted to agent".to_string(),
            // it has gone all the same
            Err(e) => format!("quoted to agent; not saved: {e}"),
        }
    }

    /// Sends a note of `kind` on `row`, the `ix`th, to the agent, submitted.
    /// The status to show; none for a note that says nothing.
    pub fn submit(&mut self, row: &RowView, ix: usize, kind: NoteKind, text: &str) -> String {
        // cleaned first, so a note of control characters only is empty: it is
        // sent as typed input, where U+009B is CSI
        let cleaned = clean(text);
        let text = cleaned.trim_matches(is_space);
        if text.is_empty() {
            return String::new();
        }
        let Some(agent) = self.agent.clone() else {
            return PREVIEW_HINT.to_string();
        };
        let kind = kind.label();
        // written down before it is sent: a note that cannot be kept is not
        // sent, as in review.ts, where the append throws
        if let Err(e) = self.append(kind, row, ix, Some(text)) {
            return format!("not saved, not sent: {e}");
        }
        let body = clean(&row.text);
        let flat = one_line(&body);
        let head = first_units(&flat, 120);
        let more = if head.len() < flat.len() { "…" } else { "" };
        let tag = self.tag(&row.heading, &body);
        // typed input: a newline would submit it, a tab is the Tab key
        let msg = format!("{tag} {kind} on \"{head}{more}\": {text}").replace(['\n', '\t'], " ");
        let (mut code, _, mut err) = self.rex.run(&["send", "-b", &agent, &msg]);
        if code == 0 {
            (code, _, err) = self.rex.run(&["send-key", "-b", &agent, "enter"]);
        }
        if code != 0 {
            return format!("saved; send failed: {}", err.trim());
        }
        self.focus(agent);
        format!("{kind} sent to agent, saved")
    }

    /// One more line of the file.
    fn append(
        &self,
        kind: &str,
        row: &RowView,
        ix: usize,
        text: Option<&str>,
    ) -> std::io::Result<()> {
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default();
        let entry = Entry {
            ts: iso(now.as_secs(), now.subsec_millis()),
            file: &self.file.to_string_lossy(),
            kind,
            block: ix,
            key: &row.id,
            heading: &row.heading,
            excerpt: first_units(&row.text, 300),
            text,
        };
        let line = serde_json::to_string(&entry)?;
        let mut file = OpenOptions::new()
            .create(true)
            .append(true)
            .open(&self.log)?;
        file.write_all(format!("{line}\n").as_bytes())
    }

    /// Shows the agent's pane to whoever is shown this one, without holding
    /// the page up for it.
    fn focus(&self, agent: String) {
        let Some(me) = self.me.clone() else {
            return;
        };
        let rex = self.rex.clone();
        let _ = thread::Builder::new()
            .name("stet-focus".into())
            .spawn(move || focus_agent(&*rex, &me, &agent, FOCUS_PAUSE));
    }
}

/// Switches the client showing pane `me` over to the pane `agent`. `rex
/// focus` moves the server's focus; a phone showing one pane of a split may
/// not follow, so the client's own pane actions are tried until it shows the
/// agent.
fn focus_agent(rex: &dyn Rex, me: &str, agent: &str, pause: Duration) {
    let Some(client) = owner_of(rex, me) else {
        return;
    };
    let tries: [&[&str]; 3] = [
        &["focus", agent],
        &["do", "pane.focus_previous"],
        &["do", "pane.focus_next"],
    ];
    for t in tries {
        let mut args = vec!["-C", client.as_str()];
        args.extend(t);
        rex.run(&args);
        thread::sleep(pause);
        if owner_of(rex, agent).as_deref() == Some(client.as_str()) {
            return;
        }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use std::sync::Mutex;
    use std::sync::atomic::{AtomicUsize, Ordering};

    /// Records what it is asked to run, and answers from `answer`.
    #[derive(Default)]
    pub(crate) struct Fake {
        pub(crate) calls: Mutex<Vec<Vec<String>>>,
        /// The exit code and stderr of every `send`.
        pub(crate) fail: Option<String>,
        /// The owner of each pane, by `block call -b PANE`: the answers in
        /// turn, the last one for good.
        pub(crate) owners: Mutex<Vec<(String, Vec<String>)>>,
        /// Each client's platform, for `client list --json`.
        pub(crate) platforms: Vec<(String, String)>,
        /// What a client's action (`-C CLIENT do …`) is refused with.
        pub(crate) refuse: Option<String>,
        /// What every `open` is refused with.
        pub(crate) no_open: Option<String>,
    }

    impl Fake {
        pub(crate) fn calls(&self) -> Vec<Vec<String>> {
            self.calls.lock().unwrap().clone()
        }
    }

    impl Rex for Fake {
        fn runs(&self) -> usize {
            self.calls.lock().unwrap().len()
        }

        fn run(&self, args: &[&str]) -> (i32, String, String) {
            self.calls
                .lock()
                .unwrap()
                .push(args.iter().map(|a| a.to_string()).collect());
            if let ["block", "call", "-b", block, "size", "{}"] = args {
                let mut owners = self.owners.lock().unwrap();
                return match owners.iter_mut().find(|(b, _)| b == block) {
                    Some((_, answers)) => {
                        let owner = if answers.len() > 1 {
                            answers.remove(0)
                        } else {
                            answers[0].clone()
                        };
                        (
                            0,
                            format!(r#"{{"cols":80,"owner":"{owner}"}}"#),
                            String::new(),
                        )
                    }
                    None => (1, String::new(), "no such block".into()),
                };
            }
            if let (Some(err), Some(&"-C")) = (&self.refuse, args.first()) {
                return (4, String::new(), err.clone());
            }
            if args == ["client", "list", "--json"] {
                let clients: Vec<_> = self
                    .platforms
                    .iter()
                    .map(|(id, p)| serde_json::json!({"client_id": id, "info": {"platform": p}}))
                    .collect();
                let list = serde_json::json!({ "clients": clients });
                return (0, list.to_string(), String::new());
            }
            if let (Some(err), Some(&"open")) = (&self.no_open, args.first()) {
                return (1, String::new(), err.clone());
            }
            match (&self.fail, args.first()) {
                (Some(err), Some(&"send")) => (1, String::new(), err.clone()),
                _ => (0, String::new(), String::new()),
            }
        }
    }

    /// A directory of this test's own, with nothing in it.
    pub(crate) fn temp_dir(name: &str) -> PathBuf {
        static N: AtomicUsize = AtomicUsize::new(0);
        let dir = std::env::temp_dir().join(format!(
            "stet-rs-review-{}-{name}-{}",
            std::process::id(),
            N.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// A review of `plan.md` in a directory of its own, its agent `AG`. It
    /// is in no pane, so nothing is focused behind the test's back.
    fn review(name: &str, fake: Fake) -> (Review, Arc<Fake>, PathBuf) {
        let dir = temp_dir(name);
        let fake = Arc::new(fake);
        let review = Review::new(&dir.join("plan.md"), Some("AG".into()), fake.clone());
        (review.unfocused(), fake, dir)
    }

    fn row(id: &str, heading: &str, text: &str) -> RowView {
        RowView {
            id: id.into(),
            key: format!("key-of-{id}"),
            kind: "para".into(),
            heading: heading.into(),
            text: text.into(),
            pieces: Vec::new(),
            changed: false,
            noted: false,
        }
    }

    fn strs(call: &[&str]) -> Vec<String> {
        call.iter().map(|a| a.to_string()).collect()
    }

    fn lines(dir: &Path) -> Vec<serde_json::Value> {
        fs::read_to_string(dir.join("plan.md.review.jsonl"))
            .unwrap()
            .lines()
            .map(|l| serde_json::from_str(l).unwrap())
            .collect()
    }

    #[test]
    fn quote_format() {
        // the file is named without its directory
        let named = Review::new(Path::new("/tmp/x/plan.md"), None, Arc::new(Fake::default()));
        assert_eq!(named.tag("Plan", "a\nb"), "[review plan.md § Plan]");

        let (mut review, fake, _dir) = review("quote-format", Fake::default());
        let status = review.quote(&row("r1", "Plan", "a\nb"), 0, Instant::now());
        assert_eq!(status, "quoted to agent");
        assert_eq!(
            fake.calls(),
            [strs(&[
                "send",
                "-b",
                "AG",
                "\x1b[200~[review plan.md § Plan]\n> a\n> b\n\n\x1b[201~"
            ])]
        );
    }

    #[test]
    fn heading_left_out_when_empty_or_the_text() {
        let (mut review, fake, _dir) = review("heading", Fake::default());
        let t = Instant::now();
        review.quote(&row("r1", "", "a"), 0, t);
        review.quote(&row("r2", "Plan", "Plan"), 1, t);
        let sent: Vec<String> = fake.calls().into_iter().map(|c| c[3].clone()).collect();
        assert_eq!(
            sent,
            [
                "\x1b[200~[review plan.md]\n> a\n\n\x1b[201~",
                "\x1b[200~[review plan.md]\n> Plan\n\n\x1b[201~"
            ]
        );
    }

    #[test]
    fn quote_once_per_2s() {
        let (mut review, fake, _dir) = review("once", Fake::default());
        let r = row("r1", "Plan", "a");
        let t = Instant::now();
        assert_eq!(review.quote(&r, 0, t), "quoted to agent");
        assert_eq!(review.quote(&r, 0, t + Duration::from_millis(500)), "");
        assert_eq!(
            review.quote(&r, 0, t + Duration::from_millis(2100)),
            "quoted to agent"
        );
        assert_eq!(fake.calls().len(), 2);
        // another block is not the same tap
        let other = row("r2", "Plan", "b");
        assert_eq!(
            review.quote(&other, 1, t + Duration::from_millis(2200)),
            "quoted to agent"
        );
        assert_eq!(fake.calls().len(), 3);
    }

    #[test]
    fn note_format() {
        let (mut review, fake, _dir) = review("note-format", Fake::default());
        let block = "x".repeat(200);
        let status = review.submit(&row("r1", "Plan", &block), 0, NoteKind::Comment, " why? ");
        assert_eq!(status, "comment sent to agent, saved");
        let calls = fake.calls();
        assert_eq!(calls.len(), 2);
        assert_eq!(
            calls[0],
            strs(&[
                "send",
                "-b",
                "AG",
                &format!(
                    "[review plan.md § Plan] comment on \"{}…\": why?",
                    "x".repeat(120)
                )
            ])
        );
        assert!(calls[0][3].ends_with("…\": why?"));
        assert_eq!(calls[1], strs(&["send-key", "-b", "AG", "enter"]));
    }

    #[test]
    fn note_is_one_line() {
        let (mut review, fake, _dir) = review("note-one-line", Fake::default());
        let r = row("r1", "Plan", "- one\n-   two\n\n| a |\tb |");
        review.submit(&r, 0, NoteKind::Revise, "split\nthis");
        assert_eq!(
            fake.calls()[0][3],
            "[review plan.md § Plan] revise on \"- one / - two / | a | b |\": split this"
        );
        // a note that says nothing is not sent
        assert_eq!(review.submit(&r, 0, NoteKind::Question, "  "), "");
        assert_eq!(fake.calls().len(), 2);
    }

    #[test]
    fn the_note_is_cleaned_before_it_is_trimmed_and_sent() {
        let (mut review, fake, dir) = review("note-clean", Fake::default());
        let r = row("r1", "Plan", "alpha");
        review.submit(&r, 0, NoteKind::Question, "why\u{9b}?");
        assert_eq!(
            fake.calls()[0][3],
            "[review plan.md § Plan] question on \"alpha\": why?"
        );
        review.submit(&r, 0, NoteKind::Question, "\u{9b} why\u{9b}? ");
        assert!(
            fake.calls()[2][3].ends_with("\": why?"),
            "{:?}",
            fake.calls()[2][3]
        );
        let saved = lines(&dir);
        assert_eq!(saved[0]["text"], "why?");
        assert_eq!(saved[1]["text"], "why?");
        // control characters only: nothing is sent and nothing is written
        assert_eq!(review.submit(&r, 0, NoteKind::Comment, "\u{9b}"), "");
        assert_eq!(fake.calls().len(), 4);
        assert_eq!(lines(&dir).len(), 2);
    }

    #[test]
    fn the_tag_is_single_spaced() {
        let (mut review, fake, _dir) = review("tag-spaces", Fake::default());
        let r = row("r1", "a\tb", "x");
        review.submit(&r, 0, NoteKind::Comment, "why?");
        assert_eq!(
            fake.calls()[0][3],
            "[review plan.md § a b] comment on \"x\": why?"
        );
        review.quote(&r, 0, Instant::now());
        assert_eq!(
            fake.calls()[2][3],
            "\x1b[200~[review plan.md § a b]\n> x\n\n\x1b[201~"
        );
        // the heading itself is still told from the block under it
        let own = row("r2", "a\tb", "a\tb");
        review.quote(&own, 1, Instant::now() + Duration::from_secs(5));
        assert_eq!(
            fake.calls()[3][3],
            "\x1b[200~[review plan.md]\n> a\tb\n\n\x1b[201~"
        );
        // and the file's name
        let fake = Arc::new(Fake::default());
        let tabbed = Review::new(Path::new("/tmp/x/my\tplan.md"), None, fake.clone());
        assert_eq!(tabbed.tag("Plan", "x"), "[review my plan.md § Plan]");
        let lined = Review::new(Path::new("/tmp/x/a\nb.md"), None, fake);
        assert_eq!(lined.tag("Plan", "x"), "[review a b.md § Plan]");
    }

    #[test]
    fn strips_controls() {
        let (mut review, fake, dir) = review("controls", Fake::default());
        let r = row(
            "r1",
            "Pl\x1b[201~an\r\u{9b}201~",
            "a\x1b[201~b\rc\u{9b}201~\u{80}\u{9f}\n\x07d\te\x7f\x00",
        );
        review.quote(&r, 0, Instant::now());
        review.submit(&r, 0, NoteKind::Comment, "why?");
        let calls = fake.calls();
        // the quote: the paste ends where stet ends it, and nowhere before
        assert_eq!(
            calls[0][3],
            "\x1b[200~[review plan.md § Pl[201~an201~]\n> a[201~bc201~\n> d\te\n\n\x1b[201~"
        );
        let body = &calls[0][3]["\x1b[200~".len()..calls[0][3].len() - "\x1b[201~".len()];
        assert!(!body.contains(['\x1b', '\r', '\u{9b}']), "{body:?}");
        // the note: one line, and nothing in it to submit it early
        assert_eq!(
            calls[1][3],
            "[review plan.md § Pl[201~an201~] comment on \"a[201~bc201~ / d e\": why?"
        );
        assert!(!calls[1][3].contains(['\x1b', '\r', '\n', '\u{9b}']));
        // what is not a control character either side of them stays
        assert_eq!(clean("\u{7e}\u{7f}\u{80}\u{9f}\u{a0}é"), "\u{7e}\u{a0}é");
        let _ = dir;
    }

    #[test]
    fn jsonl_appended() {
        let (mut review, _fake, dir) = review("jsonl", Fake::default());
        let long = "é".repeat(400);
        review.quote(&row("id-1", "Plan", "a\nb"), 3, Instant::now());
        review.submit(&row("id-2", "Plan", &long), 5, NoteKind::Comment, " why? ");
        let text = fs::read_to_string(dir.join("plan.md.review.jsonl")).unwrap();
        assert!(text.ends_with('\n'));
        let lines = lines(&dir);
        assert_eq!(lines.len(), 2);
        let file = dir.join("plan.md");
        assert_eq!(lines[0]["kind"], "quote");
        assert_eq!(lines[0]["key"], "id-1");
        assert_eq!(lines[0]["block"], 3);
        assert_eq!(lines[0]["file"], file.to_str().unwrap());
        assert_eq!(lines[0]["heading"], "Plan");
        assert_eq!(lines[0]["excerpt"], "a\nb");
        assert!(lines[0].get("text").is_none());
        assert_eq!(lines[1]["kind"], "comment");
        assert_eq!(lines[1]["key"], "id-2");
        assert_eq!(lines[1]["block"], 5);
        assert_eq!(lines[1]["excerpt"], "é".repeat(300));
        assert_eq!(lines[1]["text"], "why?");
        // the fields in the order review.ts writes them
        let note = text.lines().nth(1).unwrap();
        let at = |field: &str| note.find(&format!("\"{field}\":")).unwrap();
        let order = [
            "ts", "file", "kind", "block", "key", "heading", "excerpt", "text",
        ];
        assert!(order.windows(2).all(|w| at(w[0]) < at(w[1])), "{note}");
        // the time as toISOString gives it
        let ts = lines[0]["ts"].as_str().unwrap();
        assert_eq!((ts.len(), &ts[10..11], &ts[23..]), (24, "T", "Z"), "{ts}");
    }

    #[test]
    fn file_is_logged_as_it_was_named() {
        let dir = temp_dir("relative");
        let fake = Arc::new(Fake::default());
        let mut review = Review::new(Path::new("docs/plan.md"), Some("AG".into()), fake.clone());
        // the jsonl is beside the file, wherever stet goes from here
        let here = std::env::current_dir().unwrap();
        assert_eq!(review.log, here.join("docs/plan.md.review.jsonl"));
        review.log = dir.join("plan.md.review.jsonl");
        let mut review = review.unfocused();
        review.quote(&row("id-1", "Plan", "a"), 0, Instant::now());
        review.submit(&row("id-1", "Plan", "a"), 0, NoteKind::Comment, "why?");
        // the tag has the name alone, the jsonl the path as given
        assert!(fake.calls()[0][3].starts_with("\x1b[200~[review plan.md § Plan]\n"));
        let files: Vec<_> = lines(&dir).iter().map(|l| l["file"].clone()).collect();
        assert_eq!(files, ["docs/plan.md", "docs/plan.md"]);
    }

    #[cfg(unix)]
    #[test]
    fn a_jsonl_that_cannot_be_written_is_said() {
        use std::os::unix::fs::PermissionsExt;
        let (mut review, fake, dir) = review("read-only", Fake::default());
        fs::set_permissions(&dir, fs::Permissions::from_mode(0o555)).unwrap();
        let r = row("r1", "Plan", "a");
        let quoted = review.quote(&r, 0, Instant::now());
        let noted = review.submit(&r, 0, NoteKind::Comment, "why?");
        fs::set_permissions(&dir, fs::Permissions::from_mode(0o755)).unwrap();
        // the quote had gone before it was to be written down
        assert!(
            quoted.starts_with("quoted to agent; not saved: ") && quoted.len() > 30,
            "{quoted}"
        );
        // a note is written down first: not saved is not sent
        assert!(
            noted.starts_with("not saved, not sent: ") && noted.len() > 22,
            "{noted}"
        );
        let sent: Vec<String> = fake.calls().iter().map(|c| c[0].clone()).collect();
        assert_eq!(sent, ["send"]);
        assert!(!dir.join("plan.md.review.jsonl").exists());
    }

    #[test]
    fn load_noted_survives_a_bad_byte() {
        let (mut review, _fake, dir) = review("bad-byte", Fake::default());
        review.quote(&row("id-1", "Plan", "a"), 0, Instant::now());
        let path = dir.join("plan.md.review.jsonl");
        let mut bytes = fs::read(&path).unwrap();
        bytes.extend(b"{\"key\":\"id-\xff\"}\n{\"key\":\"id-3\"}\n");
        fs::write(&path, bytes).unwrap();
        let noted = review.load_noted();
        assert!(
            noted.contains("id-1") && noted.contains("id-3"),
            "{noted:?}"
        );
    }

    #[test]
    fn iso_is_to_iso_string() {
        assert_eq!(iso(0, 0), "1970-01-01T00:00:00.000Z");
        assert_eq!(iso(951_782_399, 7), "2000-02-28T23:59:59.007Z");
        assert_eq!(iso(951_782_400, 0), "2000-02-29T00:00:00.000Z");
        assert_eq!(iso(1_795_696_496, 789), "2026-11-26T12:34:56.789Z");
    }

    #[test]
    fn load_noted_reads_keys() {
        let (mut review, _fake, dir) = review("noted", Fake::default());
        assert_eq!(review.load_noted(), HashSet::new());
        review.quote(&row("id-1", "Plan", "a"), 0, Instant::now());
        review.submit(&row("id-2", "Plan", "b"), 1, NoteKind::Question, "why?");
        // a line that is not an entry is passed over
        let path = dir.join("plan.md.review.jsonl");
        let mut text = fs::read_to_string(&path).unwrap();
        text.push_str("not json\n{\"kind\":\"quote\"}\n");
        fs::write(&path, text).unwrap();
        let ids: HashSet<String> = ["id-1", "id-2"].map(String::from).into();
        assert_eq!(review.load_noted(), ids);
    }

    #[test]
    fn no_agent_is_preview() {
        let dir = temp_dir("preview");
        let fake = Arc::new(Fake::default());
        let mut review = Review::new(&dir.join("plan.md"), None, fake.clone());
        let r = row("r1", "Plan", "a");
        assert!(!review.has_agent());
        assert_eq!(review.quote(&r, 0, Instant::now()), PREVIEW_HINT);
        assert_eq!(
            review.submit(&r, 0, NoteKind::Comment, "why?"),
            PREVIEW_HINT
        );
        assert_eq!(fake.calls(), Vec::<Vec<String>>::new());
        assert!(!dir.join("plan.md.review.jsonl").exists());
        assert_eq!(review.load_noted(), HashSet::new());
    }

    #[test]
    fn send_failures_are_said() {
        let fake = Fake {
            fail: Some("no such block\n".into()),
            ..Fake::default()
        };
        let (mut review, fake, dir) = review("fail", fake);
        let r = row("r1", "Plan", "a");
        assert_eq!(
            review.quote(&r, 0, Instant::now()),
            "send failed: no such block"
        );
        // nothing reached the agent: nothing is written
        assert!(!dir.join("plan.md.review.jsonl").exists());
        // a note is kept though it was not sent, and Enter is not pressed
        assert_eq!(
            review.submit(&r, 0, NoteKind::Comment, "why?"),
            "saved; send failed: no such block"
        );
        assert_eq!(lines(&dir).len(), 1);
        assert!(fake.calls().iter().all(|c| c[0] == "send"));
    }

    fn owners(list: &[(&str, &[&str])]) -> Fake {
        Fake {
            owners: Mutex::new(
                list.iter()
                    .map(|(b, o)| (b.to_string(), o.iter().map(|o| o.to_string()).collect()))
                    .collect(),
            ),
            ..Fake::default()
        }
    }

    #[test]
    fn focus_stops_once_the_client_shows_the_agent() {
        // the client follows the server's focus
        let fake = owners(&[("ME", &["mac"]), ("AG", &["mac"])]);
        focus_agent(&fake, "ME", "AG", Duration::ZERO);
        let size = |b: &str| strs(&["block", "call", "-b", b, "size", "{}"]);
        assert_eq!(
            fake.calls(),
            [size("ME"), strs(&["-C", "mac", "focus", "AG"]), size("AG")]
        );
        // a phone that follows only its own pane actions
        let fake = owners(&[("ME", &["phone"]), ("AG", &["mac", "phone"])]);
        focus_agent(&fake, "ME", "AG", Duration::ZERO);
        assert_eq!(
            fake.calls(),
            [
                size("ME"),
                strs(&["-C", "phone", "focus", "AG"]),
                size("AG"),
                strs(&["-C", "phone", "do", "pane.focus_previous"]),
                size("AG"),
            ]
        );
        // one that never does: three tries and no more
        let fake = owners(&[("ME", &["phone"]), ("AG", &["mac"])]);
        focus_agent(&fake, "ME", "AG", Duration::ZERO);
        assert_eq!(fake.calls().len(), 7);
        assert_eq!(
            fake.calls()[5],
            strs(&["-C", "phone", "do", "pane.focus_next"])
        );
        // a pane nobody shows: nothing to switch
        let fake = owners(&[("AG", &["mac"])]);
        focus_agent(&fake, "ME", "AG", Duration::ZERO);
        assert_eq!(fake.calls(), [size("ME")]);
    }
}

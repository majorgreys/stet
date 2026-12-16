//! `stet open FILE [--focus] [--style NAME]`: FILE in a stet pane beside the agent's own,
//! one stet pane per agent pane (`open` in `launcher.ts`).
use std::fs;
use std::path::Path;

use crate::cli::{NO_ORG, is_org};
use crate::rex::Rex;

pub const USAGE: &str = "usage: stet open FILE [--focus] [--style NAME]";

/// What stet was called before: `stet open` still closes the pane a
/// `tbv open` recorded.
const OLD_NAME: &str = "tbv";

/// Why a command (`stet open`, `stet skill`) did not do what it was asked:
/// the exit code and what to say.
#[derive(Debug, PartialEq)]
pub struct Failure {
    pub code: u8,
    pub message: String,
}

impl Failure {
    pub(crate) fn usage(message: impl Into<String>) -> Self {
        Self {
            code: 2,
            message: message.into(),
        }
    }

    pub(crate) fn failed(message: impl Into<String>) -> Self {
        Self {
            code: 1,
            message: message.into(),
        }
    }
}

/// What follows `open`: the file, whether the new pane takes the focus, and
/// the style to show it in.
fn parse(args: &[String]) -> Result<(&str, bool, Option<&str>), Failure> {
    let (mut file, mut focus, mut style) = (None, false, None);
    let mut args = args.iter();
    while let Some(arg) = args.next() {
        if arg == "--focus" {
            focus = true;
        } else if arg == "--style" {
            let name = args.next().ok_or_else(|| Failure::usage(USAGE))?;
            style = Some(name.as_str());
        } else if let Some(name) = arg.strip_prefix("--style=") {
            style = Some(name);
        } else if arg.starts_with("--") || file.is_some() {
            return Err(Failure::usage(USAGE));
        } else {
            file = Some(arg.as_str());
        }
    }
    Ok((file.ok_or_else(|| Failure::usage(USAGE))?, focus, style))
}

/// The `rex` arguments that show `file` with `stet` in a pane split to the
/// right of `agent`, the pane the quotes and notes go to. With a `style` the
/// pane's stet is told it; without, it reads the environment and the config
/// file itself.
fn command(stet: &str, file: &Path, agent: &str, focus: bool, style: Option<&str>) -> Vec<String> {
    let focus = format!("--focus={focus}");
    let dir = file.parent().unwrap_or(Path::new("/")).to_string_lossy();
    let file = file.to_string_lossy();
    let mut command = [
        "run", "-b", agent, "--split", "right", "--ratio", "45", &focus, "--label", "stet",
        "--cwd", &dir, "--json", "--", stet, &file, "--agent", agent,
    ]
    .map(str::to_string)
    .to_vec();
    if let Some(style) = style {
        command.extend(["--style".to_string(), style.to_string()]);
    }
    command
}

/// The name of an agent pane's state file: its block with all but
/// letters, digits, `_` and `-` made `_`.
fn state_name(agent: &str) -> String {
    agent
        .chars()
        .map(|c| match c {
            'A'..='Z' | 'a'..='z' | '0'..='9' | '_' | '-' => c,
            _ => '_',
        })
        .collect()
}

/// The new pane in what `rex run --json` printed: the first of `block_ids`
/// (`anchor_id` is the agent's own pane).
fn new_pane(json: &str) -> Option<String> {
    let reply: serde_json::Value = serde_json::from_str(json).ok()?;
    let block = reply.get("block_ids")?.get(0)?.as_str()?;
    (!block.is_empty()).then(|| block.to_string())
}

/// `stet open FILE [--focus] [--style NAME]` run from pane `agent` (`$REX_BLOCK`): FILE in
/// a pane split to the right of it, run by `stet`, in place of the stet pane
/// opened from it before. The state is kept under `cache`. What to print
/// when it is done.
pub fn open(
    args: &[String],
    agent: Option<&str>,
    cache: &Path,
    stet: &str,
    rex: &dyn Rex,
) -> Result<String, Failure> {
    let (name, focus, style) = parse(args)?;
    let Some(agent) = agent.filter(|b| !b.is_empty()) else {
        return Err(Failure::usage(
            "stet open: run it inside a Rex pane (REX_BLOCK is not set)",
        ));
    };
    // Not markdown: said here, where the agent that asked reads it, and not
    // in a pane that would close on it.
    if is_org(Path::new(name)) {
        return Err(Failure::failed(format!("stet open: {NO_ORG}")));
    }
    // The new pane starts in another directory, so it gets the whole path.
    let file = match Path::new(name).canonicalize() {
        Ok(file) if file.is_file() => file,
        _ => return Err(Failure::failed(format!("stet open: {name}: no such file"))),
    };
    // One stet pane per agent pane: the one before is closed, if it is
    // still there.
    let panes = cache.join("panes");
    if let Err(e) = fs::create_dir_all(&panes) {
        return Err(Failure::failed(format!(
            "stet open: cannot make {}: {e}",
            panes.display()
        )));
    }
    let key = panes.join(state_name(agent));
    // (also the one a `tbv open` recorded, when stet was called tbv)
    let old_key = cache
        .parent()
        .unwrap_or(Path::new(""))
        .join(OLD_NAME)
        .join("panes")
        .join(state_name(agent));
    for (state, old) in [(&key, false), (&old_key, true)] {
        let Ok(before) = fs::read_to_string(state) else {
            continue;
        };
        let before = before.trim();
        if !before.is_empty() && before != agent {
            rex.run(&["block", "close", before]); // gone already: no matter
        }
        if old {
            let _ = fs::remove_file(state);
        }
    }
    let command = command(stet, &file, agent, focus, style);
    let command: Vec<&str> = command.iter().map(String::as_str).collect();
    let (code, out, err) = rex.run(&command);
    let block = match new_pane(&out) {
        Some(block) if code == 0 => block,
        _ => {
            let said = [out.trim(), err.trim()].join(" ");
            return Err(Failure::failed(format!(
                "stet open: could not read the new pane from rex: {}",
                said.trim()
            )));
        }
    };
    if let Err(e) = fs::write(&key, format!("{block}\n")) {
        return Err(Failure::failed(format!(
            "stet open: {block} is open, but cannot write {}: {e}",
            key.display()
        )));
    }
    Ok(format!("stet: showing {} in {block}", file.display()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::review::tests::temp_dir;
    use std::path::PathBuf;
    use std::sync::Mutex;

    fn strings(args: &[&str]) -> Vec<String> {
        args.iter().map(|a| a.to_string()).collect()
    }

    /// Records what it is asked to run; every `run` opens the next of
    /// `panes`, and fails when there are none left.
    struct Fake {
        calls: Mutex<Vec<Vec<String>>>,
        panes: Mutex<Vec<&'static str>>,
    }

    impl Fake {
        fn opening(panes: &[&'static str]) -> Self {
            Self {
                calls: Mutex::default(),
                panes: Mutex::new(panes.to_vec()),
            }
        }

        fn calls(&self) -> Vec<Vec<String>> {
            self.calls.lock().unwrap().clone()
        }

        /// The panes it was asked to close, in turn.
        fn closed(&self) -> Vec<String> {
            self.calls()
                .into_iter()
                .filter(|c| c[..2] == ["block", "close"])
                .map(|c| c[2].clone())
                .collect()
        }
    }

    impl Rex for Fake {
        fn run(&self, args: &[&str]) -> (i32, String, String) {
            self.calls.lock().unwrap().push(strings(args));
            if args.first() != Some(&"run") {
                return (0, String::new(), String::new());
            }
            let mut panes = self.panes.lock().unwrap();
            if panes.is_empty() {
                return (1, String::new(), "no such block".into());
            }
            let pane = panes.remove(0);
            // as `rex run --json` prints it, over several lines
            let json = format!(
                "{{\n  \"anchor_id\": \"{}\",\n  \"block_ids\": [\n    \"{pane}\"\n  ]\n}}\n",
                args[2]
            );
            (0, json, String::new())
        }
    }

    /// A directory with `plan.md` in it and a cache root `cache/stet`:
    /// the file as `canonicalize` names it, and the cache root.
    fn setup(name: &str) -> (PathBuf, PathBuf) {
        let dir = temp_dir(name).canonicalize().unwrap();
        let file = dir.join("plan.md");
        fs::write(&file, "# Plan\n").unwrap();
        (file, dir.join("cache").join("stet"))
    }

    fn open_plan(file: &Path, agent: &str, cache: &Path, rex: &Fake) -> Result<String, Failure> {
        let args = strings(&[&file.to_string_lossy()]);
        open(&args, Some(agent), cache, "/bin/stet", rex)
    }

    #[test]
    fn open_takes_a_file_and_focus() {
        assert_eq!(parse(&strings(&["a.md"])), Ok(("a.md", false, None)));
        assert_eq!(
            parse(&strings(&["--focus", "a.md"])),
            Ok(("a.md", true, None))
        );
        assert_eq!(
            parse(&strings(&["a.md", "--style", "tufte"])),
            Ok(("a.md", false, Some("tufte")))
        );
        assert_eq!(
            parse(&strings(&["--style=tufte", "a.md", "--focus"])),
            Ok(("a.md", true, Some("tufte")))
        );
        for bad in [
            &[][..],
            &["a.md", "b.md"],
            &["a.md", "--cwd"],
            &["a.md", "--style"],
        ] {
            assert_eq!(parse(&strings(bad)), Err(Failure::usage(USAGE)));
        }
    }

    #[test]
    fn open_splits_right_of_the_agent() {
        assert_eq!(
            command(
                "/bin/stet",
                Path::new("/tmp/plan.md"),
                "block:1",
                false,
                None
            ),
            strings(&[
                "run",
                "-b",
                "block:1",
                "--split",
                "right",
                "--ratio",
                "45",
                "--focus=false",
                "--label",
                "stet",
                "--cwd",
                "/tmp",
                "--json",
                "--",
                "/bin/stet",
                "/tmp/plan.md",
                "--agent",
                "block:1",
            ])
        );
        let focused = command("s", Path::new("/f"), "b", true, None);
        assert!(focused.contains(&"--focus=true".to_string()));
    }

    #[test]
    fn open_records_the_new_pane() {
        let (file, cache) = setup("records");
        let rex = Fake::opening(&["S1"]);
        assert_eq!(
            open_plan(&file, "block:1/a", &cache, &rex),
            Ok(format!("stet: showing {} in S1", file.display()))
        );
        // the state file is named after the agent's pane
        let state = cache.join("panes").join("block_1_a");
        assert_eq!(fs::read_to_string(state).unwrap(), "S1\n");
        assert_eq!(
            rex.calls(),
            [command("/bin/stet", &file, "block:1/a", false, None)]
        );
    }

    /// `--style` goes to the pane's stet, after `--agent`; without it the
    /// command is as it was.
    #[test]
    fn open_passes_the_style_on() {
        let (file, cache) = setup("style");
        let rex = Fake::opening(&["S1", "S2"]);
        let name = file.to_string_lossy().into_owned();
        let args = strings(&[&name, "--style", "tufte"]);
        open(&args, Some("AG"), &cache, "/bin/stet", &rex).unwrap();
        let calls = rex.calls();
        let plain = command("/bin/stet", &file, "AG", false, None);
        assert_eq!(calls[0][..plain.len()], plain[..]);
        let end = ["/bin/stet", &name, "--agent", "AG", "--style", "tufte"];
        assert_eq!(calls[0][calls[0].len() - end.len()..], end);
        open_plan(&file, "AG2", &cache, &rex).unwrap();
        assert_eq!(
            rex.calls()[1],
            command("/bin/stet", &file, "AG2", false, None)
        );
    }

    #[test]
    fn open_twice_closes_the_first() {
        let (file, cache) = setup("twice");
        let rex = Fake::opening(&["S1", "S2"]);
        open_plan(&file, "AG", &cache, &rex).unwrap();
        assert_eq!(rex.closed(), [""; 0]);
        open_plan(&file, "AG", &cache, &rex).unwrap();
        assert_eq!(rex.closed(), ["S1"]);
        // S1 is closed before S2 is opened, and S2 is the one to close next
        let calls = rex.calls();
        assert_eq!(calls.len(), 3);
        assert_eq!(calls[1], ["block", "close", "S1"]);
        assert_eq!(calls[2][0], "run");
        let state = cache.join("panes").join("AG");
        assert_eq!(fs::read_to_string(state).unwrap(), "S2\n");
        // another agent pane has a stet pane of its own
        let other = Fake::opening(&["S3"]);
        open_plan(&file, "AG2", &cache, &other).unwrap();
        assert_eq!(other.closed(), [""; 0]);
    }

    #[test]
    fn open_never_closes_the_agent_itself() {
        let (file, cache) = setup("itself");
        let state = cache.join("panes").join("AG");
        fs::create_dir_all(state.parent().unwrap()).unwrap();
        fs::write(&state, "AG\n").unwrap();
        let rex = Fake::opening(&["S1"]);
        open_plan(&file, "AG", &cache, &rex).unwrap();
        assert_eq!(rex.closed(), [""; 0]);
        assert_eq!(fs::read_to_string(&state).unwrap(), "S1\n");
        // nor a pane of no name
        fs::write(&state, "\n").unwrap();
        let rex = Fake::opening(&["S2"]);
        open_plan(&file, "AG", &cache, &rex).unwrap();
        assert_eq!(rex.closed(), [""; 0]);
    }

    #[test]
    fn open_reads_and_removes_the_tbv_state() {
        let (file, cache) = setup("tbv");
        let old = cache
            .parent()
            .unwrap()
            .join("tbv")
            .join("panes")
            .join("A_G");
        fs::create_dir_all(old.parent().unwrap()).unwrap();
        fs::write(&old, "T1\n").unwrap();
        let rex = Fake::opening(&["S1"]);
        open_plan(&file, "A:G", &cache, &rex).unwrap();
        assert_eq!(rex.closed(), ["T1"]);
        assert!(!old.exists());
        let state = cache.join("panes").join("A_G");
        assert_eq!(fs::read_to_string(state).unwrap(), "S1\n");
    }

    #[test]
    fn open_without_rex_block_exits_2() {
        let (file, cache) = setup("no-block");
        let rex = Fake::opening(&["S1"]);
        let args = strings(&[&file.to_string_lossy()]);
        for agent in [None, Some("")] {
            assert_eq!(
                open(&args, agent, &cache, "/bin/stet", &rex),
                Err(Failure {
                    code: 2,
                    message: "stet open: run it inside a Rex pane (REX_BLOCK is not set)".into(),
                })
            );
        }
        assert_eq!(rex.calls(), [[""; 0]; 0]);
    }

    #[test]
    fn open_refuses_an_org_file() {
        let (file, cache) = setup("org");
        let state = cache.join("panes").join("AG");
        fs::create_dir_all(state.parent().unwrap()).unwrap();
        fs::write(&state, "S0\n").unwrap();
        // there, and readable: it is its name that is refused
        let org = file.with_file_name("notes.ORG");
        fs::write(&org, "* Heading\n").unwrap();
        let rex = Fake::opening(&["S1"]);
        let name = org.to_string_lossy().into_owned();
        assert_eq!(
            open(&strings(&[&name]), Some("AG"), &cache, "/bin/stet", &rex),
            Err(Failure {
                code: 1,
                message: format!(
                    "stet open: org files are not read by stet {} (markdown only)",
                    env!("CARGO_PKG_VERSION")
                ),
            })
        );
        // no pane is made, and the one opened before stays as it is
        assert_eq!(rex.calls(), [[""; 0]; 0]);
        assert_eq!(fs::read_to_string(&state).unwrap(), "S0\n");
    }

    #[test]
    fn open_missing_file_exits_1() {
        let (file, cache) = setup("missing");
        let state = cache.join("panes").join("AG");
        fs::create_dir_all(state.parent().unwrap()).unwrap();
        fs::write(&state, "S0\n").unwrap();
        let rex = Fake::opening(&["S1"]);
        let name = file
            .with_file_name("none.md")
            .to_string_lossy()
            .into_owned();
        assert_eq!(
            open(&strings(&[&name]), Some("AG"), &cache, "/bin/stet", &rex),
            Err(Failure {
                code: 1,
                message: format!("stet open: {name}: no such file"),
            })
        );
        // the pane opened before stays as it is
        assert_eq!(rex.calls(), [[""; 0]; 0]);
        assert_eq!(fs::read_to_string(&state).unwrap(), "S0\n");
    }

    #[test]
    fn open_says_what_rex_said_when_no_pane_opens() {
        let (file, cache) = setup("refused");
        let rex = Fake::opening(&[]);
        assert_eq!(
            open_plan(&file, "AG", &cache, &rex),
            Err(Failure {
                code: 1,
                message: "stet open: could not read the new pane from rex: no such block".into(),
            })
        );
        assert!(!cache.join("panes").join("AG").exists());
    }
}

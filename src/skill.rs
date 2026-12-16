//! `stet skill setup|status|remove|show`: the stet skill, installed where
//! the agents look for skills (`skill` in `launcher.ts`).
use std::ffi::OsString;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

use crate::open::Failure;

pub const USAGE: &str = "usage: stet skill [setup [--force]|status|remove|show]";

/// The skill: `skills/stet/SKILL.md` of the repo.
pub const SKILL: &str = include_str!("../skills/stet/SKILL.md");

/// The line that says an installed skill is stet's own to update and remove.
const MARKER: &str =
    "<!-- Installed by \"stet skill setup\". Remove it with \"stet skill remove\". -->";
/// What stet was called before: `stet skill` knows the skill
/// `tbv skill setup` installed.
const OLD_NAME: &str = "tbv";
const OLD_MARKER: &str =
    "<!-- Installed by \"tbv skill setup\". Remove it with \"tbv skill remove\". -->";

/// The skill as installed: `src` with the marker after its frontmatter,
/// byte for byte what TypeScript stet installs.
pub fn installed(src: &str) -> String {
    let mut rules = 0;
    let mut text = String::with_capacity(src.len() + MARKER.len() + 1);
    for line in src.strip_suffix('\n').unwrap_or(src).split('\n') {
        text.push_str(line);
        text.push('\n');
        if line == "---" {
            rules += 1;
            if rules == 2 {
                text.push_str(MARKER);
                text.push('\n');
            }
        }
    }
    text
}

/// Where the agents are looked for.
pub struct Env {
    /// `$HOME`
    pub home: PathBuf,
    /// `$CLAUDE_CONFIG_DIR`: Claude Code's directory, `~/.claude` without it.
    pub claude: Option<PathBuf>,
    /// `$XDG_CONFIG_HOME`, `~/.config` without it: OpenCode's is in it.
    pub xdg_config: Option<PathBuf>,
}

impl Env {
    /// Of this process. A variable that is set but empty counts as unset.
    pub fn from_process() -> Env {
        let var = |name| {
            std::env::var_os(name)
                .filter(|v: &OsString| !v.is_empty())
                .map(PathBuf::from)
        };
        Env {
            home: var("HOME").or_else(std::env::home_dir).unwrap_or_default(),
            claude: var("CLAUDE_CONFIG_DIR"),
            xdg_config: var("XDG_CONFIG_HOME"),
        }
    }

    /// With nothing set but `$HOME`.
    pub fn home(home: &Path) -> Env {
        Env {
            home: home.to_path_buf(),
            claude: None,
            xdg_config: None,
        }
    }
}

/// A place agents look for skills, and whose it is.
struct Target {
    who: &'static str,
    /// The directory of the stet skill there.
    dir: PathBuf,
}

/// One entry per place agents look for skills, for the agents found.
fn targets(env: &Env) -> Vec<Target> {
    let home = &env.home;
    let mut targets = Vec::new();
    let claude = env.claude.clone().unwrap_or_else(|| home.join(".claude"));
    if claude.is_dir() {
        targets.push(Target {
            who: "Claude Code",
            dir: claude.join("skills/stet"),
        });
    }
    let config = env
        .xdg_config
        .clone()
        .unwrap_or_else(|| home.join(".config"));
    let others = [
        home.join(".agents"),
        home.join(".codex"),
        config.join("opencode"),
        home.join(".pi"),
    ];
    if others.iter().any(|d| d.is_dir()) {
        targets.push(Target {
            who: "Codex, OpenCode, Pi",
            dir: home.join(".agents/skills/stet"),
        });
    }
    targets
}

/// The `SKILL.md` of the skill in `dir`, if there is one to read.
fn read(dir: &Path) -> Option<String> {
    let bytes = fs::read(dir.join("SKILL.md")).ok()?;
    Some(String::from_utf8_lossy(&bytes).into_owned())
}

/// The stet skill in a directory.
#[derive(Clone, Copy, Debug, PartialEq)]
enum State {
    Current,
    Outdated,
    Missing,
    /// A stet skill stet did not install.
    Other,
}

impl State {
    fn name(self) -> &'static str {
        match self {
            State::Current => "current",
            State::Outdated => "outdated",
            State::Missing => "missing",
            State::Other => "other",
        }
    }
}

fn state(dir: &Path, want: &str) -> State {
    match read(dir) {
        None => State::Missing,
        Some(have) if !have.contains(MARKER) && !have.contains(OLD_MARKER) => State::Other,
        Some(have) if have == want => State::Current,
        Some(_) => State::Outdated,
    }
}

/// The skill of the old name, beside the new one.
#[derive(Clone, Copy, PartialEq)]
enum Old {
    /// tbv installed it: it has tbv's marker.
    Ours,
    Other,
    Missing,
}

fn old_dir(dir: &Path) -> PathBuf {
    dir.with_file_name(OLD_NAME)
}

fn old_state(dir: &Path) -> Old {
    match read(&old_dir(dir)) {
        None => Old::Missing,
        Some(have) if have.contains(OLD_MARKER) => Old::Ours,
        Some(_) => Old::Other,
    }
}

/// Removes the skill in `dir`, and `dir` when nothing else is in it.
fn remove_skill(dir: &Path) {
    let _ = fs::remove_file(dir.join("SKILL.md"));
    let _ = fs::remove_dir(dir); // (fails when something else is in it)
}

/// `stet skill ARGS`, its lines written to `out`.
pub fn skill(args: &[String], env: &Env, out: &mut dyn Write) -> Result<(), Failure> {
    let home = env.home.to_string_lossy().into_owned();
    let pretty = |p: &Path| {
        let p = p.to_string_lossy().into_owned();
        match p.strip_prefix(&home) {
            Some(rest) if rest.starts_with('/') => format!("~{rest}"),
            _ => p,
        }
    };
    let cmd = args.first().map_or("status", String::as_str);
    // (a reader that has gone, `stet skill show | head`, is no failure)
    if cmd == "show" {
        let _ = out.write_all(SKILL.as_bytes());
        return Ok(());
    }
    let mut say = |line: String| {
        let _ = writeln!(out, "{line}");
    };
    let targets = targets(env);
    if targets.is_empty() {
        return Err(Failure::failed(
            "stet skill: found no agent (looked for ~/.claude, ~/.agents, ~/.codex, opencode, ~/.pi)",
        ));
    }
    let want = installed(SKILL);
    // Removes the old-named skill tbv installed, and says so; one tbv did
    // not install is left.
    let drop_old = |who: &str, dir: &Path, say: &mut dyn FnMut(String)| {
        let old = old_dir(dir);
        match old_state(dir) {
            Old::Ours => {
                remove_skill(&old);
                say(format!(
                    "{who}: removed the old {OLD_NAME} skill  {}",
                    pretty(&old)
                ));
            }
            Old::Other => say(format!(
                "{who}: {} holds a {OLD_NAME} skill {OLD_NAME} did not install; left alone",
                pretty(&old)
            )),
            Old::Missing => {}
        }
    };
    match cmd {
        "setup" | "install" => {
            let force = args.get(1).is_some_and(|a| a == "--force");
            for Target { who, dir } in &targets {
                let s = state(dir, &want);
                if s == State::Other && !force {
                    say(format!(
                        "{who}: {} holds a stet skill stet did not install; left alone (--force replaces it)",
                        pretty(dir)
                    ));
                    drop_old(who, dir, &mut say);
                    continue;
                }
                fs::create_dir_all(dir)
                    .and_then(|()| fs::write(dir.join("SKILL.md"), &want))
                    .map_err(|e| {
                        Failure::failed(format!(
                            "stet skill: cannot write {}: {e}",
                            pretty(&dir.join("SKILL.md"))
                        ))
                    })?;
                let done = match s {
                    State::Current => "already current",
                    State::Missing => "installed",
                    State::Outdated | State::Other => "updated",
                };
                say(format!("{who}: {done}  {}", pretty(dir)));
                drop_old(who, dir, &mut say);
            }
            Ok(())
        }
        "status" => {
            for Target { who, dir } in &targets {
                say(format!(
                    "{who}: {}  {}",
                    state(dir, &want).name(),
                    pretty(dir)
                ));
                let old = pretty(&old_dir(dir));
                match old_state(dir) {
                    Old::Ours => say(format!(
                        "{who}: the old {OLD_NAME} skill is still installed  {old}  (\"stet skill setup\" removes it)"
                    )),
                    Old::Other => say(format!(
                        "{who}: {old} holds a {OLD_NAME} skill {OLD_NAME} did not install"
                    )),
                    Old::Missing => {}
                }
            }
            Ok(())
        }
        "remove" | "uninstall" => {
            for Target { who, dir } in &targets {
                match state(dir, &want) {
                    State::Missing => say(format!("{who}: not installed")),
                    State::Other => say(format!(
                        "{who}: {} was not installed by stet; left alone",
                        pretty(dir)
                    )),
                    State::Current | State::Outdated => {
                        remove_skill(dir);
                        say(format!("{who}: removed  {}", pretty(dir)));
                    }
                }
                drop_old(who, dir, &mut say);
            }
            Ok(())
        }
        _ => Err(Failure::usage(USAGE)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::review::tests::temp_dir;

    /// A home of this test's own, with `dirs` in it.
    fn home(name: &str, dirs: &[&str]) -> PathBuf {
        let home = temp_dir(&format!("skill-{name}"));
        for d in dirs {
            fs::create_dir_all(home.join(d)).unwrap();
        }
        home
    }

    /// `stet skill ARGS` in `home`: what it printed, or why it failed.
    fn run(home: &Path, args: &[&str]) -> Result<String, Failure> {
        let args: Vec<String> = args.iter().map(|a| a.to_string()).collect();
        let mut out = Vec::new();
        skill(&args, &Env::home(home), &mut out)?;
        Ok(String::from_utf8(out).unwrap())
    }

    fn said(home: &Path, args: &[&str]) -> String {
        run(home, args).unwrap()
    }

    fn text(file: &Path) -> String {
        fs::read_to_string(file).unwrap()
    }

    const CLAUDE: &str = ".claude/skills/stet/SKILL.md";
    const AGENTS: &str = ".agents/skills/stet/SKILL.md";

    /// The skill `tbv skill setup` installed: in skills/tbv, with tbv's
    /// marker.
    const OLD: &str = "---\nname: tbv\ndescription: old\n---\n<!-- Installed by \"tbv skill setup\". Remove it with \"tbv skill remove\". -->\n\n# tbv\n";

    // ---- the skill's text ----

    #[test]
    fn the_skill_starts_a_document_with_its_top_layers() {
        let description = SKILL
            .lines()
            .find(|l| l.starts_with("description:"))
            .unwrap();
        assert!(description.contains("asks you to write, draft or start a document"));
        assert!(SKILL.contains("## Starting a document"));
        assert!(SKILL.contains("zM"));
        assert!(SKILL.lines().count() < 130);
    }

    #[test]
    fn the_skill_says_how_to_write_a_style() {
        let description = SKILL
            .lines()
            .find(|l| l.starts_with("description:"))
            .unwrap();
        assert!(description.contains("asks for a different look for stet's pages"));
        let section = SKILL
            .split("## Writing a style")
            .nth(1)
            .expect("the section")
            .split("\n## ")
            .next()
            .unwrap();
        assert!(section.lines().count() <= 18);
        for said in [
            "stet style show house",
            "#import \"house.typ\": *",
            "#import \"house.typ\" as house",
            "house.title(",
            "stet open --style",
            "config.toml",
            "stet style path",
        ] {
            assert!(section.contains(said), "{said}");
        }
    }

    #[test]
    fn the_skill_is_for_markdown_only() {
        assert!(SKILL.starts_with("---\nname: stet\ndescription: "));
        assert!(SKILL.contains("stet open"));
        // the Rust stet shows no org files
        assert!(!SKILL.contains(".org") && !SKILL.contains(" org"));
    }

    #[test]
    fn installed_puts_the_marker_after_the_frontmatter() {
        let text = installed("---\nname: x\n---\n\n# x\n\n---\n\nmore\n");
        assert_eq!(
            text,
            format!("---\nname: x\n---\n{MARKER}\n\n# x\n\n---\n\nmore\n")
        );
        // one newline at the end, whatever the source ends with
        assert_eq!(
            installed("---\n---\nbody"),
            format!("---\n---\n{MARKER}\nbody\n")
        );
        assert_eq!(
            installed("---\n---\nbody\n\n"),
            format!("---\n---\n{MARKER}\nbody\n\n")
        );
    }

    // ---- the states ----

    #[test]
    fn status_missing() {
        let h = home("missing", &[".claude", ".codex"]);
        assert_eq!(
            said(&h, &["status"]),
            "Claude Code: missing  ~/.claude/skills/stet\n\
             Codex, OpenCode, Pi: missing  ~/.agents/skills/stet\n"
        );
        // status is what `stet skill` alone does, and it writes nothing
        assert_eq!(said(&h, &[]), said(&h, &["status"]));
        assert!(!h.join(".claude/skills").exists());
        assert!(!h.join(".agents").exists());
    }

    #[test]
    fn status_current() {
        let h = home("current", &[".claude"]);
        said(&h, &["setup"]);
        assert_eq!(
            said(&h, &["status"]),
            "Claude Code: current  ~/.claude/skills/stet\n"
        );
    }

    #[test]
    fn status_outdated() {
        let h = home("outdated", &[".claude"]);
        said(&h, &["setup"]);
        let f = h.join(CLAUDE);
        fs::write(&f, text(&f) + "\nextra\n").unwrap();
        assert_eq!(
            said(&h, &["status"]),
            "Claude Code: outdated  ~/.claude/skills/stet\n"
        );
        assert_eq!(
            said(&h, &["setup"]),
            "Claude Code: updated  ~/.claude/skills/stet\n"
        );
        assert_eq!(
            said(&h, &["status"]),
            "Claude Code: current  ~/.claude/skills/stet\n"
        );
    }

    #[test]
    fn status_outdated_for_an_install_by_tbv() {
        // tbv's marker in skills/stet: ours, to be updated
        let h = home("outdated-tbv", &[".claude/skills/stet"]);
        fs::write(h.join(CLAUDE), OLD).unwrap();
        assert_eq!(
            said(&h, &["status"]),
            "Claude Code: outdated  ~/.claude/skills/stet\n"
        );
    }

    #[test]
    fn status_other() {
        let h = home("other", &[".claude/skills/stet"]);
        fs::write(h.join(CLAUDE), "mine\n").unwrap();
        assert_eq!(
            said(&h, &["status"]),
            "Claude Code: other  ~/.claude/skills/stet\n"
        );
    }

    /// The marker put in as `installedSkill` of `launcher.ts` puts it in,
    /// written out again here: the last newline off, the marker as a line of
    /// its own after the second `---` line, one newline at the end.
    fn as_typescript_installs(src: &str) -> String {
        let src = src.strip_suffix('\n').unwrap_or(src);
        let mut lines: Vec<&str> = src.split('\n').collect();
        let second = lines
            .iter()
            .enumerate()
            .filter(|(_, l)| **l == "---")
            .map(|(i, _)| i)
            .nth(1)
            .unwrap();
        lines.insert(
            second + 1,
            "<!-- Installed by \"stet skill setup\". Remove it with \"stet skill remove\". -->",
        );
        lines.join("\n") + "\n"
    }

    #[test]
    fn status_of_a_typescript_install_is_current() {
        let h = home(
            "typescript",
            &[".claude/skills/stet", ".agents/skills/stet"],
        );
        let theirs = as_typescript_installs(SKILL);
        assert!(theirs.starts_with("---\nname: stet\ndescription: "));
        for f in [CLAUDE, AGENTS] {
            fs::write(h.join(f), &theirs).unwrap();
        }
        assert_eq!(
            said(&h, &["status"]),
            "Claude Code: current  ~/.claude/skills/stet\n\
             Codex, OpenCode, Pi: current  ~/.agents/skills/stet\n"
        );
        assert_eq!(
            said(&h, &["setup"]),
            "Claude Code: already current  ~/.claude/skills/stet\n\
             Codex, OpenCode, Pi: already current  ~/.agents/skills/stet\n"
        );
        assert_eq!(text(&h.join(CLAUDE)), theirs);
    }

    // ---- the commands ----

    #[test]
    fn setup_installs_for_each_agent_found() {
        let h = home("setup", &[".claude", ".codex"]);
        assert_eq!(
            said(&h, &["setup"]),
            "Claude Code: installed  ~/.claude/skills/stet\n\
             Codex, OpenCode, Pi: installed  ~/.agents/skills/stet\n"
        );
        for f in [CLAUDE, AGENTS] {
            let text = text(&h.join(f));
            assert!(text.starts_with("---\nname: stet\n"));
            assert!(text.contains("\n---\n<!-- Installed by \"stet skill setup\". Remove it with \"stet skill remove\". -->\n"));
            assert!(text.contains("stet open"));
            assert_eq!(text.replacen(&format!("{MARKER}\n"), "", 1), SKILL);
        }
        assert!(said(&h, &["setup"]).contains("already current"));
        // `install` is another name for it
        assert!(said(&h, &["install"]).contains("already current"));
    }

    #[test]
    fn setup_only_for_the_agents_that_are_there() {
        let h = home("only", &[".claude"]);
        said(&h, &["setup"]);
        assert!(h.join(CLAUDE).exists());
        assert!(!h.join(".agents").exists());
        // each of the others' directories asks for ~/.agents/skills/stet
        for dir in [".agents", ".codex", ".config/opencode", ".pi"] {
            let h = home("only-other", &[dir]);
            assert_eq!(
                said(&h, &["setup"]),
                "Codex, OpenCode, Pi: installed  ~/.agents/skills/stet\n"
            );
            assert!(!h.join(".claude").exists());
        }
    }

    #[test]
    fn setup_follows_claude_config_dir_and_xdg_config_home() {
        let h = home("env", &["elsewhere/claude", "xdg/opencode"]);
        let env = Env {
            home: h.clone(),
            claude: Some(h.join("elsewhere/claude")),
            xdg_config: Some(h.join("xdg")),
        };
        let mut out = Vec::new();
        skill(&["setup".to_string()], &env, &mut out).unwrap();
        assert_eq!(
            String::from_utf8(out).unwrap(),
            "Claude Code: installed  ~/elsewhere/claude/skills/stet\n\
             Codex, OpenCode, Pi: installed  ~/.agents/skills/stet\n"
        );
        assert!(h.join("elsewhere/claude/skills/stet/SKILL.md").exists());
        assert!(!h.join(".claude").exists());
    }

    #[test]
    fn a_path_outside_home_is_printed_whole() {
        let h = home("outside", &["home", "homely/claude"]);
        let env = Env {
            home: h.join("home"),
            claude: Some(h.join("homely/claude")),
            xdg_config: None,
        };
        let mut out = Vec::new();
        skill(&["status".to_string()], &env, &mut out).unwrap();
        assert_eq!(
            String::from_utf8(out).unwrap(),
            format!(
                "Claude Code: missing  {}\n",
                h.join("homely/claude/skills/stet").display()
            )
        );
    }

    #[test]
    fn setup_leaves_another_skill_alone() {
        let h = home("alone", &[".claude/skills/stet"]);
        let f = h.join(CLAUDE);
        fs::write(&f, "mine\n").unwrap();
        assert_eq!(
            said(&h, &["setup"]),
            "Claude Code: ~/.claude/skills/stet holds a stet skill stet did not install; left alone (--force replaces it)\n"
        );
        assert_eq!(text(&f), "mine\n");
        // --force counts only where the TypeScript looks for it: after setup
        assert_eq!(run(&h, &["--force", "setup"]).unwrap_err().code, 2);
        assert!(said(&h, &["setup", "now", "--force"]).contains("left alone"));
        assert_eq!(text(&f), "mine\n");
    }

    #[test]
    fn setup_force_replaces_it() {
        let h = home("force", &[".claude/skills/stet"]);
        let f = h.join(CLAUDE);
        fs::write(&f, "mine\n").unwrap();
        assert_eq!(
            said(&h, &["setup", "--force"]),
            "Claude Code: updated  ~/.claude/skills/stet\n"
        );
        assert_eq!(text(&f), installed(SKILL));
    }

    #[test]
    fn remove_takes_the_skill_away() {
        let h = home("remove", &[".claude", ".codex"]);
        said(&h, &["setup"]);
        assert_eq!(
            said(&h, &["remove"]),
            "Claude Code: removed  ~/.claude/skills/stet\n\
             Codex, OpenCode, Pi: removed  ~/.agents/skills/stet\n"
        );
        assert!(!h.join(".claude/skills/stet").exists());
        assert!(!h.join(".agents/skills/stet").exists());
        assert_eq!(
            said(&h, &["uninstall"]),
            "Claude Code: not installed\nCodex, OpenCode, Pi: not installed\n"
        );
    }

    #[test]
    fn remove_only_removes_ours() {
        let h = home("ours", &[".claude/skills/stet", ".agents/skills/stet"]);
        let (mine, ours) = (h.join(CLAUDE), h.join(AGENTS));
        fs::write(&mine, "mine\n").unwrap();
        // ours, edited since, with a file of someone else's beside it
        fs::write(&ours, installed(SKILL) + "\nextra\n").unwrap();
        let notes = h.join(".agents/skills/stet/notes.md");
        fs::write(&notes, "kept\n").unwrap();
        assert_eq!(
            said(&h, &["remove"]),
            "Claude Code: ~/.claude/skills/stet was not installed by stet; left alone\n\
             Codex, OpenCode, Pi: removed  ~/.agents/skills/stet\n"
        );
        assert_eq!(text(&mine), "mine\n");
        assert!(!ours.exists());
        assert_eq!(text(&notes), "kept\n");
    }

    #[test]
    fn show_prints_the_skill_without_the_marker() {
        // with no agent at all: show needs none
        let h = home("show", &[]);
        assert_eq!(said(&h, &["show"]), SKILL);
        assert!(!SKILL.contains(MARKER));
    }

    #[test]
    fn no_agent_found_exits_1() {
        let h = home("none", &[]);
        for cmd in ["setup", "status", "remove"] {
            assert_eq!(
                run(&h, &[cmd]),
                Err(Failure {
                    code: 1,
                    message: "stet skill: found no agent (looked for ~/.claude, ~/.agents, ~/.codex, opencode, ~/.pi)".into(),
                })
            );
        }
        assert!(fs::read_dir(&h).unwrap().next().is_none());
    }

    #[test]
    fn an_unknown_command_exits_2() {
        let h = home("unknown", &[".claude"]);
        assert_eq!(
            run(&h, &["upgrade"]),
            Err(Failure {
                code: 2,
                message: "usage: stet skill [setup [--force]|status|remove|show]".into(),
            })
        );
    }

    #[test]
    fn setup_that_cannot_write_exits_1() {
        // skills is a file: no directory can be made in it
        let h = home("unwritable", &[".claude"]);
        fs::write(h.join(".claude/skills"), "").unwrap();
        let failure = run(&h, &["setup"]).unwrap_err();
        assert_eq!(failure.code, 1);
        assert!(
            failure
                .message
                .starts_with("stet skill: cannot write ~/.claude/skills/stet/SKILL.md: "),
            "{}",
            failure.message
        );
    }

    // ---- the skill of the old name ----

    #[test]
    fn setup_removes_the_old_tbv_skill_it_installed() {
        let h = home("tbv", &[".claude/skills/tbv", ".agents/skills/tbv"]);
        for d in [".claude", ".agents"] {
            fs::write(h.join(d).join("skills/tbv/SKILL.md"), OLD).unwrap();
        }
        assert_eq!(
            said(&h, &["status"]),
            "Claude Code: missing  ~/.claude/skills/stet\n\
             Claude Code: the old tbv skill is still installed  ~/.claude/skills/tbv  (\"stet skill setup\" removes it)\n\
             Codex, OpenCode, Pi: missing  ~/.agents/skills/stet\n\
             Codex, OpenCode, Pi: the old tbv skill is still installed  ~/.agents/skills/tbv  (\"stet skill setup\" removes it)\n"
        );
        assert_eq!(
            said(&h, &["setup"]),
            "Claude Code: installed  ~/.claude/skills/stet\n\
             Claude Code: removed the old tbv skill  ~/.claude/skills/tbv\n\
             Codex, OpenCode, Pi: installed  ~/.agents/skills/stet\n\
             Codex, OpenCode, Pi: removed the old tbv skill  ~/.agents/skills/tbv\n"
        );
        for d in [".claude", ".agents"] {
            assert!(!h.join(d).join("skills/tbv").exists());
            assert_eq!(
                text(&h.join(d).join("skills/stet/SKILL.md")),
                installed(SKILL)
            );
        }
        assert!(!said(&h, &["status"]).contains("tbv"));
        assert!(!said(&h, &["setup"]).contains("tbv"));
    }

    #[test]
    fn a_tbv_skill_tbv_did_not_install_stays() {
        // and so does anything else in the old skill's directory
        let h = home("tbv-other", &[".claude/skills/tbv", ".agents/skills/tbv"]);
        let mine = h.join(".claude/skills/tbv/SKILL.md");
        let extra = h.join(".agents/skills/tbv/notes.md");
        fs::write(&mine, "mine\n").unwrap();
        fs::write(h.join(".agents/skills/tbv/SKILL.md"), OLD).unwrap();
        fs::write(&extra, "kept\n").unwrap();
        assert!(
            said(&h, &["status"]).contains(
                "Claude Code: ~/.claude/skills/tbv holds a tbv skill tbv did not install\n"
            )
        );
        let setup = said(&h, &["setup"]);
        assert!(setup.contains(
            "Claude Code: ~/.claude/skills/tbv holds a tbv skill tbv did not install; left alone\n"
        ));
        assert_eq!(text(&mine), "mine\n");
        assert!(!h.join(".agents/skills/tbv/SKILL.md").exists());
        assert_eq!(text(&extra), "kept\n");
        said(&h, &["remove"]);
        assert_eq!(text(&mine), "mine\n");
    }

    #[test]
    fn setup_removes_the_old_skill_where_it_leaves_another_alone() {
        let h = home("tbv-alone", &[".claude/skills/stet", ".claude/skills/tbv"]);
        let mine = h.join(CLAUDE);
        fs::write(&mine, "mine\n").unwrap();
        fs::write(h.join(".claude/skills/tbv/SKILL.md"), OLD).unwrap();
        assert_eq!(
            said(&h, &["setup"]),
            "Claude Code: ~/.claude/skills/stet holds a stet skill stet did not install; left alone (--force replaces it)\n\
             Claude Code: removed the old tbv skill  ~/.claude/skills/tbv\n"
        );
        assert_eq!(text(&mine), "mine\n");
        assert!(!h.join(".claude/skills/tbv").exists());
    }

    #[test]
    fn remove_takes_the_old_tbv_skill_away_too() {
        let h = home("tbv-remove", &[".claude/skills/tbv"]);
        fs::write(h.join(".claude/skills/tbv/SKILL.md"), OLD).unwrap();
        assert_eq!(
            said(&h, &["remove"]),
            "Claude Code: not installed\n\
             Claude Code: removed the old tbv skill  ~/.claude/skills/tbv\n"
        );
        assert!(!h.join(".claude/skills/tbv").exists());
    }
}

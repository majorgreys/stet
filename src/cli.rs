//! The command line of `stet FILE`.
use std::path::{Path, PathBuf};

/// `stet FILE [--agent BLOCK] [--style NAME]`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Args {
    pub file: PathBuf,
    /// The agent's pane, for the review.
    pub agent: Option<String>,
    /// The style asked for, which goes before `STET_STYLE` and the config file.
    pub style: Option<String>,
}

pub const USAGE: &str = "usage: stet FILE [--agent BLOCK] [--style NAME]
       stet open FILE [--focus] [--style NAME]
       stet demo
       stet skill [setup [--force]|status|remove|show]
       stet style [list|show NAME|path]
       stet --version | --licenses";

/// What stet says of an org file. The TypeScript stet read org, and a skill it
/// installed may still tell an agent to open one: typeset as markdown it
/// would look like a fault of the page, so it is refused by name.
pub const NO_ORG: &str = concat!(
    "org files are not read by stet ",
    env!("CARGO_PKG_VERSION"),
    " (markdown only)"
);

/// Is `file` an org file, by its name? `.org`, in any case.
pub fn is_org(file: &Path) -> bool {
    file.extension()
        .is_some_and(|x| x.eq_ignore_ascii_case("org"))
}

/// The command line, less the program's name. `env_agent` is `STET_AGENT`,
/// used when there is no `--agent`.
pub fn parse_args(
    args: impl IntoIterator<Item = String>,
    env_agent: Option<String>,
) -> Result<Args, String> {
    let (mut file, mut agent, mut style) = (None, None, None);
    let mut args = args.into_iter();
    while let Some(arg) = args.next() {
        if arg == "--agent" {
            agent = Some(args.next().ok_or(USAGE)?);
        } else if let Some(block) = arg.strip_prefix("--agent=") {
            agent = Some(block.to_string());
        } else if arg == "--style" {
            style = Some(args.next().ok_or(USAGE)?);
        } else if let Some(name) = arg.strip_prefix("--style=") {
            style = Some(name.to_string());
        } else if arg.starts_with("--") || file.is_some() {
            return Err(USAGE.to_string());
        } else {
            file = Some(PathBuf::from(arg));
        }
    }
    Ok(Args {
        file: file.ok_or(USAGE)?,
        agent: agent.or(env_agent).filter(|a| !a.is_empty()),
        style,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn org_files_are_known_by_their_name() {
        for org in ["notes.org", "notes.ORG", "a/b.Org", "plan.md.org"] {
            assert!(is_org(Path::new(org)), "{org}");
        }
        for other in ["plan.md", "org", "notes.org.md", "notes.orgx", ".org"] {
            assert!(!is_org(Path::new(other)), "{other}");
        }
        assert_eq!(
            NO_ORG,
            format!(
                "org files are not read by stet {} (markdown only)",
                env!("CARGO_PKG_VERSION")
            )
        );
    }

    fn args(list: &[&str], env: Option<&str>) -> Result<Args, String> {
        parse_args(list.iter().map(|s| s.to_string()), env.map(str::to_string))
    }

    #[test]
    fn cli_takes_a_file_and_an_agent() {
        let with = |agent: Option<&str>| Args {
            file: PathBuf::from("plan.md"),
            agent: agent.map(str::to_string),
            style: None,
        };
        assert_eq!(args(&["plan.md"], None), Ok(with(None)));
        assert_eq!(
            args(&["plan.md", "--agent", "block:1"], None),
            Ok(with(Some("block:1")))
        );
        assert_eq!(
            args(&["--agent=block:1", "plan.md"], None),
            Ok(with(Some("block:1")))
        );
        // STET_AGENT is the fallback
        assert_eq!(
            args(&["plan.md"], Some("block:2")),
            Ok(with(Some("block:2")))
        );
        assert_eq!(
            args(&["plan.md", "--agent", "block:1"], Some("block:2")),
            Ok(with(Some("block:1")))
        );
        assert_eq!(args(&["plan.md"], Some("")), Ok(with(None)));
        for bad in [
            &[][..],
            &["--agent", "b"],
            &["a.md", "b.md"],
            &["a.md", "--agent"],
            &["a.md", "--what"],
            &["a.md", "--style"],
        ] {
            assert_eq!(args(bad, None), Err(USAGE.to_string()), "{bad:?}");
        }
    }

    #[test]
    fn cli_takes_a_style() {
        for list in [
            &["plan.md", "--style", "tufte"][..],
            &["--style=tufte", "plan.md"],
        ] {
            let got = args(list, Some("block:2")).unwrap();
            assert_eq!(got.style.as_deref(), Some("tufte"), "{list:?}");
            assert_eq!(got.file, PathBuf::from("plan.md"));
            assert_eq!(got.agent.as_deref(), Some("block:2"));
        }
        assert_eq!(args(&["plan.md"], None).unwrap().style, None);
    }
}

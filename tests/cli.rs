//! The binary's own command line, run as a program.
use std::process::Command;

/// `stet FILE.org` is refused before the terminal is taken: The TypeScript stet read
/// org, and typeset as markdown it would pass for a fault of the page.
#[test]
fn an_org_file_is_refused() {
    let dir = std::env::temp_dir().join(format!("stet-rs-cli-org-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    for name in ["notes.org", "NOTES.ORG"] {
        let file = dir.join(name);
        std::fs::write(&file, "* Heading\n").unwrap();
        let out = Command::new(env!("CARGO_BIN_EXE_stet"))
            .arg(&file)
            .env_remove("STET_AGENT")
            .output()
            .unwrap();
        assert_eq!(out.status.code(), Some(1), "{name}");
        assert_eq!(
            String::from_utf8_lossy(&out.stderr),
            format!(
                "stet: org files are not read by stet {} (markdown only)\n",
                env!("CARGO_PKG_VERSION")
            ),
            "{name}"
        );
        assert!(out.stdout.is_empty(), "{name}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// `stet demo` takes no argument: anything after it is a wrong command line.
#[test]
fn demo_with_an_argument_prints_the_usage() {
    let out = Command::new(env!("CARGO_BIN_EXE_stet"))
        .args(["demo", "plan.md"])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(2));
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(err.starts_with("usage: stet FILE"), "{err}");
    assert!(err.contains("\n       stet demo\n"), "{err}");
    assert_eq!(err.lines().count(), 6, "{err}");
}

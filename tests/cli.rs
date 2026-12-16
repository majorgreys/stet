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

/// `install.sh` puts the binary an address gives into a folder, and says so.
/// It refuses any other system, so the test is for the one it serves.
#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
#[test]
fn install_sh_installs_what_it_downloads_and_leaves_nothing_on_a_failure() {
    let script = concat!(env!("CARGO_MANIFEST_DIR"), "/install.sh");
    let root = std::env::temp_dir().join(format!("stet-rs-install-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let run = |url: &str, bin: &std::path::Path| {
        Command::new("sh")
            .arg(script)
            .env("STET_URL", url)
            .env("STET_BIN", bin)
            .output()
            .unwrap()
    };

    let bin = root.join("good");
    let out = run(&format!("file://{}", env!("CARGO_BIN_EXE_stet")), &bin);
    let said = String::from_utf8_lossy(&out.stdout);
    assert_eq!(out.status.code(), Some(0), "{said}");
    let stet = bin.join("stet");
    let version = Command::new(&stet).arg("--version").output().unwrap();
    assert_eq!(
        String::from_utf8_lossy(&version.stdout),
        format!("stet {}\n", env!("CARGO_PKG_VERSION"))
    );
    assert!(
        said.contains(&format!(
            "stet {} installed at {}\n",
            env!("CARGO_PKG_VERSION"),
            stet.display()
        )),
        "{said}"
    );
    assert!(said.ends_with("stet demo\n"), "{said}");
    // the test's folder is not on the PATH, and the script says how to add it
    assert!(said.contains("is not on your PATH"), "{said}");
    assert_eq!(std::fs::read_dir(&bin).unwrap().count(), 1, "only stet");

    let bin = root.join("bad");
    let out = run("file:///nowhere/stet", &bin);
    assert_eq!(out.status.code(), Some(1));
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(
        err.contains("install.sh: could not download file:///nowhere/stet"),
        "{err}"
    );
    assert_eq!(std::fs::read_dir(&bin).unwrap().count(), 0, "nothing left");

    // a file that is no program
    let junk = root.join("junk");
    std::fs::write(&junk, "not a program").unwrap();
    let bin = root.join("junked");
    let out = run(&format!("file://{}", junk.display()), &bin);
    assert_eq!(out.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&out.stderr).contains("does not run"));
    assert_eq!(std::fs::read_dir(&bin).unwrap().count(), 0, "nothing left");
    let _ = std::fs::remove_dir_all(&root);
}

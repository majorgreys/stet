//! `NOTICES.txt` (what `stet --licenses` prints) is written from the dependency
//! graph, and checked against it here. After a change to the dependencies:
//!
//!     STET_UPDATE_NOTICES=1 cargo test --release --test notices -- --ignored
//!
//! It needs no network, but the crates of both Mac targets in cargo's registry
//! (`cargo fetch`).

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::Value;

/// The targets whose crates are listed: the Macs that Rex runs on. A binary
/// for either carries no crate that is not named. (They are fixed, so that
/// the text does not depend on the machine that writes it; a target added
/// here needs its crates fetched.)
const TARGETS: [&str; 2] = ["aarch64-apple-darwin", "x86_64-apple-darwin"];

/// What to do when the check fails.
const HINT: &str =
    "run cargo fetch, then STET_UPDATE_NOTICES=1 cargo test --release --test notices -- --ignored";

const RULE: &str =
    "================================================================================";

/// A file of a crate that states a licence or a notice.
const LICENCE_FILES: [&str; 7] = [
    "LICENSE",
    "LICENCE",
    "COPYING",
    "COPYRIGHT",
    "NOTICE",
    "UNLICENSE",
    "PATENTS",
];

/// The one crate that is vendored with stet's patches, from the repository's root.
const VENDORED: &str = "vendor/ratatui-image";

struct Crate {
    licence: String,
    dir: PathBuf,
}

/// Ignored in an everyday `cargo test`, because it needs the crates of both
/// Mac targets in cargo's registry (`cargo fetch`); the release build runs it:
///
///     cargo test --release --test notices -- --ignored
#[test]
#[ignore = "needs every crate fetched; the release build runs it"]
fn notices_are_current() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("NOTICES.txt");
    let wanted = notices();
    if std::env::var_os("STET_UPDATE_NOTICES").is_some() {
        std::fs::write(&path, &wanted).expect("NOTICES.txt is written");
        return;
    }
    let found = std::fs::read_to_string(&path).unwrap_or_default();
    if found != wanted {
        let line = found
            .lines()
            .zip(wanted.lines())
            .position(|(a, b)| a != b)
            .unwrap_or_else(|| found.lines().count().min(wanted.lines().count()));
        panic!("{HINT}: NOTICES.txt is stale (from line {})", line + 1);
    }
}

fn notices() -> String {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    let crates = crates(manifest);
    let read = |path: &Path| {
        let bytes = std::fs::read(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        // some crates ship CRLF files
        String::from_utf8_lossy(&bytes)
            .replace('\r', "")
            .trim_end()
            .to_string()
            + "\n"
    };
    let rule = |title: &str| format!("\n{RULE}\n{title}\n\n");

    let mut out = String::from("stet carries the software below. stet itself:\n\n");
    out += &read(&manifest.join("LICENSE"));

    out += &rule(
        "The Rust crates stet is built from, Typst among them (name version: licence).\n\
         A crate with no licence file is under the text of the licence it names, below.",
    );
    for ((name, version), krate) in &crates {
        out += &format!("{name} {version}: {}", krate.licence);
        if krate.dir == manifest.join(VENDORED) {
            out += &format!(" (vendored in stet's source, {VENDORED}, with patches)");
        }
        out += "\n";
    }

    // each distinct text once, whitespace aside, under the crates that ship it
    let mut texts: Vec<(String, Vec<String>)> = Vec::new();
    let mut seen: HashMap<String, usize> = HashMap::new();
    let mut fonts = None;
    for ((name, version), krate) in &crates {
        for file in licence_files(&krate.dir) {
            let text = read(&file);
            let label = file.strip_prefix(&krate.dir).expect("a file of the crate");
            if name == "typst-assets" && label == Path::new("NOTICE") {
                assert!(
                    fonts.is_none(),
                    "two versions of typst-assets: which fonts are compiled in?"
                );
                fonts = Some(text);
                continue;
            }
            let key = text.split_whitespace().collect::<Vec<_>>().join(" ");
            let at = *seen.entry(key).or_insert_with(|| {
                texts.push((text, Vec::new()));
                texts.len() - 1
            });
            texts[at]
                .1
                .push(format!("{name} {version} ({})", label.display()));
        }
    }

    out += &rule(
        "The fonts compiled in (Libertinus Serif, New Computer Modern, DejaVu Sans Mono)\n\
         and the other data of typst-assets: its NOTICE",
    );
    out += &fonts.expect("typst-assets ships a NOTICE");

    out += &rule("The fonts stet compiles in itself: Literata (fonts/literata)");
    out += &read(&manifest.join("fonts/literata/OFL.txt"));
    out += &rule("The fonts stet compiles in itself: ET Book (fonts/et-book)");
    out += &read(&manifest.join("fonts/et-book/LICENSE"));

    for (text, users) in &texts {
        out += &rule(&wrapped("The licence text of: ", users));
        out += text;
    }
    out
}

/// The crates linked into stet for any of `TARGETS`, by name and version: what
/// stet reaches through normal dependencies, in `cargo metadata` and in
/// `cargo tree` both. Dev- and build-dependencies are not linked in.
/// `cargo metadata` alone names too much: it resolves the features of the
/// whole workspace, dev-dependencies included, and so turns on optional
/// crates that stet's own build leaves out. A proc-macro crate is listed, because the code it writes is
/// compiled in, but what it is built from is not.
fn crates(manifest: &Path) -> BTreeMap<(String, String), Crate> {
    let mut crates = BTreeMap::new();
    for target in TARGETS {
        let meta = metadata(manifest, target);
        let linked = tree(manifest, target);
        let packages: HashMap<&str, &Value> = meta["packages"]
            .as_array()
            .expect("packages")
            .iter()
            .map(|p| (p["id"].as_str().expect("an id"), p))
            .collect();
        let nodes: HashMap<&str, &Value> = meta["resolve"]["nodes"]
            .as_array()
            .expect("nodes")
            .iter()
            .map(|n| (n["id"].as_str().expect("an id"), n))
            .collect();
        let root = meta["resolve"]["root"].as_str().expect("a root package");
        let mut seen = BTreeSet::new();
        let mut todo = vec![root];
        while let Some(id) = todo.pop() {
            if !seen.insert(id) {
                continue;
            }
            let package = packages[id];
            let name = package["name"].as_str().expect("a name");
            let version = package["version"].as_str().expect("a version");
            if !linked.contains(&(name.to_string(), version.to_string())) {
                continue;
            }
            let proc_macro = package["targets"]
                .as_array()
                .expect("targets")
                .iter()
                .any(|t| {
                    t["kind"]
                        .as_array()
                        .expect("kinds")
                        .iter()
                        .any(|k| k == "proc-macro")
                });
            if id != root {
                let dir = Path::new(package["manifest_path"].as_str().expect("a manifest"))
                    .parent()
                    .expect("a directory")
                    .to_path_buf();
                crates.insert(
                    (name.to_string(), version.to_string()),
                    Crate {
                        licence: package["license"]
                            .as_str()
                            .unwrap_or("see its source")
                            .to_string(),
                        dir,
                    },
                );
            }
            if proc_macro {
                continue;
            }
            for dep in nodes[id]["deps"].as_array().expect("deps") {
                let normal = dep["dep_kinds"]
                    .as_array()
                    .expect("kinds")
                    .iter()
                    .any(|k| k["kind"].is_null());
                if normal {
                    todo.push(dep["pkg"].as_str().expect("an id"));
                }
            }
        }
    }
    crates
}

fn metadata(manifest: &Path, target: &str) -> Value {
    let out = cargo(
        manifest,
        &[
            "metadata",
            "--format-version",
            "1",
            "--filter-platform",
            target,
        ],
    );
    serde_json::from_slice(&out).expect("cargo metadata is JSON")
}

/// The crates of stet's build for `target`, with the features stet's build
/// turns on, by name and version; the proc-macro crates and what they are
/// built from are among them.
fn tree(manifest: &Path, target: &str) -> BTreeSet<(String, String)> {
    let out = cargo(
        manifest,
        &[
            "tree", "-p", "stet", "-e", "normal", "--target", target, "--prefix", "none",
        ],
    );
    // a line is `name v1.2.3`, then perhaps a path, `(proc-macro)` or `(*)`
    String::from_utf8(out)
        .expect("cargo tree is text")
        .lines()
        .map(|line| {
            let mut words = line.split(' ');
            let name = words.next().expect("a name");
            let version = words.next().and_then(|v| v.strip_prefix('v'));
            (
                name.to_string(),
                version
                    .unwrap_or_else(|| panic!("no version: {line}"))
                    .to_string(),
            )
        })
        .collect()
}

/// The output of a cargo command on stet's manifest, offline and locked.
fn cargo(manifest: &Path, args: &[&str]) -> Vec<u8> {
    let cargo = std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into());
    let out = Command::new(cargo)
        .args(args)
        .args(["--offline", "--locked", "--manifest-path"])
        .arg(manifest.join("Cargo.toml"))
        .output()
        .expect("cargo runs");
    assert!(
        out.status.success(),
        "{HINT}: cargo {}: {}",
        args[0],
        String::from_utf8_lossy(&out.stderr)
    );
    out.stdout
}

/// The licence and notice files at the top of a crate, and those in a
/// directory there that is named like one, sorted.
fn licence_files(dir: &Path) -> Vec<PathBuf> {
    let named = |path: &Path| {
        let name = path
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .to_uppercase();
        LICENCE_FILES.iter().any(|start| name.starts_with(start))
    };
    let list = |dir: &Path| -> Vec<PathBuf> {
        let mut paths: Vec<PathBuf> = std::fs::read_dir(dir)
            .unwrap_or_else(|e| panic!("{}: {e}", dir.display()))
            .map(|entry| entry.expect("a directory entry").path())
            .collect();
        paths.sort();
        paths
    };
    let mut files = Vec::new();
    for path in list(dir).into_iter().filter(|p| named(p)) {
        if path.is_dir() {
            files.extend(list(&path).into_iter().filter(|p| p.is_file()));
        } else {
            files.push(path);
        }
    }
    files
}

/// `start` and `items`, comma-separated, in lines of 80 columns at most where
/// an item allows it.
fn wrapped(start: &str, items: &[String]) -> String {
    let mut out = String::from(start);
    let mut width = start.len();
    for (i, item) in items.iter().enumerate() {
        let item = if i + 1 < items.len() {
            format!("{item},")
        } else {
            item.clone()
        };
        if i > 0 && width + 1 + item.len() > 80 {
            out += "\n";
            width = 0;
        } else if i > 0 {
            out += " ";
            width += 1;
        }
        out += &item;
        width += item.len();
    }
    out
}

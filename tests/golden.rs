//! Holds stet to the fixtures in tests/golden/. They were dumped from the TypeScript stet
//! by tools/dump-golden.ts, which went with it (git history keeps both). A deliberate change to
//! the output rewrites them with `rewrite_goldens` below and is reviewed as a diff:
//! `STET_UPDATE_GOLDEN=1 cargo test --release --test golden -- --ignored rewrite_goldens`
use std::path::{Path, PathBuf};

use serde_json::Value;
use stet::doc::{self, Block};
use stet::style;
use stet::typeset::{Settings, Typesetter, px};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).to_path_buf()
}

fn golden(name: &str) -> Value {
    let file = root().join("tests/golden").join(format!("{name}.json"));
    serde_json::from_str(&std::fs::read_to_string(file).unwrap()).unwrap()
}

/// The blocks of `input` as the golden has them: figures are tested apart from the text,
/// and removed after parsing, so that footnotes keep the numbers of their first use.
fn blocks(input: &str) -> Vec<Block> {
    let file = root().join(input);
    let src = std::fs::read_to_string(&file).unwrap();
    let mut blocks = doc::parse(&src, file.parent().unwrap());
    blocks.retain(|b| !matches!(b, Block::Figure { .. }));
    blocks
}

// Allowed differences between marked and pulldown-cmark: none.
fn blocks_match(input: &str, name: &str) {
    let got = serde_json::to_value(blocks(input)).unwrap();
    let want = golden(name)["blocks"].clone();
    let (got, want) = (got.as_array().unwrap(), want.as_array().unwrap());
    for (ix, (g, w)) in got.iter().zip(want).enumerate() {
        assert_eq!(g, w, "{name}: block {ix} differs\n got: {g}\nwant: {w}");
    }
    assert_eq!(got.len(), want.len(), "{name}: number of blocks");
}

#[test]
fn blocks_match_plan() {
    blocks_match("sample/plan.md", "plan");
}

#[test]
fn blocks_match_sample() {
    blocks_match("sample/sample.md", "sample");
}

#[test]
fn blocks_match_golden_1() {
    blocks_match("tests/fixtures/golden-1.md", "golden-1");
}

#[test]
fn blocks_match_golden_2() {
    blocks_match("tests/fixtures/golden-2.md", "golden-2");
}

#[test]
fn blocks_round_trip() {
    let blocks = blocks("tests/fixtures/golden-1.md");
    let back: Vec<Block> = serde_json::from_value(golden("golden-1")["blocks"].clone()).unwrap();
    assert_eq!(blocks, back);
}

// ---- typeset.rs against typst-source.ts ----

/// The settings the fixtures were dumped with (by the TypeScript stet's dump-golden.ts). The TypeScript's
/// pane height has no part in a page's source; `split_h` stands in for it here.
fn settings() -> Settings {
    Settings {
        w: 800,
        split_h: 600,
        scale: 2.0,
        dark: false,
        compact: false,
        justify: false,
        size: 18.0,
        embolden: 0.3,
        margin: true,
    }
}

fn pages_match(name: &str) {
    let g = golden(name);
    assert_eq!(
        g["settings"]["w"], 800,
        "{name}: dumped with other settings"
    );
    let blocks: Vec<Block> = serde_json::from_value(g["blocks"].clone()).unwrap();
    let t = Typesetter::new(settings(), style::builtin("tufte").unwrap());
    let rows = t.rows(&blocks);

    // `wide` is a boolean in the fixture (the dump wrote `!!r.wide`).
    let want = g["rows"].as_array().unwrap();
    for (r, w) in rows.iter().zip(want) {
        let got = serde_json::json!({ "ix": r.ix, "wide": r.wide });
        assert_eq!(&got, w, "{name}: row {}", r.ix);
    }
    assert_eq!(rows.len(), want.len(), "{name}: number of rows");

    assert_eq!(
        t.preamble("/theme.tmTheme"),
        g["preamble"].as_str().unwrap(),
        "{name}: preamble"
    );

    let pages = g["pages"].as_array().unwrap();
    assert_eq!(rows.len(), pages.len(), "{name}: number of pages");
    for (r, p) in rows.iter().zip(pages) {
        assert_eq!(p["ix"], r.ix, "{name}: page order");
        let (got, want) = (t.page(r), p["typ"].as_str().unwrap());
        assert_eq!(got, want, "{name}: page {} differs", r.ix);
    }
}

#[test]
fn pages_match_plan() {
    pages_match("plan");
}

#[test]
fn pages_match_sample() {
    pages_match("sample");
}

#[test]
fn pages_match_golden_1() {
    pages_match("golden-1");
}

#[test]
fn pages_match_golden_2() {
    pages_match("golden-2");
}

#[derive(serde::Serialize)]
struct RowOut {
    ix: usize,
    wide: bool,
}

#[derive(serde::Serialize)]
struct PageOut {
    ix: usize,
    typ: String,
}

/// `value` as pretty JSON, indented two spaces and nested one level (the fixtures' own layout).
fn nested(value: &impl serde::Serialize) -> String {
    serde_json::to_string_pretty(value)
        .unwrap()
        .replace('\n', "\n  ")
}

/// Rewrites `rows`, `preamble` and `pages` of every fixture from the current code. `settings`
/// and `blocks` stay as they are, byte for byte. Does nothing unless STET_UPDATE_GOLDEN=1.
#[test]
#[ignore]
fn rewrite_goldens() {
    if std::env::var("STET_UPDATE_GOLDEN").as_deref() != Ok("1") {
        return;
    }
    for name in ["plan", "sample", "golden-1", "golden-2"] {
        let file = root().join("tests/golden").join(format!("{name}.json"));
        let text = std::fs::read_to_string(&file).unwrap();
        let cut = text
            .find("\n  \"rows\": ")
            .unwrap_or_else(|| panic!("{name}: no top-level rows"));
        let blocks: Vec<Block> =
            serde_json::from_value(serde_json::from_str::<Value>(&text).unwrap()["blocks"].clone())
                .unwrap();
        let t = Typesetter::new(settings(), style::builtin("tufte").unwrap());
        let rows = t.rows(&blocks);
        let out_rows: Vec<RowOut> = rows
            .iter()
            .map(|r| RowOut {
                ix: r.ix,
                wide: r.wide,
            })
            .collect();
        let out_pages: Vec<PageOut> = rows
            .iter()
            .map(|r| PageOut {
                ix: r.ix,
                typ: t.page(r),
            })
            .collect();
        let preamble = serde_json::to_string(&t.preamble("/theme.tmTheme")).unwrap();
        let tail = format!(
            "\n  \"rows\": {},\n  \"preamble\": {},\n  \"pages\": {}\n}}\n",
            nested(&out_rows),
            preamble,
            nested(&out_pages),
        );
        std::fs::write(&file, format!("{}{}", &text[..cut], tail)).unwrap();
    }
}

// Each value is what `${+(n * 0.75).toFixed(4)}pt` gives under bun.
#[test]
fn px_matches_js() {
    assert_eq!(px(0.1), "0.075pt");
    assert_eq!(px(1.0), "0.75pt");
    assert_eq!(px(13.3333), "10pt");
    assert_eq!(px(13.33325), "9.9999pt");
    assert_eq!(px(-0.0), "0pt");
    assert_eq!(px(2.00005), "1.5pt");
    // exact halves at the 4th decimal go away from zero
    assert_eq!(px(1.0 / 24.0), "0.0313pt");
    assert_eq!(px(-1.0 / 24.0), "-0.0313pt");
}

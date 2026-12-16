//! Holds the look of the pages to what it was before styles. tests/before-styles/ has the
//! Typst source of seven documents as the code wrote it then: the four fixtures of
//! tests/golden/, and tests/fixtures/kinds.md, which has every kind of block, light, dark,
//! and compact (justified, at another size and width, with no outline). Each frozen file
//! has all a job needs, so the reference does not follow later code. Here both are
//! rendered, the frozen source and what the code writes now in the style `tufte`, and
//! compared pixel by pixel.
use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc;
use std::time::Duration;

use image::RgbaImage;
use serde::Deserialize;
use stet::doc::{self, Block, Todo};
use stet::msg::Msg;
use stet::render::{Job, Rendered, Renderer};
use stet::style::{self, Style};
use stet::typeset::{Settings, Typesetter};

/// The most one channel of one pixel may differ. The smallest difference that matters is a
/// missing surface, 11 to 16 from the page; the same Typst and the same arithmetic give 0.
/// Never above 4. It stayed 0 when the drawing moved into styles/house.typ: tufte's pages
/// are the frozen ones to the pixel, since house.typ does the arithmetic the Rust code did,
/// in the same order and with the same rounding.
const TOLERANCE: u8 = 0;
// `<= 4` written so that clippy takes it while the tolerance is 0 (absurd_extreme_comparisons)
const _: () = assert!(TOLERANCE < 5);

/// Where the frozen preambles look for the syntax theme: memory only.
const THEME: &str = "/theme.tmTheme";

/// The documents that are frozen.
const NAMES: [&str; 7] = [
    "plan",
    "sample",
    "golden-1",
    "golden-2",
    "kinds",
    "kinds-dark",
    "kinds-compact",
];

/// The part of `Settings` a page's look depends on.
#[derive(Clone, Copy, Deserialize)]
struct Look {
    w: u32,
    scale: f64,
    dark: bool,
    compact: bool,
    justify: bool,
    size: f64,
    embolden: f64,
}

/// A file of tests/before-styles/: the source of a document's pages and all they load.
#[derive(Deserialize)]
struct Frozen {
    settings: Look,
    preamble: String,
    /// the syntax theme, served as `THEME`
    theme: String,
    /// the pictures `Typesetter::prepare` made, by path: all SVG text
    files: BTreeMap<String, String>,
    pages: Vec<String>,
}

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).to_path_buf()
}

fn frozen(name: &str) -> Frozen {
    let file = root().join(format!("tests/before-styles/{name}.json"));
    serde_json::from_str(&fs::read_to_string(file).unwrap()).unwrap()
}

/// Typesets `pages` and reads their images back. Never cut, and no system fonts, so that
/// the pages are the same on every machine.
fn render(
    scale: f64,
    preamble: String,
    files: HashMap<String, Vec<u8>>,
    sealed: Option<String>,
    pages: &[String],
) -> Vec<RgbaImage> {
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    let dir = std::env::temp_dir().join(format!(
        "stet-pixels-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    let (tx, rx) = mpsc::channel();
    let renderer = Renderer::spawn(tx);
    renderer.submit(Job {
        generation: 1,
        dir: dir.clone(),
        scale,
        split_h: 0,
        preamble,
        files,
        sealed,
        system_fonts: false,
        fonts: None,
        pages: pages
            .iter()
            .enumerate()
            .map(|(ix, p)| (format!("p{ix}"), p.clone()))
            .collect(),
    });
    let mut out = Vec::new();
    loop {
        let msg = rx
            .recv_timeout(Duration::from_secs(300))
            .expect("the render thread answers");
        match msg {
            Msg::Rendered(Rendered::Page { key, pieces, .. }) => {
                assert_eq!(key, format!("p{}", out.len()), "pages come in order");
                assert_eq!(pieces.len(), 1, "{key} was cut");
                out.push(image::open(&pieces[0].0).unwrap().to_rgba8());
            }
            Msg::Rendered(Rendered::Error { key, message, .. }) => {
                panic!("page {key:?} failed: {message}")
            }
            Msg::Rendered(Rendered::Done { .. }) => break,
            other => panic!("only the render thread sends here: {other:?}"),
        }
    }
    fs::remove_dir_all(dir).unwrap();
    assert_eq!(out.len(), pages.len(), "every page has an image");
    out
}

fn render_frozen(f: Frozen) -> Vec<RgbaImage> {
    let mut files: HashMap<String, Vec<u8>> = f
        .files
        .into_iter()
        .map(|(path, text)| (path, text.into_bytes()))
        .collect();
    files.insert(THEME.to_string(), f.theme.into_bytes());
    render(f.settings.scale, f.preamble, files, None, &f.pages)
}

/// The frozen pages of `name`, rendered.
fn before(name: &str) -> Vec<RgbaImage> {
    render_frozen(frozen(name))
}

/// `before`, with `extra` appended to the frozen preamble.
fn before_with(name: &str, extra: &str) -> Vec<RgbaImage> {
    let mut f = frozen(name);
    f.preamble.push_str(extra);
    render_frozen(f)
}

/// `before`, with `from` replaced by `to` in every page and in the preamble.
fn before_replacing(name: &str, from: &str, to: &str) -> Vec<RgbaImage> {
    let mut f = frozen(name);
    f.preamble = f.preamble.replace(from, to);
    for page in &mut f.pages {
        *page = page.replace(from, to);
    }
    render_frozen(f)
}

/// Markdown has no way to write the state of a heading (`doc::parse` leaves `todo` empty),
/// but the typesetter draws one, and the frozen pages of `kinds` hold that drawing. So a
/// heading of kinds.md whose text starts with `TODO ` or `DONE ` gets that state here, and
/// loses the word. The frozen pages were made through this function; later tasks keep it,
/// and keep `now` calling it.
fn with_states(mut blocks: Vec<Block>) -> Vec<Block> {
    for b in &mut blocks {
        let Block::Heading { text, todo, .. } = b else {
            continue;
        };
        for (word, state) in [("TODO ", Todo::Todo), ("DONE ", Todo::Done)] {
            if let Some(rest) = text.strip_prefix(word) {
                (*text, *todo) = (rest.to_string(), Some(state));
            }
        }
    }
    blocks
}

/// The blocks of a frozen document, as they were when it was frozen: a fixture's from
/// tests/golden/ (which has no figures), those of `kinds` and `kinds-dark` from kinds.md.
fn blocks(name: &str) -> Vec<Block> {
    if name.starts_with("kinds") {
        let file = root().join("tests/fixtures/kinds.md");
        let src = fs::read_to_string(&file).unwrap();
        return with_states(doc::parse(&src, file.parent().unwrap()));
    }
    let file = root().join(format!("tests/golden/{name}.json"));
    let golden: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(file).unwrap()).unwrap();
    serde_json::from_value(golden["blocks"].clone()).unwrap()
}

/// `blocks` at `look`, typeset by the code as it is now, in `style`.
fn render_in(style: Arc<Style>, look: Look, blocks: &[Block]) -> Vec<RgbaImage> {
    let t = Typesetter::new(
        Settings {
            w: look.w,
            split_h: 0,
            scale: look.scale,
            dark: look.dark,
            compact: look.compact,
            justify: look.justify,
            size: look.size,
            embolden: look.embolden,
            margin: true,
        },
        style,
    );
    let mut rows = t.rows(blocks);
    let mut files = t.prepare(&mut rows);
    files.extend(t.style().files.clone());
    files.insert(THEME.to_string(), t.tm_theme().into_bytes());
    let pages: Vec<String> = rows.iter().map(|r| t.page(r)).collect();
    render(
        look.scale,
        t.preamble(THEME),
        files,
        Some(t.style().dir()),
        &pages,
    )
}

/// The same blocks at the same settings as `before(name)`, through the code as it is now,
/// in tufte: the style that is to look as stet did.
fn now(name: &str) -> Vec<RgbaImage> {
    let style = style::builtin("tufte").unwrap();
    render_in(style, frozen(name).settings, &blocks(name))
}

/// The rows of `markdown` at the fixtures' settings, in a style of the text `src` that
/// is beside the built-ins as `NAME.typ`.
fn render_with(name: &str, src: &str, markdown: &str) -> Vec<RgbaImage> {
    let entry = format!("{}/{name}.typ", style::BUILTIN_DIR);
    let style = Arc::new(Style::load(name, &entry, Some(src), None).unwrap());
    let blocks = doc::parse(markdown, &root());
    render_in(style, frozen("plan").settings, &blocks)
}

/// The blocks of the frozen `name`, at its settings, under the built-in `style`.
fn render_builtin(style: &str, name: &str) -> Vec<RgbaImage> {
    let style = style::builtin(style).unwrap();
    render_in(style, frozen(name).settings, &blocks(name))
}

/// The rows of `markdown` at the fixtures' settings, under the built-in `style`.
fn render_builtin_doc(style: &str, markdown: &str) -> Vec<RgbaImage> {
    let style = style::builtin(style).unwrap();
    let blocks = doc::parse(markdown, &root());
    render_in(style, frozen("plan").settings, &blocks)
}

/// Is some pixel of `img` exactly `rgb`?
fn has(img: &RgbaImage, rgb: [u8; 3]) -> bool {
    img.pixels().any(|p| p.0[..3] == rgb)
}

/// Is some pixel of `img` within `by` of `rgb` in every channel?
fn near(img: &RgbaImage, rgb: [u8; 3], by: u8) -> bool {
    img.pixels()
        .any(|p| (0..3).all(|c| p.0[c].abs_diff(rgb[c]) <= by))
}

/// Are the two images the same: of one size, and no channel of a pixel further apart than
/// `TOLERANCE`? If not, says where they first differ, by how much at most, and in how many
/// pixels.
fn same(a: &RgbaImage, b: &RgbaImage) -> Result<(), String> {
    if a.dimensions() != b.dimensions() {
        return Err(format!(
            "sizes differ: {:?} and {:?}",
            a.dimensions(),
            b.dimensions()
        ));
    }
    let (mut first, mut largest, mut count) = (None, 0u8, 0usize);
    for ((x, y, p), q) in a.enumerate_pixels().zip(b.pixels()) {
        let d = (0..4).map(|c| p.0[c].abs_diff(q.0[c])).max().unwrap_or(0);
        if d > TOLERANCE {
            first.get_or_insert((x, y, p.0, q.0));
            largest = largest.max(d);
            count += 1;
        }
    }
    match first {
        None => Ok(()),
        Some((x, y, p, q)) => Err(format!(
            "{count} pixels differ by more than {TOLERANCE}, the first at ({x}, {y}): {p:?} and {q:?}; the largest difference is {largest}"
        )),
    }
}

#[test]
fn the_pages_are_as_before_styles() {
    for name in NAMES {
        let (b, n) = (before(name), now(name));
        assert_eq!(b.len(), n.len(), "{name}: pages");
        for (ix, (b, n)) in b.iter().zip(&n).enumerate() {
            same(b, n).unwrap_or_else(|e| panic!("{name}: page {ix}: {e}"));
        }
    }
}

/// The tolerance is tight enough to see one physical pixel.
#[test]
fn a_one_pixel_shift_fails() {
    // 0.375pt is one physical pixel at scale 2; `move` changes no page's size
    let shifted = before_with("plan", "\n#show par: it => move(dy: 0.375pt, it)");
    let plain = before("plan");
    let failed = plain
        .iter()
        .zip(&shifted)
        .filter(|(a, b)| same(a, b).is_err())
        .count();
    assert!(
        failed * 2 > plain.len(),
        "{failed} of {} pages saw the shift",
        plain.len()
    );
    assert!(
        plain
            .iter()
            .zip(&shifted)
            .all(|(a, b)| a.dimensions() == b.dimensions())
    );
}

/// A lost surface (code, a quote, inline code) and a lost table rule are seen.
#[test]
fn a_lost_fill_fails() {
    for (name, fill, page) in [
        ("kinds", "#f3f2e8", "#fffff8"),
        ("kinds", "#e4e2d8", "#fffff8"),
        ("kinds-dark", "#222220", "#151515"),
        ("kinds-dark", "#333331", "#151515"),
    ] {
        let (plain, lost) = (before(name), before_replacing(name, fill, page));
        assert!(
            plain.iter().zip(&lost).any(|(a, b)| same(a, b).is_err()),
            "{name}: {fill} was not missed"
        );
    }
}

/// A redefined value reaches the functions a style inherits, and a redefined function for
/// a kind of text is used wherever that kind is drawn.
#[test]
fn a_redefinition_reaches_what_it_inherits() {
    const SRC: &str = r##"#import "house.typ": *
#let colours = (light: (text: "#ff0000"))
#let paragraph(ctx, align: none, body) = rect(width: 100%, height: 30pt, fill: rgb("#0000ff"))
"##;
    let pages = render_with(
        "t",
        SRC,
        "# T\n\nabs\n\n## H\n\n- item\n\n> quoted\n\n| a |\n|---|\n| b |\n",
    );
    assert!(
        has(&pages[0], [255, 0, 0]) && has(&pages[2], [255, 0, 0]),
        "title and heading in the new text colour"
    );
    for ix in [1, 3, 4, 5] {
        assert!(
            has(&pages[ix], [0, 0, 255]),
            "page {ix} draws the new paragraph"
        );
    }
    assert_eq!(
        pages[2].get_pixel(0, 0).0[..3],
        [0xfb, 0xf7, 0xf0],
        "the page colour is still house's"
    );
}

/// The title of `src`'s style, alone.
fn title_in(src: &str) -> RgbaImage {
    render_with("t", src, "# A Title\n").remove(0)
}

/// A family that house has no metrics for is measured by Typst, and sets in the same line.
#[test]
fn an_unmeasured_face_keeps_the_rhythm() {
    let house = title_in("#import \"house.typ\": *\n");
    let other =
        title_in("#import \"house.typ\": *\n#let fonts = (heading: \"New Computer Modern\")\n");
    assert_eq!(house.dimensions(), other.dimensions());
    assert!(
        same(&house, &other).is_err(),
        "the title is in another face"
    );
}

/// A value of the wrong type is said plainly, not as a line of house.typ: the style is
/// broken when it is loaded.
#[test]
#[should_panic(expected = "fonts.heading must be a string or an array of strings")]
fn a_bad_value_is_named() {
    title_in("#import \"house.typ\": *\n#let fonts = (heading: 3)\n");
}

/// The default style is tufte's typography in the Modus Tinted colours.
#[test]
fn house_is_tufte_in_other_colours() {
    let (h, t) = (
        render_builtin("house", "kinds"),
        render_builtin("tufte", "kinds"),
    );
    assert_eq!(h.len(), t.len());
    assert!(
        h.iter()
            .zip(&t)
            .all(|(h, t)| h.dimensions() == t.dimensions())
    );
    assert_eq!(h[0].get_pixel(0, 0).0[..3], [0xfb, 0xf7, 0xf0]);
    assert!(has(&h[0], [0, 0, 0])); // the title in Modus's text colour
    // code is on the surface, in the style's colours: a keyword's is there
    assert!(h.iter().any(|p| has(p, [0xef, 0xe9, 0xdd])));
    // (a stroke of code is too thin for a pixel that is all ink)
    let keyword = |pages: &[RgbaImage]| pages.iter().any(|p| near(p, [0x00, 0x31, 0xa9], 24));
    assert!(keyword(&h) && !keyword(&t), "a keyword");
    // dark: the page and the surface
    let dark = render_builtin("house", "kinds-dark");
    assert_eq!(dark[0].get_pixel(0, 0).0[..3], [0x0d, 0x0e, 0x1c]);
    assert!(dark.iter().any(|p| has(p, [0x1d, 0x22, 0x35])));
}

/// A job compiles the files as they were when the style was loaded: both are spoilt on
/// disk afterwards, and the pages are still drawn, in the style's colour.
#[test]
fn a_style_is_drawn_from_what_was_loaded() {
    let dir = std::env::temp_dir().join(format!("stet-pixels-style-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    let (entry, lib) = (dir.join("mine.typ"), dir.join("lib.typ"));
    fs::write(&lib, "#let ink = \"#ff0000\"\n").unwrap();
    fs::write(
        &entry,
        "#import \"house.typ\": *\n#import \"lib.typ\": ink\n#let colours = (light: (text: ink))\n",
    )
    .unwrap();
    let style = Arc::new(Style::load("mine", entry.to_str().unwrap(), None, None).unwrap());
    for file in [&entry, &lib] {
        fs::write(file, "#let x = (\n").unwrap();
    }
    // `render` fails on a page that is an error
    let pages = render_in(
        style,
        frozen("plan").settings,
        &doc::parse("## H\n\ntext\n", &root()),
    );
    assert_eq!(pages.len(), 2);
    assert!(has(&pages[0], [255, 0, 0]));
    fs::remove_dir_all(dir).unwrap();
}

/// Where a function of house's draws through another kind, it draws through the style's:
/// a redefined `figure` is the one a diagram is drawn by, and a redefined `task-list` the
/// one a list with no tasks is drawn by.
#[test]
fn a_redefinition_reaches_the_kinds_drawn_through_it() {
    const BLUE: &str = r##"rect(width: 100%, height: 30pt, fill: rgb("#0000ff"))"##;
    let head = "#import \"house.typ\": *\n";
    let figure = format!("{head}#let figure(ctx, number: (), caption: none, body) = {BLUE}\n");
    let diagram = "```mermaid\nflowchart LR\n  A[One] --> B[Two]\n```\n";
    assert!(!has(&render_with("t", head, diagram)[0], [0, 0, 255]));
    assert!(has(&render_with("t", &figure, diagram)[0], [0, 0, 255]));

    let tasks = format!("{head}#let task-list(ctx, ordered: false, start: 1, items) = {BLUE}\n");
    for list in ["- plain\n- items\n", "- [x] done\n- plain\n"] {
        assert!(!has(&render_with("t", head, list)[0], [0, 0, 255]));
        assert!(
            has(&render_with("t", &tasks, list)[0], [0, 0, 255]),
            "{list:?}"
        );
    }
}

/// Sans headings and a rule under the title change those and nothing else.
#[test]
fn a_style_of_a_few_lines_changes_only_what_it_names() {
    let src = "#import \"house.typ\": *\n#import \"house.typ\" as house\n\
               #let fonts = (heading: \"DejaVu Sans Mono\")\n\
               #let title(ctx, body) = { house.title(ctx, body); std.line(length: 100%, stroke: 1pt + rgb(\"#ff0000\")) }\n";
    let doc = "# T\n\nabs\n\n## H\n\ntext\n";
    let (mine, house) = (
        render_with("mine", src, doc),
        render_with("plain", "#import \"house.typ\": *\n", doc),
    );
    assert!(
        has(&mine[0], [255, 0, 0]) && !has(&house[0], [255, 0, 0]),
        "the rule under the title"
    );
    assert!(same(&mine[2], &house[2]).is_err(), "the heading's face");
    for ix in [1, 3] {
        same(&mine[ix], &house[ix]).unwrap();
    }
}

/// New Computer Modern is embedded and has no entry in `metrics`: Typst measures it,
/// and its lines are as far apart as house's.
#[test]
fn a_face_without_constants_sets_on_the_same_rhythm() {
    let src = "#import \"house.typ\": *\n#let fonts = (body: \"New Computer Modern\")\n";
    // hard breaks, so both faces set the same number of lines
    let doc = "one line\n\nthree lines\\\nso that the leading\\\ncounts as well\n";
    let (ncm, house) = (
        render_with("ncm", src, doc),
        render_builtin_doc("house", doc),
    );
    assert_eq!((ncm.len(), house.len()), (2, 2));
    for (a, b) in ncm.iter().zip(&house) {
        assert!(
            a.height().abs_diff(b.height()) <= 2,
            "{} against {}",
            a.height(),
            b.height()
        );
        assert!(same(a, b).is_err(), "the face did not change");
    }
}

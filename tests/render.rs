//! The render thread: jobs in, PNGs on disk and `Msg::Rendered` out.
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver};
use std::time::Duration;

use stet::doc::{self, Block};
use stet::msg::Msg;
use stet::render::{Job, Rendered, Renderer, cached};
use stet::style::{self, Style};
use stet::typeset::{RowData, Settings, Typesetter};

/// Where the syntax theme is served from: memory only, nothing on disk has this path.
const THEME: &str = "/stet-render/syntax.tmTheme";

/// A fresh output directory for one test.
fn dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("stet-rs-render-{}-{name}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn settings(split_h: u32) -> Settings {
    Settings {
        w: 800,
        split_h,
        scale: 2.0,
        dark: false,
        compact: false,
        justify: false,
        size: 18.0,
        embolden: 0.3,
        margin: true,
    }
}

/// The typesetter of these tests: in house, whose colours they look for.
fn typesetter(split_h: u32) -> Typesetter {
    Typesetter::new(settings(split_h), style::builtin("house").unwrap())
}

/// The files every job of `t` carries: its style's, and the syntax theme.
fn files_of(t: &Typesetter) -> HashMap<String, Vec<u8>> {
    let mut files = t.style().files.clone();
    files.insert(THEME.to_string(), t.tm_theme().into_bytes());
    files
}

/// A job for the rows of `markdown`, set as the UI will set them.
fn job_of(markdown: &str, split_h: u32, dir: &Path) -> Job {
    let t = typesetter(split_h);
    let rows = t.rows(&doc::parse(markdown, Path::new("/")));
    Job {
        generation: 1,
        dir: dir.to_path_buf(),
        scale: 2.0,
        split_h,
        preamble: t.preamble(THEME),
        files: files_of(&t),
        sealed: Some(t.style().dir()),
        system_fonts: false,
        fonts: None,
        pages: rows.iter().map(|r| (t.key(r), t.page(r))).collect(),
    }
}

/// A job of plain Typst pages.
fn job_raw(pages: &[(&str, &str)], dir: &Path) -> Job {
    Job {
        generation: 1,
        dir: dir.to_path_buf(),
        scale: 2.0,
        split_h: 100_000,
        preamble: "#set page(margin: 0pt)".into(),
        files: HashMap::new(),
        sealed: None,
        system_fonts: false,
        fonts: None,
        pages: pages
            .iter()
            .map(|(k, t)| (k.to_string(), t.to_string()))
            .collect(),
    }
}

/// Everything rendered up to and including the `Done` of `generation`.
fn until_done(rx: &Receiver<Msg>, generation: u64) -> Vec<Rendered> {
    let mut out = Vec::new();
    loop {
        let msg = rx
            .recv_timeout(Duration::from_secs(120))
            .expect("the render thread answers");
        let Msg::Rendered(r) = msg else {
            panic!("only the render thread sends here")
        };
        let done = matches!(&r, Rendered::Done { generation: g, .. } if *g == generation);
        out.push(r);
        if done {
            return out;
        }
    }
}

fn run(job: Job) -> Vec<Rendered> {
    let (tx, rx) = mpsc::channel();
    let renderer = Renderer::spawn(tx);
    let generation = job.generation;
    renderer.submit(job);
    until_done(&rx, generation)
}

fn png_size(path: &Path) -> (u32, u32) {
    let (w, h) = image::image_dimensions(path).unwrap();
    (w, h)
}

#[test]
fn renders_one_page() {
    let dir = dir("one");
    let got = run(job_of("A single paragraph of text.\n", 4000, &dir));
    assert_eq!(got.len(), 2, "{got:?}");
    let Rendered::Page {
        generation,
        key,
        w,
        h,
        pieces,
    } = &got[0]
    else {
        panic!("no page: {got:?}")
    };
    assert_eq!((*generation, *w), (1, 1600));
    assert_eq!(pieces.len(), 1);
    assert_eq!(pieces[0].0, dir.join(format!("{key}-0.png")));
    assert!(pieces[0].0.is_file());
    assert_eq!(pieces[0].1, *h);
    assert_eq!(png_size(&pieces[0].0), (1600, *h));
    assert!(matches!(&got[1], Rendered::Done { generation: 1, ms } if *ms > 0.0));
    // and the cache reads the same pieces back
    assert_eq!(cached(&dir, key).as_ref(), Some(pieces));
    assert_eq!(cached(&dir, "tnothere"), None);
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn bad_page_is_error_others_render() {
    let dir = dir("bad");
    let got = run(job_raw(
        &[
            ("bad", "#page(width: 100pt, height: 30pt)[#missing()]"),
            ("good", "#page(width: 100pt, height: 30pt)[fine]"),
        ],
        &dir,
    ));
    assert_eq!(got.len(), 3, "{got:?}");
    assert!(
        matches!(&got[0], Rendered::Error { generation: 1, key: Some(k), message }
            if k == "bad" && message.contains("missing")),
        "{got:?}"
    );
    assert!(matches!(&got[1], Rendered::Page { key, .. } if key == "good"));
    assert!(matches!(&got[2], Rendered::Done { .. }));
    assert!(dir.join("good-0.png").is_file());
    assert!(!dir.join("bad-0.png").exists());
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn tall_page_is_split() {
    let dir = dir("tall");
    // one code block of 200 lines: one row, far taller than 600 px
    let code: String = (0..200).map(|i| format!("line {i}\n")).collect();
    let got = run(job_of(&format!("```\n{code}```\n"), 600, &dir));
    let Rendered::Page {
        key, w, h, pieces, ..
    } = &got[0]
    else {
        panic!("no page: {got:?}")
    };
    assert!(pieces.len() > 1, "{pieces:?}");
    assert_eq!(pieces.iter().map(|p| p.1).sum::<u32>(), *h);
    for (n, (path, piece_h)) in pieces.iter().enumerate() {
        // every piece is exactly `split_h` tall; the last has what is left
        if n + 1 < pieces.len() {
            assert_eq!(*piece_h, 600);
        }
        assert!(*piece_h <= 600);
        assert_eq!(path, &dir.join(format!("{key}-{n}.png")));
        assert_eq!(png_size(path), (*w, *piece_h));
    }
    assert_eq!(cached(&dir, key).as_ref(), Some(pieces));
    fs::remove_dir_all(dir).unwrap();
}

/// A job of 40 pages: two requests, of 12 and 28.
fn forty(dir: &Path) -> Job {
    let pages: Vec<(String, String)> = (0..40)
        .map(|i| {
            (
                format!("p{i}"),
                format!("#page(width: 600pt, height: 400pt)[page {i} #lorem(200)]"),
            )
        })
        .collect();
    let pages: Vec<(&str, &str)> = pages.iter().map(|(k, t)| (&**k, &**t)).collect();
    job_raw(&pages, dir)
}

/// The pages of `forty` that are on disk.
fn written(dir: &Path) -> usize {
    fs::read_dir(dir)
        .unwrap()
        .filter_map(|e| e.ok())
        .filter(|e| {
            let name = e.file_name().to_string_lossy().into_owned();
            name.starts_with('p') && name.ends_with(".png")
        })
        .count()
}

#[test]
fn cancel_skips_work() {
    let dir = dir("cancel");
    let (tx, rx) = mpsc::channel();
    let renderer = Renderer::spawn(tx);
    renderer.submit(forty(&dir));
    renderer.cancel_before(2);
    // a job of the generation that is still wanted goes through, after the cancelled one
    let mut next = job_raw(&[("kept", "#page(width: 100pt, height: 30pt)[kept]")], &dir);
    next.generation = 2;
    renderer.submit(next);
    let got = until_done(&rx, 2);

    let dones = |g: u64| {
        got.iter()
            .filter(|r| matches!(r, Rendered::Done { generation, .. } if *generation == g))
            .count()
    };
    assert_eq!((dones(1), dones(2)), (1, 1), "one Done per job: {got:?}");
    let written = written(&dir);
    assert!(written < 40, "{written} pages were written");
    // what was reported is what was written
    let reported = got
        .iter()
        .filter(|r| matches!(r, Rendered::Page { generation: 1, .. }))
        .count();
    assert_eq!(reported, written);
    assert!(dir.join("kept-0.png").is_file());
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn cancel_stops_a_running_job() {
    let dir = dir("cancel-running");
    let (tx, rx) = mpsc::channel();
    let renderer = Renderer::spawn(tx);
    renderer.submit(forty(&dir));
    // the first page is out: the head is being rasterised, the rest is not typeset yet
    let first = rx.recv_timeout(Duration::from_secs(120)).unwrap();
    assert!(matches!(
        first,
        Msg::Rendered(Rendered::Page { generation: 1, .. })
    ));
    renderer.cancel_before(2);
    let got = until_done(&rx, 1);
    let written = written(&dir);
    assert!((1..=12).contains(&written), "{written} pages were written");
    // the first page was taken above; the rest of the reported pages, then Done
    assert_eq!(got.len(), written, "{got:?}");
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn head_of_a_long_job_comes_first() {
    let dir = dir("head");
    let got = run(forty(&dir));
    let keys: Vec<&str> = got
        .iter()
        .filter_map(|r| match r {
            Rendered::Page { key, .. } => Some(&**key),
            _ => None,
        })
        .collect();
    let want: Vec<String> = (0..40).map(|i| format!("p{i}")).collect();
    assert_eq!(keys, want);
    assert_eq!(got.len(), 41, "40 pages and one Done");
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn files_as_bytes() {
    let dir = dir("files");
    let svg = br##"<svg xmlns="http://www.w3.org/2000/svg" width="40" height="20"><rect width="40" height="20" fill="#c00"/></svg>"##;
    let mut job = job_raw(
        &[(
            "fig",
            "#page(width: 60pt, height: auto)[#image(\"/a.svg\", width: 60pt)]",
        )],
        &dir,
    );
    job.files.insert("/a.svg".into(), svg.to_vec());
    let got = run(job);
    let Rendered::Page { w, h, pieces, .. } = &got[0] else {
        panic!("no page: {got:?}")
    };
    // 60 pt wide at 2 px per 0.75 pt, and half as tall
    assert_eq!((*w, *h), (160, 80));
    // the picture is on the page: its red is there
    let img = image::open(&pieces[0].0).unwrap().to_rgba8();
    assert_eq!(img.get_pixel(80, 40).0, [0xcc, 0, 0, 0xff]);
    fs::remove_dir_all(dir).unwrap();
}

/// A job for the rows of `markdown` beside `base`, with its pictures made ready
/// as the UI makes them.
fn job_prepared(markdown: &str, base: &Path, dir: &Path) -> (Job, Vec<Block>) {
    let t = typesetter(100_000);
    let mut rows = t.rows(&doc::parse(markdown, base));
    let mut files = t.prepare(&mut rows);
    files.extend(files_of(&t));
    let job = Job {
        generation: 1,
        dir: dir.to_path_buf(),
        scale: 2.0,
        split_h: 100_000,
        preamble: t.preamble(THEME),
        files,
        sealed: Some(t.style().dir()),
        system_fonts: false,
        fonts: None,
        pages: rows.iter().map(|r| (t.key(r), t.page(r))).collect(),
    };
    let blocks = rows
        .into_iter()
        .filter_map(|r| match r.data {
            RowData::Block(b) => Some(b),
            _ => None,
        })
        .collect();
    (job, blocks)
}

#[test]
fn diagram_page_renders() {
    let dir = dir("diagram");
    // the flowchart of the spike's design (docs/spike-architecture.md, retired)
    let md = "```mermaid
flowchart TD
  F[(plan.md)] --> W[watch: notify]
  W --> P[doc: pulldown-cmark to blocks]
  P --> K[typeset: Typst page per block + content key]
  K --> Q{PNG in cache?}
  Q -->|yes| C[(~/.cache/stet/tiles)]
  Q -->|no| T[render thread: warm Typst world]
  T --> C
  C --> V[view: rows of sliced images]
  P --> V
  V --> R[ratatui + ratatui-image: kitty placeholders]
  R --> X[Rex pane: Mac or phone]
  X --> I[input: keys, mouse, taps]
  I --> V
  I --> A[review: rex send to agent]
  A --> J[(FILE.review.jsonl)]
```";
    let (job, blocks) = job_prepared(md, Path::new("/"), &dir);
    let [
        Block::Figure {
            src,
            w,
            h,
            diagram: true,
            ..
        },
    ] = &blocks[..]
    else {
        panic!("no diagram: {blocks:?}")
    };
    // the SVG is served from memory, named by what it is, no wider than a figure may be
    assert!(src.starts_with("/d-") && src.ends_with(".svg"), "{src}");
    let svg = String::from_utf8(job.files[src].clone()).unwrap();
    assert!(svg.contains("plan.md"), "{svg}");
    let max = typesetter(100_000).max_figure_width() as f64;
    assert!(*w > 0.0 && *w <= max && *h > 0.0, "{w} x {h}");
    let got = run(job);
    assert_eq!(got.len(), 2, "{got:?}");
    let Rendered::Page { h, pieces, .. } = &got[0] else {
        panic!("no page: {got:?}")
    };
    assert!(*h > 100, "{h}");
    // the diagram is drawn: its lines are on the page, in the style's line colour
    let img = image::open(&pieces[0].0).unwrap().to_rgba8();
    assert!(img.pixels().any(|p| p.0 == [0x59, 0x59, 0x59, 0xff]));
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn local_svg_figure_renders() {
    let dir = dir("svgfig");
    let base = dir.join("doc");
    fs::create_dir_all(&base).unwrap();
    let svg = br##"<svg xmlns="http://www.w3.org/2000/svg" width="40" height="20"><rect width="40" height="20" fill="#c00"/></svg>"##;
    fs::write(base.join("a.svg"), svg).unwrap();
    let (job, blocks) = job_prepared("![A red box](a.svg)\n", &base, &dir);
    let [Block::Figure { src, w, h, .. }] = &blocks[..] else {
        panic!("no figure: {blocks:?}")
    };
    assert_eq!((*w, *h), (40.0, 20.0));
    // the file's bytes go with the job: the page does not read the disk
    assert!(src.starts_with("/i-") && src.ends_with(".svg"), "{src}");
    assert_eq!(job.files[src], svg);
    fs::remove_file(base.join("a.svg")).unwrap();
    let got = run(job);
    assert_eq!(got.len(), 2, "{got:?}");
    let Rendered::Page { pieces, .. } = &got[0] else {
        panic!("no page: {got:?}")
    };
    // 40 px wide at scale 2, centred in the 800 px page: its red is there
    let img = image::open(&pieces[0].0).unwrap().to_rgba8();
    assert_eq!(img.get_pixel(800, 20).0, [0xcc, 0, 0, 0xff]);
    assert_eq!(img.get_pixel(700, 20).0, [0xfb, 0xf7, 0xf0, 0xff]);
    fs::remove_dir_all(dir).unwrap();
}

/// What each page of a job of plain pages came to, in order: `Ok` for a page, or its error.
fn answers(preamble: &str, pages: &[(&str, &str)], name: &str) -> Vec<Result<(), String>> {
    let dir = dir(name);
    let mut job = job_raw(pages, &dir);
    job.preamble = preamble.into();
    let got = run(job);
    fs::remove_dir_all(dir).unwrap();
    got.into_iter()
        .filter_map(|r| match r {
            Rendered::Page { .. } => Some(Ok(())),
            Rendered::Error { message, .. } => Some(Err(message)),
            Rendered::Done { .. } => None,
        })
        .collect()
}

/// An error raised when a `context` block is run has no span in a page: the page it is
/// in is found by compiling each alone, and the others are drawn.
#[test]
fn an_error_with_no_span_in_a_page_fails_only_its_page() {
    let got = answers(
        "#let f(x) = context { if x == 2 { panic(\"two\") } else [ok] }",
        &[
            ("a", "#page(f(1))"),
            ("b", "#page(f(2))"),
            ("c", "#page(f(3))"),
        ],
        "context",
    );
    assert_eq!(got.len(), 3, "{got:?}");
    assert!(got[0].is_ok() && got[2].is_ok(), "{got:?}");
    assert!(got[1].as_ref().is_err_and(|m| m.contains("two")), "{got:?}");
}

/// A page whose source makes two pages fails alone, and says so.
#[test]
fn a_page_that_makes_two_fails_alone() {
    let got = answers(
        "",
        &[
            ("a", "#page[a]"),
            ("b", "#page[b]#page[c]"),
            ("c", "#page[d]"),
        ],
        "two-pages",
    );
    assert_eq!(got.len(), 3, "{got:?}");
    assert!(got[0].is_ok() && got[2].is_ok(), "{got:?}");
    assert!(
        got[1].as_ref().is_err_and(|m| m.contains("made 2 pages")),
        "{got:?}"
    );
}

/// A file a style reads only for some pages was not read when the style was loaded,
/// so it is not among the job's files: the render thread does not go to the disk
/// for it, and the row that asks for it is an error naming it.
#[test]
fn a_file_the_style_did_not_load_is_not_read_from_disk() {
    let dir = dir("sealed");
    let home = dir.join("styles");
    fs::create_dir_all(&home).unwrap();
    let (entry, extra) = (home.join("mine.typ"), home.join("extra.typ"));
    // on disk and sound: read, it would draw
    fs::write(&extra, "#let mark = [dark]\n").unwrap();
    fs::write(
        &entry,
        "#import \"house.typ\": *\n#import \"house.typ\" as house\n#let heading(ctx, ..args) = {\n  if ctx.dark {\n    import \"extra.typ\": mark\n    mark\n  } else {\n    house.heading(ctx, ..args)\n  }\n}\n",
    )
    .unwrap();
    let style =
        std::sync::Arc::new(Style::load("mine", entry.to_str().unwrap(), None, None).unwrap());
    assert!(!style.files.contains_key(extra.to_str().unwrap()));
    let answers = |dark: bool| {
        let t = Typesetter::new(
            Settings {
                dark,
                ..settings(100_000)
            },
            style.clone(),
        );
        let rows = t.rows(&doc::parse("## H\n\ntext\n", Path::new("/")));
        let got = run(Job {
            generation: 1,
            dir: dir.clone(),
            scale: 2.0,
            split_h: 100_000,
            preamble: t.preamble(THEME),
            files: files_of(&t),
            sealed: Some(t.style().dir()),
            system_fonts: false,
            fonts: None,
            pages: rows.iter().map(|r| (t.key(r), t.page(r))).collect(),
        });
        assert_eq!(got.len(), 3, "{got:?}");
        got
    };
    let light = answers(false);
    assert!(
        matches!(&light[0], Rendered::Page { .. }) && matches!(&light[1], Rendered::Page { .. }),
        "{light:?}"
    );
    let dark = answers(true);
    assert!(
        matches!(&dark[0], Rendered::Error { message, .. }
            if message.contains("extra.typ") && message.contains("was not read")),
        "{dark:?}"
    );
    assert!(matches!(&dark[1], Rendered::Page { .. }), "{dark:?}");
    fs::remove_dir_all(dir).unwrap();
}

/// A style function that makes a second page fails its own rows, not the style:
/// the rule's source makes two pages, so it is an error row, and the rows around it
/// are drawn. (A function that is `pagebreak()` and nothing else makes its one page,
/// empty, in Typst 0.15.1, and inside a container it is an error of Typst's.)
#[test]
fn a_function_that_breaks_the_page_fails_its_own_rows() {
    let dir = dir("pagebreak");
    let src = "#import \"house.typ\": *\n#let rule(ctx) = [a#pagebreak()b]\n";
    let entry = format!("{}/mine.typ", style::BUILTIN_DIR);
    let style = std::sync::Arc::new(Style::load("mine", &entry, Some(src), None).unwrap());
    let t = Typesetter::new(settings(100_000), style);
    let rows = t.rows(&doc::parse("text\n\n---\n\nmore\n", Path::new("/")));
    let got = run(Job {
        generation: 1,
        dir: dir.clone(),
        scale: 2.0,
        split_h: 100_000,
        preamble: t.preamble(THEME),
        files: files_of(&t),
        sealed: Some(t.style().dir()),
        system_fonts: false,
        fonts: None,
        pages: rows.iter().map(|r| (t.key(r), t.page(r))).collect(),
    });
    assert_eq!(got.len(), 4, "{got:?}");
    assert!(matches!(&got[0], Rendered::Page { .. }), "{got:?}");
    assert!(
        matches!(&got[1], Rendered::Error { key: Some(_), message, .. } if message.contains("made 2 pages")),
        "{got:?}"
    );
    assert!(matches!(&got[2], Rendered::Page { .. }), "{got:?}");
    assert!(matches!(&got[3], Rendered::Done { .. }), "{got:?}");
    fs::remove_dir_all(dir).unwrap();
}

/// The fonts of a job's folder are there for its pages, and the folder is scanned
/// again only when the job names another folder or another stamp.
#[cfg(target_os = "macos")]
#[test]
fn a_jobs_fonts_folder_is_scanned_when_its_stamp_changes() {
    let out = dir("fonts");
    let fonts = dir("fonts-folder");
    let (tx, rx) = mpsc::channel();
    let renderer = Renderer::spawn(tx);
    let mut generation = 0;
    let mut page = |key: &str, fonts: Option<(PathBuf, String)>| {
        generation += 1;
        let mut job = job_raw(
            &[(
                key,
                "#page(width: 80pt, height: 30pt, text(font: \"Arial\")[Rag])",
            )],
            &out,
        );
        (job.generation, job.fonts) = (generation, fonts);
        renderer.submit(job);
        match &until_done(&rx, generation)[0] {
            Rendered::Page { pieces, .. } => fs::read(&pieces[0].0).unwrap(),
            other => panic!("not a page: {other:?}"),
        }
    };
    let fallback = page("none", None);
    assert_eq!(
        page("empty", Some((fonts.clone(), String::new()))),
        fallback
    );
    fs::copy(
        "/System/Library/Fonts/Supplemental/Arial.ttf",
        fonts.join("Arial.ttf"),
    )
    .expect("this Mac has Arial.ttf");
    // the same stamp: the folder is not looked at again
    assert_eq!(
        page("stale", Some((fonts.clone(), String::new()))),
        fallback
    );
    let stamp = style::font_stamp(&[&fonts]);
    let arial = page("arial", Some((fonts.clone(), stamp)));
    assert_ne!(arial, fallback, "the page is set in the folder's font");
    // and without the folder the font is gone again
    assert_eq!(page("gone", None), fallback);
    fs::remove_dir_all(out).unwrap();
    fs::remove_dir_all(fonts).unwrap();
}

/// The documents of verify/phone.sh typeset whole: no block of them is an
/// error, and no page fails. (Skipped where there is no python3 to make them.)
#[test]
fn the_phone_measurements_documents_typeset() {
    let docs = dir("phone-docs");
    let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("verify/phone/make_docs.py");
    let made = std::process::Command::new("python3")
        .arg(&script)
        .arg(&docs)
        .status();
    if !made.is_ok_and(|s| s.success()) {
        eprintln!("skipped: python3 could not run {}", script.display());
        return;
    }
    for name in ["report", "figures"] {
        let out = dir(&format!("phone-{name}"));
        let markdown = fs::read_to_string(docs.join(format!("{name}.md"))).unwrap();
        let (job, blocks) = job_prepared(&markdown, &docs, &out);
        let errors: Vec<&Block> = blocks
            .iter()
            .filter(|b| matches!(b, Block::Error { .. }))
            .collect();
        assert!(errors.is_empty(), "{name}: {errors:?}");
        let figures = blocks
            .iter()
            .filter(|b| matches!(b, Block::Figure { .. }))
            .count();
        assert_eq!(figures, if name == "figures" { 12 } else { 0 }, "{name}");
        let failed: Vec<Rendered> = run(job)
            .into_iter()
            .filter(|r| matches!(r, Rendered::Error { .. }))
            .collect();
        assert!(failed.is_empty(), "{name}: {failed:?}");
        fs::remove_dir_all(out).unwrap();
    }
    fs::remove_dir_all(docs).unwrap();
}

/// A subtitle written over two lines is as tall as the same words on one:
/// its line end is a space, not a break.
#[test]
fn a_subtitle_in_two_lines_is_one_line_high() {
    let heights = |name: &str, markdown: &str| {
        let dir = dir(name);
        let got = run(job_of(markdown, 4000, &dir));
        let h: Vec<u32> = got
            .iter()
            .filter_map(|r| match r {
                Rendered::Page { h, .. } => Some(*h),
                _ => None,
            })
            .collect();
        fs::remove_dir_all(dir).unwrap();
        h
    };
    let two = heights("subtitle-two", "# Title\n\n_A subtitle\nin two lines_\n");
    let one = heights("subtitle-one", "# Title\n\n_A subtitle in two lines_\n");
    let broken = heights(
        "subtitle-broken",
        "# Title\n\n_A subtitle  \nin two lines_\n",
    );
    assert_eq!(two.len(), 2, "{two:?}");
    assert_eq!(two, one);
    // (a hard break is no subtitle's: the paragraph is then taller, whatever it is)
    assert!(
        broken.iter().sum::<u32>() > one.iter().sum::<u32>(),
        "{broken:?} {one:?}"
    );
}

/// The phone's bar typesets in house and in tufte: one page, the pane's width
/// at scale 2, one line of the pane tall, on the style's paper.
#[test]
fn the_bar_typesets_in_the_built_in_styles() {
    // at the Mac's body size and at the phone's
    for (name, size) in [
        ("house", 18.0),
        ("tufte", 18.0),
        ("house", 26.0),
        ("tufte", 26.0),
    ] {
        let dir = dir(&format!("bar-{name}-{size}"));
        let sized = Settings {
            size,
            ..settings(100_000)
        };
        let t = Typesetter::new(sized, style::builtin(name).unwrap());
        let buttons = [
            // 7, 7, 7, 7, 8 and 8 columns of 12.5 px
            ("↑", 87.5, false),
            ("↓", 87.5, false),
            ("quote", 87.5, false),
            ("note", 87.5, false),
            ("outline", 100.0, true),
            ("pdf", 100.0, false),
        ];
        let (key, source) = t.bar(&buttons, 550.0, 27.5);
        let job = Job {
            generation: 1,
            dir: dir.clone(),
            scale: 2.0,
            split_h: 100_000,
            preamble: t.preamble(THEME),
            files: files_of(&t),
            sealed: Some(t.style().dir()),
            system_fonts: false,
            fonts: None,
            pages: vec![(key.clone(), source)],
        };
        let out = run(job);
        let page = out.iter().find_map(|r| match r {
            Rendered::Page {
                key: k,
                w,
                h,
                pieces,
                ..
            } if *k == key => Some((*w, *h, pieces.clone())),
            _ => None,
        });
        let (w, h, pieces) = page.unwrap_or_else(|| panic!("{name}: no bar in {out:?}"));
        assert_eq!((w, h, pieces.len()), (1100, 55, 1), "{name}");
        let img = image::open(&pieces[0].0).unwrap().to_rgba8();
        let surface = t.colours().surface.clone();
        let rgb = |hex: &str| {
            let n = u32::from_str_radix(&hex[1..], 16).unwrap();
            [(n >> 16) as u8, (n >> 8) as u8, n as u8]
        };
        // the surface at the bar's left end, inside the first button
        assert_eq!(img.get_pixel(4, 40).0[..3], rgb(&surface), "{name}");
        let path = std::env::var_os("STET_BAR_PNG").map(PathBuf::from);
        if let Some(p) = path {
            img.save(p.join(format!("bar-{name}-{size}.png"))).unwrap();
        }
        // No label is clipped: the bar's top and bottom rows of px are the
        // surface or a hairline between two buttons, and so is each button's
        // edge, 6 px in from the hairline.
        let rule = rgb(&t.colours().rule);
        let quiet = |x: u32, y: u32| {
            let p = &img.get_pixel(x, y).0[..3];
            p == rgb(&surface) || p == rule
        };
        for x in 0..1100 {
            assert!(
                quiet(x, 1) && quiet(x, 53),
                "{name} {size}: ink at the edge, x {x}"
            );
        }
        let mut edge = 0.0;
        for (label, width, _) in buttons {
            edge += width * 2.0;
            for x in [edge as u32 - 6, (edge as u32 + 6).min(1099)] {
                assert!(
                    (0..55).all(|y| quiet(x, y)),
                    "{name} {size}: {label} reaches its edge"
                );
            }
        }
        // the lit outline is in the accent somewhere in its button, the
        // fifth, and nowhere in the last
        let accent = rgb(&t.colours().accent);
        let lit = |xs: std::ops::Range<u32>| {
            xs.into_iter()
                .any(|x| (10..50).any(|y| img.get_pixel(x, y).0[..3] == accent))
        };
        assert!(lit(700..900), "{name}: no accent in the lit button");
        assert!(!lit(906..1100), "{name}: accent in pdf's button");
    }
}

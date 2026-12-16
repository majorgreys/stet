//! The document as a PDF, in the two layouts.
use std::path::Path;
use std::process::Command;

use stet::doc::{self, Block};
use stet::render::pdf::{self, Made};
use stet::style;
use stet::typeset::{Layout, Paper, Settings};

/// A pane's settings: the Mac's, or the phone's 525 px page at 26 px.
fn pane(phone: bool, dark: bool) -> Settings {
    Settings {
        w: if phone { 525 } else { 800 },
        split_h: 1000,
        scale: 2.0,
        dark,
        compact: false,
        justify: false,
        size: if phone { 26.0 } else { 18.0 },
        embolden: 0.3,
        margin: !phone,
    }
}

fn make_in(style: &str, blocks: &[Block], layout: Layout, pane: &Settings) -> Result<Made, String> {
    let t = layout.typesetter(pane, style::builtin(style).unwrap());
    pdf::make(blocks, &t, &layout, "A test")
}

fn make(blocks: &[Block], layout: Layout, pane: &Settings) -> Made {
    make_in("house", blocks, layout, pane).unwrap()
}

fn parse(markdown: &str) -> Vec<Block> {
    doc::parse(markdown, Path::new("/"))
}

/// The PDF's text by `pdftotext`, where that is installed.
fn text_of(made: &Made, name: &str) -> Option<String> {
    let path = std::env::temp_dir().join(format!("stet-pdf-{}-{name}.pdf", std::process::id()));
    std::fs::write(&path, &made.bytes).unwrap();
    let out = Command::new("pdftotext").arg(&path).arg("-").output().ok();
    let _ = std::fs::remove_file(&path);
    out.filter(|o| o.status.success())
        .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
}

/// 3,000 words under headings, as `verify/phone/make_docs.py` writes.
fn report() -> String {
    let mut out = String::from("# A report\n\n");
    for section in 0..20 {
        out.push_str(&format!("## Section {section}\n\n"));
        for _ in 0..3 {
            out.push_str(&"The margin of a page is where the reader's hand rests. ".repeat(5));
            out.push_str("\n\n");
        }
    }
    out
}

fn px(pt: f64) -> f64 {
    (pt / 0.75 * 100.0).round() / 100.0
}

#[test]
fn the_sample_is_a_pdf_in_each_layout() {
    let blocks = stet::typeset::sample();
    for (layout, pane) in [
        (Layout::print(Paper::Letter), pane(false, false)),
        (Layout::print(Paper::A4), pane(false, true)),
        (Layout::phone(550.0, 990.0), pane(true, true)),
    ] {
        let made = make(&blocks, layout, &pane);
        assert!(made.bytes.starts_with(b"%PDF-"), "{layout:?}");
        assert!(!made.pages.is_empty());
        for (w, h) in &made.pages {
            assert_eq!(
                (px(*w), px(*h)),
                (layout.page_w, layout.page_h),
                "{layout:?}"
            );
        }
    }
    // tufte too
    let made = make_in(
        "tufte",
        &blocks,
        Layout::print(Paper::A4),
        &pane(false, false),
    )
    .unwrap();
    assert!(made.bytes.starts_with(b"%PDF-"));
}

#[test]
fn the_papers_and_the_phones_page() {
    assert_eq!(Layout::print(Paper::Letter).page_w, 816.0);
    assert_eq!(Layout::print(Paper::Letter).page_h, 1056.0);
    assert_eq!(
        (
            Layout::print(Paper::A4).page_w,
            Layout::print(Paper::A4).page_h
        ),
        (794.0, 1123.0)
    );
    // print is light, at the print size, in the paper less an inch each side, without the outline
    let print = Layout::print(Paper::Letter).settings(&pane(false, true));
    assert_eq!(
        (print.w, print.size, print.dark, print.embolden),
        (624, 15.0, false, 0.0)
    );
    // the phone's is the pane's page, size and mode
    let phone = Layout::phone(550.0, 990.0).settings(&pane(true, true));
    assert_eq!(
        (phone.w, phone.size, phone.dark, phone.embolden),
        (525, 26.0, true, 0.0)
    );
}

#[test]
fn a_long_document_fills_numbered_pages_of_text() {
    let blocks = parse(&report());
    let print = make(&blocks, Layout::print(Paper::Letter), &pane(false, false));
    assert!(print.pages.len() > 3, "{} pages", print.pages.len());
    let phone = make(&blocks, Layout::phone(550.0, 990.0), &pane(true, false));
    assert!(phone.pages.len() > print.pages.len());
    if let Some(text) = text_of(&print, "report") {
        assert!(
            text.contains("margin of a page"),
            "the text can be searched"
        );
        assert!(text.contains("Section 19"), "every section is there");
        // the second page's number at its foot
        let second = text.split('\u{c}').nth(1).unwrap();
        assert_eq!(second.trim_end().lines().last().map(str::trim), Some("2"));
    }
    if let Some(text) = text_of(&phone, "report-phone") {
        let second = text.split('\u{c}').nth(1).unwrap();
        assert_ne!(
            second.trim_end().lines().last().map(str::trim),
            Some("2"),
            "no numbers on the phone"
        );
    }
}

#[test]
fn a_heading_is_not_left_at_the_foot_of_a_page() {
    let blocks = parse(&report());
    let made = make(&blocks, Layout::print(Paper::Letter), &pane(false, false));
    let Some(text) = text_of(&made, "sticky") else {
        return;
    };
    for (n, page) in text.split('\u{c}').enumerate() {
        let lines: Vec<&str> = page
            .lines()
            .map(str::trim)
            .filter(|l| !l.is_empty())
            .collect();
        // the last line is the page's number; the one before it is no heading
        if lines.len() > 2 {
            assert!(
                !lines[lines.len() - 2].starts_with("Section "),
                "page {}: {:?}",
                n + 1,
                &lines[lines.len() - 2..]
            );
        }
    }
}

#[test]
fn code_and_a_table_taller_than_a_page_go_on_to_the_next() {
    let code = format!("```\n{}```\n", "let line = 1;\n".repeat(120));
    let made = make(
        &parse(&code),
        Layout::print(Paper::Letter),
        &pane(false, false),
    );
    assert!(made.pages.len() >= 2, "code: {} pages", made.pages.len());
    if let Some(text) = text_of(&made, "code") {
        assert_eq!(text.matches("let line = 1;").count(), 120);
    }
    let table = format!("| a | b |\n|---|---|\n{}", "| one | two |\n".repeat(120));
    let made = make(
        &parse(&table),
        Layout::print(Paper::Letter),
        &pane(false, false),
    );
    assert!(made.pages.len() >= 2, "table: {} pages", made.pages.len());
    if let Some(text) = text_of(&made, "table") {
        assert_eq!(text.matches("one").count(), 120);
    }
}

#[test]
fn a_diagram_is_drawn_not_a_picture_of_one() {
    let blocks = parse("```mermaid\nflowchart LR\n  A[Start] --> B[End]\n```\n");
    let made = make(&blocks, Layout::print(Paper::Letter), &pane(false, false));
    if let Some(text) = text_of(&made, "diagram") {
        assert!(text.contains("Start") && text.contains("End"), "{text}");
    }
}

/// `STET_PDF_OUT=DIR cargo test --release --test pdf written -- --ignored`
/// writes FILE (`STET_PDF_OF`, or the sample) in each layout, to be looked at.
#[test]
#[ignore]
fn written_to_be_looked_at() {
    let dir = std::path::PathBuf::from(std::env::var("STET_PDF_OUT").expect("STET_PDF_OUT"));
    let blocks = match std::env::var("STET_PDF_OF") {
        Ok(file) => {
            let file = std::path::PathBuf::from(file);
            doc::parse(
                &std::fs::read_to_string(&file).unwrap(),
                file.parent().unwrap(),
            )
        }
        Err(_) => stet::typeset::sample(),
    };
    for (name, layout, pane) in [
        ("letter", Layout::print(Paper::Letter), pane(false, true)),
        ("a4", Layout::print(Paper::A4), pane(false, false)),
        (
            "phone-light",
            Layout::phone(550.0, 990.0),
            pane(true, false),
        ),
        ("phone-dark", Layout::phone(550.0, 990.0), pane(true, true)),
    ] {
        let made = make(&blocks, layout, &pane);
        std::fs::write(dir.join(format!("{name}.pdf")), made.bytes).unwrap();
    }
}

//! The Typst source for a document's blocks. Each row becomes one page (page width =
//! pane width, height = auto): a call of the active style's function for the row's kind,
//! under a preamble that imports the style. This module only builds strings. The page's
//! layout numbers and the two names of a row live here; every size, colour, face and gap
//! is the style's (`styles/house.typ`).
use std::collections::{BTreeMap, HashMap};
use std::io;
use std::path::Path;
use std::sync::Arc;
use std::time::UNIX_EPOCH;

use serde::{Serialize, Serializer};
use sha1::{Digest, Sha1};

use crate::diagram;
use crate::doc::{Align, Block, Flow, Note, Span, Todo};
use crate::page::Device;
use crate::style::{Colours, Style};

/// Bump when the look changes, so cached PNGs are not reused.
pub const VERSION: &str = "rs-7";

// ---- JavaScript's arithmetic and number formatting ----

/// `Math.round`: halves go toward +∞.
fn round(x: f64) -> f64 {
    let f = x.floor();
    if x - f >= 0.5 { f + 1.0 } else { f }
}

/// `String(+x.toFixed(4))`: half away from zero at the 4th decimal, trailing zeros
/// dropped, never `-0`.
fn fixed4(x: f64) -> String {
    let a = x.abs();
    // `{:.4}` rounds the exact value, as toFixed does, but sends an exact half to the
    // even digit. An exact half at the 4th decimal is an odd number of 32nds.
    let j = a * 32.0;
    let s = if j < 1e15 && j.fract() == 0.0 && j % 2.0 == 1.0 {
        let n = (j as u128 * 3125 + 5) / 10;
        format!("{}.{:04}", n / 10000, n % 10000)
    } else {
        format!("{a:.4}")
    };
    let s = s.trim_end_matches('0').trim_end_matches('.');
    if x < 0.0 && s != "0" {
        format!("-{s}")
    } else {
        s.to_string()
    }
}

/// A number as JavaScript writes it (`String(x)`, and `JSON.stringify` for a finite x).
fn js_num(x: f64) -> String {
    if x == 0.0 {
        return "0".into();
    }
    let a = x.abs();
    if a >= 1e21 {
        format!("{x:e}").replace('e', "e+")
    } else if a < 1e-6 {
        format!("{x:e}")
    } else {
        format!("{x}")
    }
}

/// A length in logical px as Typst points: 1 px = 0.75 pt, so rendering at 96 * scale
/// ppi gives `scale` physical px per logical px.
pub fn px(n: f64) -> String {
    format!("{}pt", fixed4(n * 0.75))
}

/// A Typst string literal.
pub(crate) fn str(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for c in s.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\r' => {}
            '\n' => out.push_str("\\n"),
            '\t' => out.push_str("\\t"),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// A Typst array. One element needs its comma: `(x,)`.
fn array(items: &[String]) -> String {
    match items {
        [one] => format!("({one},)"),
        _ => format!("({})", items.join(", ")),
    }
}

/// A string's `.length` in JavaScript: UTF-16 units.
fn len16(s: &str) -> usize {
    s.encode_utf16().count()
}

/// `\s` in a JavaScript regex.
fn js_space(c: char) -> bool {
    matches!(
        c,
        '\t' | '\n' | '\u{b}' | '\u{c}' | '\r' | ' ' | '\u{a0}' | '\u{1680}' | '\u{2000}'
            ..='\u{200a}'
                | '\u{2028}'
                | '\u{2029}'
                | '\u{202f}'
                | '\u{205f}'
                | '\u{3000}'
                | '\u{feff}'
    )
}

const ZW: char = '\u{200B}';

fn is_break_punct(c: char) -> bool {
    "/_.:,;=?&#%|\\)]}-".contains(c)
}

/// One run of 18 or more non-space UTF-16 units, made breakable.
fn breakable_word(w: &str, out: &mut String) {
    // a break after each run of punctuation that something else follows
    let mut marked = String::with_capacity(w.len() + 8);
    let mut chars = w.chars().peekable();
    while let Some(c) = chars.next() {
        marked.push(c);
        if is_break_punct(c) && chars.peek().is_some_and(|&n| !is_break_punct(n)) {
            marked.push(ZW);
        }
    }
    // and anywhere inside what is still 28 units or longer
    for (i, run) in marked.split(ZW).enumerate() {
        if i > 0 {
            out.push(ZW);
        }
        if len16(run) >= 28 {
            for (k, c) in run.chars().enumerate() {
                if k > 0 {
                    out.push(ZW);
                }
                out.push(c);
            }
        } else {
            out.push_str(run);
        }
    }
}

/// Typst never breaks inside a word, so a long path or identifier would run off the page
/// of a narrow pane. Allow a break after punctuation inside long tokens, and anywhere
/// inside very long runs of letters.
fn breakable(t: &str) -> String {
    let mut out = String::with_capacity(t.len());
    let mut rest = t;
    while !rest.is_empty() {
        let space = rest.find(|c| !js_space(c)).unwrap_or(rest.len());
        out.push_str(&rest[..space]);
        rest = &rest[space..];
        let end = rest.find(js_space).unwrap_or(rest.len());
        let word = &rest[..end];
        if len16(word) >= 18 {
            breakable_word(word, &mut out);
        } else {
            out.push_str(word);
        }
        rest = &rest[end..];
    }
    out
}

/// Cell `j` of a table row; a short row has empty cells at its end.
fn cell(row: &[Vec<Span>], j: usize) -> &[Span] {
    row.get(j).map_or(&[], Vec::as_slice)
}

/// Flexbox for one table row: grow by weight from a zero basis, no column under its minimum.
fn flex_widths(total: f64, grow: &[f64], min: &[f64]) -> Vec<f64> {
    let mut w = vec![0.0; grow.len()];
    let mut frozen = vec![false; grow.len()];
    loop {
        let used: f64 = (0..w.len()).fold(0.0, |a, i| a + if frozen[i] { w[i] } else { 0.0 });
        let free = total - used;
        let g: f64 = (0..w.len()).fold(0.0, |a, i| a + if frozen[i] { 0.0 } else { grow[i] });
        if g == 0.0 || g.is_nan() {
            break;
        }
        let mut again = false;
        for i in 0..w.len() {
            if !frozen[i] {
                w[i] = (free * grow[i]) / g;
            }
        }
        for i in 0..w.len() {
            if !frozen[i] && w[i] < min[i] {
                w[i] = min[i];
                frozen[i] = true;
                again = true;
            }
        }
        if !again {
            break;
        }
    }
    w
}

/// `, format: "…"` for an image whose name does not say what it is.
fn image_format(path: &str) -> String {
    let ext = Path::new(path)
        .extension()
        .and_then(|e| e.to_str())
        .map(str::to_ascii_lowercase);
    if matches!(
        ext.as_deref(),
        Some("png" | "jpg" | "jpeg" | "gif" | "webp" | "svg")
    ) {
        return String::new();
    }
    let mut b = [0u8; 12];
    if let Ok(mut f) = std::fs::File::open(path) {
        let mut n = 0;
        while n < b.len() {
            match io::Read::read(&mut f, &mut b[n..]) {
                Ok(0) | Err(_) => break,
                Ok(k) => n += k,
            }
        }
    }
    let f = if b[0] == 0x89 {
        "png"
    } else if b[0] == 0xff {
        "jpg"
    } else if &b[..3] == b"GIF" {
        "gif"
    } else if &b[8..] == b"WEBP" {
        "webp"
    } else {
        "svg"
    };
    format!(", format: {}", str(f))
}

/// A picture for the compiler: its path there, its bytes and its size in px.
type Picture = (String, Vec<u8>, (f64, f64));

/// What kind of image the bytes are, as an extension Typst knows.
fn sniff(b: &[u8]) -> &'static str {
    match b {
        [0x89, ..] => "png",
        [0xff, ..] => "jpg",
        [b'G', b'I', b'F', ..] => "gif",
        _ if b.len() >= 12 && &b[8..12] == b"WEBP" => "webp",
        _ => "svg",
    }
}

/// The image file at `src` (`doc::parse` resolved it and measured it) for the
/// compiler, under a name made of its bytes.
fn image_file(src: &str, w: f64, h: f64) -> Result<Picture, String> {
    if src.starts_with("http://") || src.starts_with("https://") {
        return Err(format!("remote image not fetched: {src}"));
    }
    let bytes = std::fs::read(src).map_err(|_| format!("image not found: {src}"))?;
    if !(w.is_finite() && h.is_finite() && w > 0.0 && h > 0.0) {
        return Err(format!("unreadable image: {src}"));
    }
    let path = format!("/i-{}.{}", sha1_hex(&bytes), sniff(&bytes));
    Ok((path, bytes, (w, h)))
}

fn sha1_hex(bytes: &[u8]) -> String {
    Sha1::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// How the page is set: the pane's size and the look.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Settings {
    /// pane width, logical px
    pub w: u32,
    /// tallest piece of a block's image, physical px
    pub split_h: u32,
    /// physical px per logical px
    pub scale: f64,
    pub dark: bool,
    pub compact: bool,
    /// justified + hyphenated paragraphs (default: ragged right, first-fit line breaks)
    pub justify: bool,
    /// body size, px
    pub size: f64,
    /// hairline outline, px (0 = off)
    pub embolden: f64,
    /// a side margin of the page's own; the phone's page has none, the paper
    /// columns beside it being its margins
    pub margin: bool,
}

/// The body size on the Mac, px, when `STET_SIZE` does not say.
pub const SIZE_MAC: f64 = 18.0;

/// The body size on the phone, px, when `STET_SIZE` does not say. The phone's
/// page is typeset at scale 2 and shown at 3 device px a point, so the Mac's
/// 18 px is about 12 pt there, and a line of the 525 px page holds some 60
/// characters. 26 px is about 17 pt, the size iOS sets its own body text at,
/// and some 40 characters a line.
pub const SIZE_PHONE: f64 = 26.0;

impl Settings {
    /// The Mac's settings. The pane's part from the caller; the rest from
    /// `STET_DARK`, `STET_DENSITY`, `STET_JUSTIFY`, `STET_SIZE` and `STET_EMBOLDEN`.
    pub fn from_env(w: u32, split_h: u32, scale: f64) -> Settings {
        Settings::for_device(w, split_h, scale, Device::Mac)
    }

    /// The settings of a page on `device`: as `from_env`, with the device's
    /// body size where `STET_SIZE` does not say, and on the phone no side
    /// margin of the page's own.
    pub fn for_device(w: u32, split_h: u32, scale: f64, device: Device) -> Settings {
        Settings::from_vars(w, split_h, scale, device, |k| std::env::var(k).ok())
    }

    fn from_vars(
        w: u32,
        split_h: u32,
        scale: f64,
        device: Device,
        var: impl Fn(&str) -> Option<String>,
    ) -> Settings {
        let size = match device {
            Device::Mac => SIZE_MAC,
            Device::Phone => SIZE_PHONE,
        };
        // JavaScript's Number(): an empty value is 0. One that is no number keeps the default.
        let num = |k: &str, default: f64| match var(k) {
            None => default,
            Some(v) if v.trim().is_empty() => 0.0,
            Some(v) => v
                .trim()
                .parse::<f64>()
                .ok()
                .filter(|n| n.is_finite())
                .unwrap_or(default),
        };
        Settings {
            w,
            split_h,
            scale,
            dark: var("STET_DARK").as_deref() == Some("1"),
            compact: var("STET_DENSITY").as_deref() == Some("compact"),
            justify: var("STET_JUSTIFY").as_deref() == Some("1"),
            size: num("STET_SIZE", size),
            embolden: num("STET_EMBOLDEN", 0.3),
            margin: device == Device::Mac,
        }
    }
}

/// The paper of a PDF made for the Mac.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Paper {
    Letter,
    A4,
}

impl Paper {
    /// `STET_PAPER=letter|a4`; else Letter where the locale's country is the
    /// United States, Canada or Mexico, and A4 elsewhere.
    pub fn from_env() -> Paper {
        Paper::from_vars(|k| std::env::var(k).ok())
    }

    fn from_vars(var: impl Fn(&str) -> Option<String>) -> Paper {
        match var("STET_PAPER")
            .map(|v| v.trim().to_ascii_lowercase())
            .as_deref()
        {
            Some("letter") => return Paper::Letter,
            Some("a4") => return Paper::A4,
            _ => {}
        }
        let locale = ["LC_ALL", "LC_PAPER", "LANG"]
            .iter()
            .find_map(|k| var(k).filter(|v| !v.is_empty()))
            .unwrap_or_default();
        // ll_CC.codeset@modifier
        let country = locale
            .split(['.', '@'])
            .next()
            .and_then(|l| l.split('_').nth(1))
            .unwrap_or_default();
        match country {
            "US" | "CA" | "MX" => Paper::Letter,
            _ => Paper::A4,
        }
    }

    /// Width and height, logical px (96 to the inch).
    pub fn size(self) -> (f64, f64) {
        match self {
            Paper::Letter => (816.0, 1056.0),
            Paper::A4 => (794.0, 1123.0),
        }
    }
}

/// The body size of the print layout, px: 11.25 pt.
pub const SIZE_PRINT: f64 = 15.0;

/// The margin of the print layout on every side, px: an inch.
pub const MARGIN_PRINT: f64 = 96.0;

/// The pages of a PDF, logical px. The text's width, size and mode are the
/// `Settings` of the `Typesetter` that sets it (`Layout::settings`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Layout {
    pub page_w: f64,
    pub page_h: f64,
    /// above and below the text
    pub margin_y: f64,
    /// white paper, whatever the style's page colour
    pub white: bool,
    /// each page's number at its foot
    pub numbers: bool,
    print: bool,
}

impl Layout {
    /// The Mac's: paper pages with an inch all round, numbered.
    pub fn print(paper: Paper) -> Layout {
        let (page_w, page_h) = paper.size();
        Layout {
            page_w,
            page_h,
            margin_y: MARGIN_PRINT,
            white: true,
            numbers: true,
            print: true,
        }
    }

    /// The phone's: pages as wide and as tall as its pane, `w` × `h` logical px.
    pub fn phone(w: f64, h: f64) -> Layout {
        Layout {
            page_w: w,
            // room for a line or two between the margins, whatever the pane
            page_h: h.max(200.0),
            margin_y: 24.0,
            white: false,
            numbers: false,
            print: false,
        }
    }

    /// The typesetter of these pages for a pane set by `pane`, in `style`.
    pub fn typesetter(&self, pane: &Settings, style: Arc<Style>) -> Typesetter {
        let mut t = Typesetter::new(self.settings(pane), style);
        t.white = self.white;
        t
    }

    /// The settings of the text on these pages, from the pane's: print is
    /// light, at the print size, in the paper's width less its margins; the
    /// phone's is as the pane shows it. Neither has the screen's outline.
    pub fn settings(&self, pane: &Settings) -> Settings {
        let mut s = Settings {
            embolden: 0.0,
            margin: false,
            split_h: 0,
            ..*pane
        };
        if self.print {
            s.w = (self.page_w - 2.0 * MARGIN_PRINT) as u32;
            s.size = SIZE_PRINT;
            s.dark = false;
        } else {
            s.w = s.w.min(self.page_w as u32);
        }
        s
    }
}

/// What a row shows: a block of the document, the "Notes" heading, or a note.
#[derive(Clone, Debug, PartialEq)]
pub enum RowData {
    Block(Block),
    NotesHeading,
    Note(Note),
}

// As the TypeScript's `Row.data`: the block or the note itself, or the string "notes".
impl Serialize for RowData {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        match self {
            RowData::Block(b) => b.serialize(s),
            RowData::NotesHeading => s.serialize_str("notes"),
            RowData::Note(n) => n.serialize(s),
        }
    }
}

/// A row of the page.
#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    pub ix: usize,
    pub data: RowData,
    /// set in the wide column (code and tables)
    pub wide: bool,
    /// the abstract: the paragraph that follows the title (and the subtitle)
    pub lead: bool,
    /// what a style may number the row by: a heading's path (`## B` under the
    /// second `##` is `[2]`, the first `###` in it `[2, 1]`), a figure's ordinal
    /// as one element, and nothing for the rest
    pub number: Vec<u32>,
}

/// The numbers of the blocks, in their order. A heading of depth `d` has `d - 1`
/// of them: the count of headings at each depth from 2 to `d` since the last
/// shallower one, and 0 for a depth that was skipped. A figure, a diagram
/// included, has its ordinal among the figures, from 1.
fn numbers(blocks: &[Block]) -> Vec<Vec<u32>> {
    let mut counts: Vec<u32> = Vec::new(); // counts[i] is of depth i + 2
    let mut figures = 0;
    blocks
        .iter()
        .map(|b| match b {
            Block::Heading { depth, .. } => {
                counts.resize((*depth as usize).saturating_sub(1), 0);
                if let Some(last) = counts.last_mut() {
                    *last += 1;
                }
                counts.clone()
            }
            Block::Figure { .. } => {
                figures += 1;
                vec![figures]
            }
            _ => Vec::new(),
        })
        .collect()
}

/// A row's number as a Typst array: `()`, `(3,)`, `(2, 1)`.
fn number_expr(number: &[u32]) -> String {
    let parts: Vec<String> = number.iter().map(u32::to_string).collect();
    array(&parts)
}

/// Which block is the abstract: the paragraph that follows the title, or the
/// subtitle under it. A list, a table, code, a quote or a figure in that place
/// is not one, and a document with no title has none.
fn abstract_at(blocks: &[Block]) -> Option<usize> {
    let Some(Block::Title { .. }) = blocks.first() else {
        return None;
    };
    let at = match blocks.get(1) {
        Some(Block::Subtitle { .. }) => 2,
        _ => 1,
    };
    matches!(
        blocks.get(at),
        Some(Block::Flow {
            flow: Flow::Para { .. },
            ..
        })
    )
    .then_some(at)
}

/// Writes numbers as `JSON.stringify` does: `320`, where serde_json writes `320.0`.
struct JsNumbers;

impl serde_json::ser::Formatter for JsNumbers {
    fn write_f32<W: ?Sized + io::Write>(&mut self, w: &mut W, v: f32) -> io::Result<()> {
        w.write_all(js_num(v as f64).as_bytes())
    }
    fn write_f64<W: ?Sized + io::Write>(&mut self, w: &mut W, v: f64) -> io::Result<()> {
        w.write_all(js_num(v).as_bytes())
    }
}

/// `JSON.stringify(value)`.
fn js_json<T: Serialize>(value: &T) -> String {
    let mut out = Vec::new();
    let mut ser = serde_json::Serializer::with_formatter(&mut out, JsNumbers);
    value.serialize(&mut ser).expect("rows serialise");
    String::from_utf8(out).expect("JSON is UTF-8")
}

pub(crate) fn hash16(parts: &[&str]) -> String {
    let mut h = Sha1::new();
    for p in parts {
        h.update(p.as_bytes());
    }
    h.finalize()
        .iter()
        .take(8)
        .map(|b| format!("{b:02x}"))
        .collect()
}

// ---- spans as Typst content ----

/// A text as Typst content: strings that may break inside long words, and line breaks.
/// Empty when the text is.
fn text_expr(t: &str) -> String {
    let mut parts: Vec<String> = Vec::new();
    for (i, t) in t.split('\n').enumerate() {
        if i > 0 {
            parts.push("linebreak()".into());
        }
        if !t.is_empty() {
            parts.push(str(&breakable(t)));
        }
    }
    if parts.len() == 1 {
        parts.remove(0)
    } else if parts.is_empty() {
        String::new()
    } else {
        format!("{{ {} }}", parts.join("; "))
    }
}

/// A span. Its wrappers nest in one order, the outermost first: the link or else the
/// struck text (a link wins), bold, italic, code.
fn span_expr(s: &Span) -> String {
    let mut e = text_expr(&s.t);
    if e.is_empty() {
        return e;
    }
    if s.code {
        e = format!("s.code-span(ctx, {e})");
    }
    if s.i {
        e = format!("emph({e})");
    }
    if s.b {
        e = format!("strong({e})");
    }
    match s.href.as_deref() {
        Some(href) if !href.is_empty() => format!("s.link-span(ctx, {}, {e})", str(href)),
        _ if s.s => format!("s.struck-span(ctx, {e})"),
        _ => e,
    }
}

/// Spans as one content.
fn spans_expr(spans: &[Span]) -> String {
    let mut parts: Vec<String> = spans
        .iter()
        .map(span_expr)
        .filter(|e| !e.is_empty())
        .collect();
    match parts.len() {
        0 => "\"\"".to_string(),
        1 => parts.remove(0),
        _ => format!("{{ {} }}", parts.join("; ")),
    }
}

/// A subtitle's text with its line ends as spaces, as a paragraph's are:
/// Typst sets a line end in a string as a break. A hard break, a line that
/// ends in two spaces or a backslash, stays a break.
fn unwrapped(text: &str) -> String {
    let mut out = String::new();
    for line in text.split('\n') {
        let hard = line.ends_with("  ") || line.ends_with('\\');
        out.push_str(line.trim().trim_end_matches('\\').trim_end());
        out.push(if hard { '\n' } else { ' ' });
    }
    out.trim_end().to_string()
}

/// A text with no spans as content: never empty.
fn plain(t: &str) -> String {
    let e = text_expr(t);
    if e.is_empty() { "\"\"".to_string() } else { e }
}

/// A paragraph of body text: a call of the style's `paragraph`, wherever it stands.
fn paragraph(spans: &[Span], align: Option<&str>) -> String {
    let align = align.map_or(String::new(), |a| format!("align: {}, ", str(a)));
    format!("s.paragraph(ctx, {align}{})", spans_expr(spans))
}

/// The name of the style's function for a flow.
fn flow_kind(f: &Flow) -> &'static str {
    match f {
        Flow::Para { .. } => "paragraph",
        Flow::Code { .. } => "code",
        Flow::Quote { .. } => "quote",
        Flow::List { items, .. } if items.iter().any(|it| it.task) => "task-list",
        Flow::List { .. } => "list",
        Flow::Table { .. } => "table",
    }
}

/// The name of the style's function for a row; its `gap` is asked by the same name.
fn kind(r: &Row) -> &'static str {
    let block = match &r.data {
        RowData::NotesHeading => return "notes-heading",
        RowData::Note(_) => return "note",
        RowData::Block(b) => b,
    };
    match block {
        Block::Title { .. } => "title",
        Block::Subtitle { .. } => "subtitle",
        Block::Heading { .. } => "heading",
        Block::Flow { .. } if r.lead => "abstract",
        Block::Flow { flow, .. } => flow_kind(flow),
        Block::Epigraph { .. } => "epigraph",
        Block::Figure { diagram: true, .. } => "diagram",
        Block::Figure { .. } => "figure",
        Block::Rule => "rule",
        Block::Error { .. } => "error",
    }
}

/// `&`, `<` and `>` as XML entities.
fn xml(t: &str) -> String {
    t.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

/// The picture of the sample's figure: its path, served from memory only, and its text.
pub const SAMPLE_SVG: (&str, &str) = (
    "/stet-style/sample.svg",
    r##"<svg xmlns="http://www.w3.org/2000/svg" width="40" height="20"><rect width="40" height="20" fill="#888"/></svg>"##,
);

/// The sample but for the rows markdown cannot say.
const SAMPLE: &str = "# A Title

*A subtitle*

The abstract, with **bold**, *italic*, `code`, a [link](https://example.com) and ~~struck~~ text.[^1]

## A heading

A paragraph.

### A smaller heading

1. One, with a list inside:
   - a bullet
2. Two.

- [x] done
- [ ] not done
- no task

> A quote.
>
> - with a list

> An epigraph.
>
> — Somebody

```rust
fn main() {} // a comment
```

| Name | Count |
|------|------:|
| a    |     1 |

---

[^1]: A note.
";

/// The blocks every style is tried on: one of every kind of row and of nested text,
/// no diagram, its figure the SVG `SAMPLE_SVG` served from memory.
pub fn sample() -> Vec<Block> {
    let mut blocks = crate::doc::parse(SAMPLE, std::path::Path::new("/"));
    blocks.extend([
        Block::Heading {
            depth: 2,
            text: "A heading to do".to_string(),
            todo: Some(Todo::Todo),
        },
        Block::Figure {
            src: SAMPLE_SVG.0.to_string(),
            w: 40.0,
            h: 20.0,
            caption: Some("A figure.".to_string()),
            caption_bare: Some("A figure.".to_string()),
            notes: Vec::new(),
            diagram: false,
            source: None,
        },
        Block::Error {
            message: "an error".to_string(),
        },
    ]);
    blocks
}

pub struct Typesetter {
    settings: Settings,
    style: Arc<Style>,
    w: f64,
    base: f64,
    col: f64,
    wide: f64,
    looks: String,
    /// Diagrams are drawn on white, not the style's page colour: for a
    /// PDF on white paper.
    white: bool,
}

impl Typesetter {
    pub fn new(settings: Settings, style: Arc<Style>) -> Typesetter {
        let Settings { compact, .. } = settings;
        // ---- layout metrics, in logical px, from the pane width and the body size ----
        let w = settings.w as f64;
        let base = round(settings.size);
        let pad = match settings.margin {
            true => round((w * 0.025).clamp(10.0, 24.0)),
            false => 0.0,
        };
        let col = (w - 2.0 * pad).min(round(base * 38.0)).max(120.0);
        let room = (w - 2.0 * pad).min(round(base * 56.0));
        let wide = if room - col >= base * 4.0 { room } else { col };
        let looks = format!(
            "[{},{},{},{},{},{},{},{},{},{},{}]",
            js_json(&VERSION),
            settings.w,
            settings.dark,
            js_json(&style.hash),
            compact,
            js_num(settings.size),
            settings.justify,
            js_num(settings.scale),
            js_num(settings.embolden),
            settings.split_h,
            settings.margin,
        );
        Typesetter {
            settings,
            style,
            w,
            base,
            col,
            wide,
            looks,
            white: false,
        }
    }

    pub fn settings(&self) -> &Settings {
        &self.settings
    }

    /// The style whose functions the pages call.
    pub fn style(&self) -> &Style {
        &self.style
    }

    /// The style's colours for the pages' mode.
    pub fn colours(&self) -> &Colours {
        self.style.colours(self.settings.dark)
    }

    /// Space above the first block, logical px. The gap below a row is the style's.
    pub fn top(&self) -> u32 {
        self.base as u32
    }

    pub fn max_figure_width(&self) -> u32 {
        ((self.col / 40.0).floor() * 40.0) as u32
    }

    /// The blocks inside a list item or a quote: a call of the style's `flow`.
    fn flow_of(&self, blocks: &[Flow]) -> String {
        let parts: Vec<String> = if blocks.is_empty() {
            vec!["[]".to_string()]
        } else {
            blocks.iter().map(|b| self.flow_expr(b)).collect()
        };
        format!("s.flow(ctx, {})", array(&parts))
    }

    /// A flow as a call of the style's function for it. What is nested in it is
    /// written here as calls too, never drawn by the outer function, so that a
    /// redefined `paragraph` is the one in a list item, a quote and a table cell.
    fn flow_expr(&self, f: &Flow) -> String {
        match f {
            Flow::Para { spans } => paragraph(spans, None),
            Flow::Code { lang, code } => {
                let lang = match lang.as_deref() {
                    Some(l) if !l.is_empty() => format!("lang: {}, ", str(&l.to_lowercase())),
                    _ => String::new(),
                };
                format!("s.code(ctx, {lang}{})", str(code))
            }
            Flow::Quote { blocks } => format!("s.quote(ctx, {})", self.flow_of(blocks)),
            Flow::List {
                ordered,
                start,
                items,
            } => {
                let tasks = flow_kind(f) == "task-list";
                let items: Vec<String> = items
                    .iter()
                    .map(|it| {
                        let body = self.flow_of(&it.blocks);
                        if !tasks {
                            return body;
                        }
                        let done = match (it.task, it.done) {
                            (false, _) => "none",
                            (true, Some(true)) => "true",
                            (true, _) => "false",
                        };
                        format!("(done: {done}, body: {body})")
                    })
                    .collect();
                let numbered = if *ordered {
                    format!("ordered: true, start: {start}, ")
                } else {
                    String::new()
                };
                format!("s.{}(ctx, {numbered}{})", flow_kind(f), array(&items))
            }
            Flow::Table {
                align,
                header,
                rows,
            } => {
                let len = |c: &[Span]| c.iter().map(|s| len16(&s.t)).sum::<usize>() as f64;
                // the longest word of a cell, in UTF-16 units. Typst breaks a line after a
                // `/` or a `-` too (a path, a team handle), so each piece is a word.
                let word = |c: &[Span]| {
                    c.iter()
                        .flat_map(|s| s.t.split(js_space))
                        .flat_map(|w| w.split_inclusive(['/', '-']))
                        .map(len16)
                        .max()
                        .unwrap_or(0) as f64
                };
                let cols = header.len();
                let weights: Vec<f64> = (0..cols)
                    .map(|j| {
                        let longest = rows
                            .iter()
                            .map(|r| len(cell(r, j)))
                            .fold(len(&header[j]).max(4.0), f64::max);
                        longest.min(40.0)
                    })
                    .collect();
                // The widths assume a cell padded as house pads it, by 0.4 of the body
                // size at each side. A style whose table pads otherwise still gets these.
                let pad_x = round(self.base * 0.4);
                let want: Vec<f64> = (0..cols)
                    .map(|j| {
                        let widest = rows
                            .iter()
                            .map(|r| word(cell(r, j)) * 0.6)
                            .fold(word(&header[j]) * 0.68, f64::max);
                        (widest * self.base).ceil() + 2.0 * pad_x + 4.0
                    })
                    .collect();
                let fit = (self.wide / want.iter().fold(0.0, |a, b| a + b)).min(1.0);
                let min: Vec<f64> = want.iter().map(|x| (x * fit).floor()).collect();
                let widths = flex_widths(self.wide, &weights, &min);
                let widths: Vec<String> = widths.iter().map(|&x| js_num(x)).collect();
                let side = |j: usize| match align.get(j).copied().flatten() {
                    Some(Align::Right) => Some("right"),
                    Some(Align::Center) => Some("center"),
                    Some(Align::Left) | None => None,
                };
                let sides: Vec<String> = (0..cols)
                    .map(|j| side(j).map_or("none".to_string(), str))
                    .collect();
                let row = |cells: &[Vec<Span>], head: bool| {
                    let cs: Vec<String> = (0..cols)
                        .map(|j| {
                            if head {
                                let bold: Vec<Span> = cell(cells, j)
                                    .iter()
                                    .map(|s| Span {
                                        b: true,
                                        ..s.clone()
                                    })
                                    .collect();
                                paragraph(&bold, side(j))
                            } else {
                                paragraph(cell(cells, j), side(j))
                            }
                        })
                        .collect();
                    array(&cs)
                };
                let body: Vec<String> = rows.iter().map(|r| row(r, false)).collect();
                format!(
                    "s.table(ctx, columns: {}, align: {}, header: {}, rows: {})",
                    array(&widths),
                    array(&sides),
                    row(header, true),
                    array(&body)
                )
            }
        }
    }

    /// One row as a call of the style's function for its kind.
    fn row_expr(&self, r: &Row) -> String {
        let b = match &r.data {
            RowData::NotesHeading => return "s.notes-heading(ctx)".to_string(),
            RowData::Note(n) => {
                return format!("s.note(ctx, number: {}, {})", n.n, spans_expr(&n.spans));
            }
            RowData::Block(b) => b,
        };
        match b {
            Block::Title { text } => format!("s.title(ctx, {})", plain(text)),
            Block::Subtitle { text } => format!("s.subtitle(ctx, {})", plain(&unwrapped(text))),
            Block::Heading { depth, text, todo } => {
                let todo = match todo {
                    Some(Todo::Todo) => "\"TODO\"",
                    Some(Todo::Done) => "\"DONE\"",
                    None => "none",
                };
                format!(
                    "s.heading(ctx, level: {depth}, number: {}, todo: {todo}, {})",
                    number_expr(&r.number),
                    plain(text)
                )
            }
            // the abstract is its paragraph, handed to the style's `abstract`
            Block::Flow { flow, .. } if r.lead => {
                format!("s.abstract(ctx, {})", self.flow_expr(flow))
            }
            Block::Flow { flow, .. } => self.flow_expr(flow),
            Block::Epigraph { text, footer, .. } => {
                let footer = match footer.as_deref() {
                    Some(f) if !f.is_empty() => format!("footer: {}, ", plain(f)),
                    _ => String::new(),
                };
                format!("s.epigraph(ctx, {footer}{})", plain(text))
            }
            Block::Figure {
                src, w, h, caption, ..
            } => {
                let fw = self.col.min(*w);
                let caption = match caption.as_deref() {
                    Some(c) if !c.is_empty() => format!("caption: {}, ", plain(c)),
                    _ => String::new(),
                };
                format!(
                    "s.{}(ctx, number: {}, {caption}image({}, width: {}, height: {}, fit: \"contain\"{}))",
                    kind(r),
                    number_expr(&r.number),
                    str(src),
                    px(fw),
                    px(round((fw * h) / w)),
                    image_format(src)
                )
            }
            Block::Rule => "s.rule(ctx)".to_string(),
            Block::Error { message } => format!("s.error(ctx, {})", str(message)),
        }
    }

    /// The syntax theme of code blocks, as a TextMate theme in the style's colours.
    pub fn tm_theme(&self) -> String {
        let c = self.colours();
        let rule = |scope: &str, fg: &str| {
            format!(
                "<dict><key>scope</key><string>{scope}</string><key>settings</key><dict><key>foreground</key><string>{fg}</string></dict></dict>"
            )
        };
        [
            r#"<?xml version="1.0" encoding="UTF-8"?><plist version="1.0"><dict><key>name</key><string>"#.to_string(),
            xml(&self.style.name),
            "</string><key>settings</key><array>".to_string(),
            format!("<dict><key>settings</key><dict><key>foreground</key><string>{}</string><key>background</key><string>{}</string></dict></dict>", c.text, c.surface),
            rule("comment, string.quoted.docstring", &c.comment),
            rule("string, constant.language, constant.other, constant.character, entity.name.type, entity.name.class, entity.name.struct, entity.name.enum, entity.name.trait, support.type, support.class", &c.string),
            rule("constant.numeric, meta.mapping.key string, meta.object-literal.key, entity.name.tag.yaml", &c.number),
            rule("keyword, storage, storage.modifier, entity.name.function, storage.type.function, storage.type.let, storage.type.struct, storage.type.enum, storage.type.impl, storage.type.trait, storage.type.type, storage.type.module, storage.type.js, storage.type.ts, storage.type.class", &c.keyword),
            rule("keyword.operator, punctuation", &c.text),
            rule("support.function, variable.function, support.macro, meta.function-call entity.name.function", &c.call),
            "</array></dict></plist>".to_string(),
        ]
        .concat()
    }

    /// The document's rows: its blocks, then the notes they reference.
    pub fn rows(&self, blocks: &[Block]) -> Vec<Row> {
        let lead = abstract_at(blocks);
        let mut out: Vec<Row> = blocks
            .iter()
            .zip(numbers(blocks))
            .enumerate()
            .map(|(i, (b, number))| Row {
                ix: i + 1,
                data: RowData::Block(b.clone()),
                wide: matches!(
                    b,
                    Block::Flow {
                        flow: Flow::Code { .. } | Flow::Table { .. },
                        ..
                    }
                ),
                lead: lead == Some(i),
                number,
            })
            .collect();
        let mut seen: BTreeMap<u32, &Note> = BTreeMap::new();
        for b in blocks {
            if let Block::Flow { notes, .. }
            | Block::Figure { notes, .. }
            | Block::Epigraph { notes, .. } = b
            {
                for n in notes {
                    seen.insert(n.n, n);
                }
            }
        }
        if !seen.is_empty() {
            out.push(Row {
                ix: blocks.len() + 1,
                data: RowData::NotesHeading,
                wide: false,
                lead: false,
                number: Vec::new(),
            });
            for (j, n) in seen.values().enumerate() {
                out.push(Row {
                    ix: blocks.len() + 2 + j,
                    data: RowData::Note((*n).clone()),
                    wide: false,
                    lead: false,
                    number: Vec::new(),
                });
            }
        }
        out
    }

    /// Makes the rows' pictures ready for the compiler, and returns their bytes
    /// by the paths the pages name, for `Job.files`. The names are hashes of the
    /// bytes, so a row's key follows its picture.
    /// - A diagram is drawn as an SVG in the page's colours, no wider than a
    ///   figure may be.
    /// - An image file is read here, so the page does not depend on the disk.
    /// - A remote image is not fetched: the spike makes no network calls.
    ///
    /// A picture that cannot be had becomes the row of its error.
    pub fn prepare(&self, rows: &mut [Row]) -> HashMap<String, Vec<u8>> {
        let mut files = HashMap::new();
        for row in rows {
            let RowData::Block(block) = &mut row.data else {
                continue;
            };
            let Block::Figure {
                src,
                w,
                h,
                diagram,
                source,
                ..
            } = block
            else {
                continue;
            };
            let made = if *diagram {
                self.diagram(source.as_deref().unwrap_or_default())
            } else {
                image_file(src, *w, *h)
            };
            match made {
                Ok((path, bytes, size)) => {
                    files.insert(path.clone(), bytes);
                    (*src, *w, *h) = (path, size.0, size.1);
                }
                Err(message) => {
                    *block = Block::Error { message };
                    // an error has no number; the figures after it keep theirs
                    row.number.clear();
                }
            }
        }
        files
    }

    fn diagram(&self, source: &str) -> Result<Picture, String> {
        let style = &self.style.diagram;
        let font = diagram::css_families(&style.fonts);
        let on_white;
        let colours = if self.white {
            on_white = Colours {
                page: "#ffffff".into(),
                ..self.colours().clone()
            };
            &on_white
        } else {
            self.colours()
        };
        let (svg, w, h) = diagram::svg(source, colours, &font)?;
        let (w, h) = (w as f64, h as f64);
        let fw = w.min(self.max_figure_width() as f64);
        // the outline is px of the page; the SVG is drawn at fw / w of its size
        let svg = if style.hairline && self.settings.embolden > 0.0 {
            diagram::outlined(&svg, self.settings.embolden * w / fw, &self.colours().text)
        } else {
            svg
        };
        let path = format!("/d-{}.svg", sha1_hex(svg.as_bytes()));
        Ok((path, svg.into_bytes(), (fw, h * fw / w)))
    }

    /// Names a row's images: a hash of everything that decides how they look.
    pub fn key(&self, r: &Row) -> String {
        // an image file can change under the same path
        let mut extra = match &r.data {
            RowData::Block(Block::Figure { src, .. }) => std::fs::metadata(src)
                .map(|m| {
                    let ms = m
                        .modified()
                        .ok()
                        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                        .map_or(0, |d| d.as_millis());
                    format!("{}:{ms}", m.len())
                })
                .unwrap_or_default(),
            // the abstract is set unlike the paragraph it is
            _ if r.lead => "lead".to_string(),
            _ => String::new(),
        };
        // a style may draw the number, so a row whose number changes is set again
        for n in &r.number {
            extra.push_str(&format!("#{n}"));
        }
        format!("t{}", hash16(&[&self.looks, &js_json(&r.data), &extra]))
    }

    /// Names the block a row shows, whatever it looks like: a hash of its content.
    pub fn id(&self, r: &Row) -> String {
        format!("x{}", hash16(&[&js_json(&r.data)]))
    }

    /// What every page starts from: the built-in house (for the context it builds), the
    /// active style as `s`, the context `ctx` of the pane's values, and the style's set
    /// and show rules. `theme_path` is the path of the syntax theme (the text of
    /// `tm_theme()`), absolute from the compiler's root.
    pub fn preamble(&self, theme_path: &str) -> String {
        self.preamble_of(theme_path, false)
    }

    /// The preamble of a document set on pages one after the other (a PDF):
    /// as `preamble`, with `paged: true` in the context, which tells a style
    /// that a block may be broken over two pages.
    fn preamble_of(&self, theme_path: &str, paged: bool) -> String {
        let paged = if paged { ", paged: true" } else { "" };
        let Settings {
            dark,
            compact,
            justify,
            ..
        } = self.settings;
        [
            format!("#import {} as house", str(&self.style.house_path())),
            format!("#import {} as s", str(&self.style.entry)),
            format!(
                "#let ctx = (house.stet-context)(dictionary(s), (page: {}, width: {}, wide: {}, size: {}, dark: {dark}, compact: {compact}, justify: {justify}, embolden: {}, scale: {}{paged}))",
                js_num(self.w),
                js_num(self.col),
                js_num(self.wide),
                js_num(self.base),
                js_num(self.settings.embolden),
                js_num(self.settings.scale),
            ),
            format!("#show: s.setup.with(ctx, {})", str(theme_path)),
        ]
        .join("\n")
    }

    /// The phone's bar as a page of its own, `w` × `h` logical px, and its
    /// key: `buttons` are (label, width in logical px, lit), left to right.
    /// The key covers what decides the bar's look and nothing else, so one
    /// look is typeset once.
    pub fn bar(&self, buttons: &[(&str, f64, bool)], w: f64, h: f64) -> (String, String) {
        let items: Vec<String> = buttons
            .iter()
            .map(|(label, width, lit)| {
                format!(
                    "(label: {}, width: {}, lit: {lit})",
                    str(label),
                    js_num(*width)
                )
            })
            .collect();
        // a trailing comma keeps an array of one an array
        let items = format!("({},)", items.join(", "));
        let source = format!(
            "#page(width: {}, height: {}, margin: 0pt, s.bar(ctx, {items}))",
            px(w),
            px(h)
        );
        let key = format!(
            "b{}",
            hash16(&[&self.looks, &js_num(w), &js_num(h), &items])
        );
        (key, source)
    }

    /// The whole document as one Typst source, for a PDF: `rows` one after
    /// the other on pages of `layout`, each with the style's gap below it. A
    /// heading stays with the row after it. `title` is the PDF's.
    pub fn document(&self, rows: &[Row], layout: &Layout, title: &str, theme_path: &str) -> String {
        let mut page = format!(
            "width: {}, height: {}, margin: (x: {}, y: {})",
            px(layout.page_w),
            px(layout.page_h),
            px((layout.page_w - self.w) / 2.0),
            px(layout.margin_y),
        );
        if layout.white {
            page.push_str(", fill: white");
        }
        if layout.numbers {
            page.push_str(
                ", footer: context align(center, text(font: ctx.fonts.body, size: (house.px)((house.small)(ctx)), fill: ctx.colours.muted, str(counter(page).get().first())))",
            );
        }
        let mut out = vec![
            format!("#set document(title: {})", str(title)),
            self.preamble_of(theme_path, true),
            format!("#set page({page})"),
        ];
        for r in rows {
            let side = (self.w - if r.wide { self.wide } else { self.col }) / 2.0;
            out.push(format!(
                "#block(width: 100%, above: 0pt, below: s.gap(ctx, {}), sticky: {}, pad(x: {}, {}))",
                str(kind(r)),
                kind(r) == "heading",
                px(side),
                self.row_expr(r)
            ));
        }
        out.join("\n")
    }

    /// One row as a page of its own, as tall as its content plus the gap below it,
    /// which the style gives for the row's kind.
    pub fn page(&self, r: &Row) -> String {
        let side = (self.w - if r.wide { self.wide } else { self.col }) / 2.0;
        format!(
            "#page(width: {}, height: auto, margin: (left: {}, right: {}, top: 0pt, bottom: s.gap(ctx, {})), {})",
            px(self.w),
            px(side),
            px(side),
            str(kind(r)),
            self.row_expr(r)
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::style;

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

    fn para(t: &str) -> Block {
        let span = Span {
            t: t.to_string(),
            ..Span::default()
        };
        Block::Flow {
            flow: Flow::Para { spans: vec![span] },
            notes: vec![],
        }
    }

    fn row(t: &Typesetter, b: Block) -> Row {
        t.rows(&[b]).remove(0)
    }

    fn typesetter() -> Typesetter {
        Typesetter::new(settings(), style::builtin("house").unwrap())
    }

    #[test]
    fn the_paper_is_what_is_asked_for_or_the_locales() {
        let paper = |vars: &[(&str, &str)]| {
            Paper::from_vars(|k| {
                vars.iter()
                    .find(|(n, _)| *n == k)
                    .map(|(_, v)| v.to_string())
            })
        };
        assert_eq!(
            paper(&[("STET_PAPER", "a4"), ("LANG", "en_US.UTF-8")]),
            Paper::A4
        );
        assert_eq!(
            paper(&[("STET_PAPER", "Letter"), ("LANG", "en_GB.UTF-8")]),
            Paper::Letter
        );
        assert_eq!(paper(&[("LANG", "en_GB.UTF-8")]), Paper::A4);
        assert_eq!(paper(&[("LANG", "en_US.UTF-8")]), Paper::Letter);
        assert_eq!(paper(&[("LANG", "fr_CA")]), Paper::Letter);
        // any other value is the unset case; LC_ALL comes before LANG
        assert_eq!(
            paper(&[("STET_PAPER", "legal"), ("LANG", "es_MX.UTF-8")]),
            Paper::Letter
        );
        assert_eq!(
            paper(&[("LC_ALL", "de_DE.UTF-8"), ("LANG", "en_US.UTF-8")]),
            Paper::A4
        );
        assert_eq!(paper(&[]), Paper::A4);
        assert_eq!(paper(&[("LANG", "C")]), Paper::A4);
    }

    #[test]
    fn a_print_pdfs_diagram_is_on_white() {
        let blocks = crate::doc::parse(
            "```mermaid\nflowchart LR\n  A[Start] --> B[End]\n```\n",
            std::path::Path::new("/"),
        );
        let svg_of = |t: &Typesetter| {
            let mut rows = t.rows(&blocks);
            let files = t.prepare(&mut rows);
            String::from_utf8(files.into_values().next().expect("a diagram")).unwrap()
        };
        let house = style::builtin("house").unwrap();
        let page = house.colours(false).page.to_lowercase();
        let pane = Typesetter::new(settings(), house.clone());
        assert!(svg_of(&pane).to_lowercase().contains(&page));
        let print = Layout::print(Paper::A4).typesetter(&settings(), house.clone());
        let svg = svg_of(&print).to_lowercase();
        assert!(!svg.contains(&page) && svg.contains("#ffffff"), "{svg}");
        // the phone's pages keep the style's paper
        let phone = Layout::phone(550.0, 990.0).typesetter(&settings(), house);
        assert!(svg_of(&phone).to_lowercase().contains(&page));
    }

    #[test]
    fn a_document_is_its_rows_on_the_layouts_pages() {
        let print = Layout::print(Paper::Letter);
        let t = Typesetter::new(
            print.settings(&settings()),
            style::builtin("house").unwrap(),
        );
        let rows = t.rows(&[
            Block::Heading {
                depth: 2,
                text: "One".into(),
                todo: None,
            },
            para("Text."),
        ]);
        let source = t.document(&rows, &print, "A \"title\"", "/theme");
        let lines: Vec<&str> = source.lines().collect();
        assert_eq!(lines[0], "#set document(title: \"A \\\"title\\\"\")");
        assert!(
            source.contains("dark: false")
                && source.contains("embolden: 0, ")
                && source.contains("paged: true")
        );
        let page = lines.iter().find(|l| l.starts_with("#set page(")).unwrap();
        assert!(page.starts_with("#set page(width: 612pt, height: 792pt, margin: (x: 72pt, y: 72pt), fill: white, footer: "), "{page}");
        let blocks: Vec<&&str> = lines.iter().filter(|l| l.starts_with("#block(")).collect();
        assert_eq!(blocks.len(), 2);
        assert!(
            blocks[0].contains("below: s.gap(ctx, \"heading\"), sticky: true")
                && blocks[0].contains("s.heading(ctx")
        );
        assert!(blocks[1].contains("sticky: false"));
        // the phone's pages: the pane's, in its mode, with no foot
        let phone = Layout::phone(550.0, 990.0);
        let pane = Settings {
            w: 525,
            dark: true,
            size: 26.0,
            margin: false,
            ..settings()
        };
        let t = Typesetter::new(phone.settings(&pane), style::builtin("house").unwrap());
        let source = t.document(&rows, &phone, "t", "/theme");
        assert!(
            source.contains(
                "#set page(width: 412.5pt, height: 742.5pt, margin: (x: 9.375pt, y: 18pt))"
            ),
            "{source}"
        );
        assert!(source.contains("size: 26, dark: true"));
        // the pane's own preamble says nothing of pages
        assert!(!t.preamble("/theme").contains("paged"));
    }

    #[test]
    fn a_page_is_a_call_of_the_style() {
        let t = typesetter();
        let page = t.page(&row(&t, para("text")));
        assert!(
            page.contains("s.paragraph(ctx, ")
                && page.contains("bottom: s.gap(ctx, \"paragraph\")")
        );
        for drawn in ["rgb(", "font:", "top-edge", "size:"] {
            assert!(!page.contains(drawn), "{drawn} is the style's to say");
        }
        assert!(t.preamble("/t").starts_with(
            "#import \"/stet-style/house.typ\" as house\n#import \"/stet-style/house.typ\" as s\n"
        ));
        let tufte = Typesetter::new(settings(), style::builtin("tufte").unwrap());
        assert!(tufte.preamble("/t").starts_with(
            "#import \"/stet-style/house.typ\" as house\n#import \"/stet-style/tufte.typ\" as s\n"
        ));
    }

    /// The code theme is in the style's colours, and is named for it.
    #[test]
    fn the_code_theme_is_the_styles() {
        let theme = typesetter().tm_theme();
        assert!(theme.contains("#0031a9") && theme.contains("#efe9dd"));
        assert!(theme.contains("<key>name</key><string>house</string>"));
        let dark = with(Settings {
            dark: true,
            ..settings()
        });
        assert!(dark.tm_theme().contains("#79a8ff") && dark.tm_theme().contains("#1d2235"));
        assert_eq!(dark.colours().page, "#0d0e1c");
    }

    /// The sample has a row of every kind but the diagram, which stet draws itself.
    #[test]
    fn the_sample_has_every_kind_of_row() {
        let t = typesetter();
        let rows = t.rows(&sample());
        let kinds: std::collections::BTreeSet<&str> = rows.iter().map(kind).collect();
        let all = [
            "abstract",
            "code",
            "epigraph",
            "error",
            "figure",
            "heading",
            "list",
            "note",
            "notes-heading",
            "paragraph",
            "quote",
            "rule",
            "subtitle",
            "table",
            "task-list",
            "title",
        ];
        assert_eq!(kinds.into_iter().collect::<Vec<_>>(), all);
        let pages: String = rows.iter().map(|r| t.page(r)).collect();
        for drawn in [
            "level: 3",
            "todo: \"TODO\"",
            "ordered: true",
            "s.link-span(",
            "s.struck-span(",
            "s.code-span(",
            "strong(",
            "emph(",
            SAMPLE_SVG.0,
        ] {
            assert!(pages.contains(drawn), "{drawn}");
        }
    }

    #[test]
    fn nested_text_is_drawn_by_generated_calls() {
        let t = typesetter();
        let rows = t.rows(&parse(
            "# T\n\nabs\n\n- item\n\n> quoted\n\n| a |\n|---|\n| b |\n",
        ));
        let pages: Vec<String> = rows.iter().map(|r| t.page(r)).collect();
        assert!(pages[1].contains("s.abstract(ctx, s.paragraph(ctx, "));
        assert!(
            pages[2].contains("s.list(ctx, ")
                && pages[2].contains("s.flow(ctx, (s.paragraph(ctx, ")
        );
        assert!(pages[3].contains("s.quote(ctx, s.flow(ctx, (s.paragraph(ctx, "));
        assert_eq!(pages[4].matches("s.paragraph(ctx, ").count(), 2);
    }

    #[test]
    fn the_key_follows_the_style() {
        let key = |name| {
            let t = Typesetter::new(settings(), style::builtin(name).unwrap());
            t.key(&row(&t, para("x")))
        };
        assert_ne!(key("house"), key("tufte"));
    }

    fn with(settings: Settings) -> Typesetter {
        Typesetter::new(settings, style::builtin("house").unwrap())
    }

    fn parse(src: &str) -> Vec<Block> {
        crate::doc::parse(src, std::path::Path::new("."))
    }

    fn leads(src: &str) -> Vec<bool> {
        let rows = typesetter().rows(&parse(src));
        rows.iter().map(|r| r.lead).collect()
    }

    fn numbers(src: &str) -> Vec<Vec<u32>> {
        let rows = typesetter().rows(&parse(src));
        rows.iter().map(|r| r.number.clone()).collect()
    }

    #[test]
    fn headings_carry_their_path() {
        assert_eq!(
            numbers("# T\n\n## A\n\n### a\n\n## B\n\n### b\n\n### c\n"),
            [vec![], vec![1], vec![1, 1], vec![2], vec![2, 1], vec![2, 2]]
        );
        // a level skipped is 0
        assert_eq!(numbers("### early\n\n## A\n"), [vec![0, 1], vec![1]]);
    }

    #[test]
    fn a_new_section_rekeys_the_headings_after_it_and_no_id() {
        let t = typesetter();
        let (a, b) = (
            t.rows(&parse("## A\n\n## B\n")),
            t.rows(&parse("## New\n\n## A\n\n## B\n")),
        );
        assert_ne!(t.key(&a[1]), t.key(&b[2])); // B was 2, is 3
        assert_eq!(t.id(&a[1]), t.id(&b[2]));
        assert!(t.page(&b[2]).contains("number: (3,)"));
        assert!(
            t.page(&t.rows(&parse("## A\n\n### a\n"))[1])
                .contains("number: (1, 1)")
        );
    }

    #[test]
    fn the_first_paragraph_after_the_title_is_the_abstract() {
        assert_eq!(
            leads("# T\n\nabs\n\nbody\n\n## H\n\nmore\n"),
            [false, true, false, false, false]
        );
        assert_eq!(
            leads("# T\n\n*by me*\n\nabs\n\n## H\n"),
            [false, false, true, false]
        );
    }

    #[test]
    fn nothing_else_is_an_abstract() {
        assert!(!leads("# T\n\n## H\n\npara\n").contains(&true)); // under a heading
        assert!(!leads("# T\n\n- a list\n\npara\n").contains(&true)); // not first
        assert!(!leads("para\n\n## H\n").contains(&true)); // no title
    }

    #[test]
    fn the_abstract_keeps_its_id_and_gets_its_own_key_and_label() {
        let t = typesetter();
        let rows = t.rows(&parse("# T\n\nabs\n"));
        let plain = Row {
            lead: false,
            ..rows[1].clone()
        };
        assert_eq!(t.id(&rows[1]), t.id(&plain));
        assert_ne!(t.key(&rows[1]), t.key(&plain));
        assert!(t.page(&rows[1]).contains("s.abstract("));
        assert!(!t.page(&plain).contains("s.abstract("));
    }

    /// A path breaks after its `/` and `-`, so it does not take the room of a column whose
    /// words cannot break.
    #[test]
    fn a_path_in_a_table_breaks_at_its_slashes() {
        let t = typesetter();
        let path = "`domains/api_platform/apps/apis/lambo-smart-edge-ratelimit-tracker`";
        let md =
            format!("| Repos | Tooling | Notes |\n|---|---|---|\n| {path} | OpenSpec | {path} |\n");
        let rows = t.rows(&crate::doc::parse(&md, Path::new("/")));
        let page = t.page(&rows[0]);
        let at = page.find("columns: (").unwrap() + "columns: (".len();
        let widths: Vec<f64> = page[at..page[at..].find(')').unwrap() + at]
            .split(", ")
            .map(|w| w.parse().unwrap())
            .collect();
        // "OpenSpec" as the widths count it: 8 characters of 0.6 of the body, and the padding
        let openspec = (8.0 * 0.6 * t.base).ceil() + 2.0 * round(t.base * 0.4) + 4.0;
        assert!(widths[1] >= openspec, "{widths:?} {openspec}");
    }

    /// The text column and a table's room, in logical px.
    fn measure(w: u32, margin: bool) -> (f64, f64) {
        let s = Settings {
            w,
            margin,
            ..settings()
        };
        let t = Typesetter::new(s, style::builtin("house").unwrap());
        (t.col, t.wide)
    }

    #[test]
    fn the_phones_page_has_no_margin_of_its_own() {
        // the phone's page, 42 columns of 25 px at scale 2: its whole width
        assert_eq!(measure(525, false), (525.0, 525.0));
        // with a margin: 2.5% of it a side, 10 px at least
        assert_eq!(measure(525, true), (499.0, 499.0));
        assert_eq!(measure(400, true), (380.0, 380.0));
        // a wide page keeps its measure either way: 38 and 56 times the body size
        assert_eq!(measure(2376, true), (684.0, 1008.0));
        assert_eq!(measure(2376, false), (684.0, 1008.0));
        // the page is set with no side when its column fills it
        let s = Settings {
            w: 525,
            margin: false,
            ..settings()
        };
        let t = Typesetter::new(s, style::builtin("house").unwrap());
        let page = t.page(&row(&t, para("text")));
        assert!(page.contains("margin: (left: 0pt, right: 0pt,"), "{page}");
    }

    #[test]
    fn the_bar_is_a_page_of_the_styles_bar() {
        let t = typesetter();
        let five = [
            ("↑", 100.0, false),
            ("↓", 112.5, false),
            ("quote", 112.5, false),
            ("note", 112.5, false),
            ("outline", 112.5, false),
        ];
        let (key, source) = t.bar(&five, 550.0, 27.5);
        assert!(key.starts_with('b') && key.len() == 17, "{key}");
        assert!(
            source.starts_with("#page(width: 412.5pt, height: 20.625pt, margin: 0pt, s.bar(ctx, (")
        );
        assert!(
            source.contains(r#"(label: "quote", width: 112.5, lit: false)"#),
            "{source}"
        );
        // the same look, the same key; a lit outline, another width or style, another
        assert_eq!(t.bar(&five, 550.0, 27.5).0, key);
        let mut lit = five;
        lit[4].2 = true;
        assert!(
            t.bar(&lit, 550.0, 27.5)
                .1
                .contains(r#"(label: "outline", width: 112.5, lit: true)"#)
        );
        assert_ne!(t.bar(&lit, 550.0, 27.5).0, key);
        assert_ne!(t.bar(&five, 562.5, 27.5).0, key);
        let tufte = Typesetter::new(settings(), style::builtin("tufte").unwrap());
        assert_ne!(tufte.bar(&five, 550.0, 27.5).0, key);
        // a bar is not a row: no row's key is a bar's
        assert!(t.key(&row(&t, para("text"))).starts_with('t'));
        // an array of one is still an array
        assert!(
            t.bar(&[("send", 225.0, false)], 225.0, 27.5)
                .1
                .contains("lit: false),))")
        );
    }

    #[test]
    fn key_changes_with_width_not_height() {
        let key = |s: Settings| {
            let t = Typesetter::new(s, style::builtin("house").unwrap());
            t.key(&row(&t, para("text")))
        };
        let base = key(settings());
        assert_eq!(base.len(), 17);
        assert!(base.starts_with('t'));
        assert_ne!(
            base,
            key(Settings {
                w: 801,
                ..settings()
            })
        );
        assert_ne!(
            base,
            key(Settings {
                margin: false,
                ..settings()
            })
        );
        assert_ne!(
            base,
            key(Settings {
                scale: 1.0,
                ..settings()
            })
        );
        assert_ne!(
            base,
            key(Settings {
                split_h: 592,
                ..settings()
            })
        );
        // The pane's height is no part of the settings: two panes of different heights
        // that cut pieces at the same `split_h` have the same settings, and so the same key.
        assert_eq!(
            base,
            key(Settings::from_vars(800, 600, 2.0, Device::Mac, |_| None))
        );
    }

    #[test]
    fn page_ignores_piece_height() {
        let (a, b) = (
            typesetter(),
            with(Settings {
                split_h: 64,
                ..settings()
            }),
        );
        let r = row(&a, para("text"));
        assert_eq!(a.page(&r), b.page(&r));
    }

    #[test]
    fn id_ignores_settings() {
        let (a, b) = (
            typesetter(),
            with(Settings {
                w: 801,
                dark: true,
                ..settings()
            }),
        );
        let (ra, rb) = (row(&a, para("text")), row(&b, para("text")));
        assert_eq!(a.id(&ra), b.id(&rb));
        assert!(a.id(&ra).starts_with('x'));
        assert_eq!(a.id(&ra).len(), 17);
        assert_ne!(a.id(&ra), a.id(&row(&a, para("other"))));
        assert_ne!(a.id(&ra)[1..], a.key(&ra)[1..]);
    }

    #[test]
    fn key_follows_a_figure_file() {
        let dir = std::env::temp_dir().join(format!("stet-typeset-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("a.png");
        std::fs::write(&file, b"one").unwrap();
        let t = typesetter();
        let r = row(
            &t,
            Block::Figure {
                src: file.to_str().unwrap().to_string(),
                w: 320.0,
                h: 200.0,
                caption: None,
                caption_bare: None,
                notes: vec![],
                diagram: false,
                source: None,
            },
        );
        let (key, id) = (t.key(&r), t.id(&r));
        std::fs::write(&file, b"longer").unwrap();
        assert_ne!(key, t.key(&r));
        assert_eq!(id, t.id(&r));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    fn figure(src: &str, diagram: Option<&str>) -> Block {
        Block::Figure {
            src: src.to_string(),
            w: if diagram.is_some() { 0.0 } else { 320.0 },
            h: if diagram.is_some() { 0.0 } else { 200.0 },
            caption: None,
            caption_bare: None,
            notes: vec![],
            diagram: diagram.is_some(),
            source: diagram.map(str::to_string),
        }
    }

    fn error_of(r: &Row) -> &str {
        match &r.data {
            RowData::Block(Block::Error { message }) => message,
            other => panic!("no error: {other:?}"),
        }
    }

    #[test]
    fn figures_carry_their_ordinal_and_the_rest_no_number() {
        let t = typesetter();
        let blocks = [
            para("text"),
            figure("/nowhere/stet-no-such.png", None),
            figure("", Some("flowchart TD\n A --> B")),
            figure("/nowhere/b.png", None),
            para("more"),
        ];
        let mut rows = t.rows(&blocks);
        let of = |rows: &[Row]| rows.iter().map(|r| r.number.clone()).collect::<Vec<_>>();
        assert_eq!(of(&rows), [vec![], vec![1], vec![2], vec![3], vec![]]);
        assert!(t.page(&rows[1]).contains("s.figure(ctx, number: (1,), "));
        assert!(t.page(&rows[2]).contains("s.diagram(ctx, number: (2,), "));
        // the ordinal is in the key and not in the id
        let alone = t.rows(&blocks[3..4]);
        assert_eq!(alone[0].number, [1]);
        assert_ne!(t.key(&rows[3]), t.key(&alone[0]));
        assert_eq!(t.id(&rows[3]), t.id(&alone[0]));
        // a picture that cannot be had is an error, which has no number; the
        // diagram after it keeps its own
        t.prepare(&mut rows);
        assert_eq!(
            error_of(&rows[1]),
            "image not found: /nowhere/stet-no-such.png"
        );
        assert_eq!(of(&rows), [vec![], vec![], vec![2], vec![], vec![]]);
    }

    #[test]
    fn prepare_does_not_fetch() {
        let t = typesetter();
        let mut rows = [
            row(&t, figure("https://example.com/a.png", None)),
            row(&t, figure("/nowhere/stet-no-such.png", None)),
            row(&t, figure("", Some("flowchart TD\n A["))),
            row(&t, para("text")),
        ];
        let text = rows[3].clone();
        let files = t.prepare(&mut rows);
        assert!(files.is_empty(), "{:?}", files.keys());
        assert_eq!(
            error_of(&rows[0]),
            "remote image not fetched: https://example.com/a.png"
        );
        assert_eq!(
            error_of(&rows[1]),
            "image not found: /nowhere/stet-no-such.png"
        );
        assert_eq!(error_of(&rows[2]), "mermaid: unclosed shape: A[");
        assert_eq!(rows[3], text);
    }

    #[test]
    fn prepare_draws_a_diagram_in_the_styles_colours() {
        let source = "flowchart LR\n A[One] --> B[Two] --> C[Three] --> D[Four] --> E[Five] --> F[Six] --> G[Seven] --> H[Eight]";
        let mut seen = Vec::new();
        for dark in [false, true] {
            let t = with(Settings { dark, ..settings() });
            let mut rows = [row(&t, figure("", Some(source)))];
            let before = t.key(&rows[0]);
            let files = t.prepare(&mut rows);
            let RowData::Block(Block::Figure { src, w, h, .. }) = &rows[0].data else {
                panic!("no figure: {:?}", rows[0])
            };
            // too wide for the column: scaled to the widest a figure may be
            assert_eq!(*w, t.max_figure_width() as f64);
            assert!(*h > 0.0 && *h < *w, "{w} x {h}");
            let svg = std::str::from_utf8(&files[src]).unwrap();
            assert!(svg.contains(&t.colours().text), "{svg}");
            assert!(t.page(&rows[0]).contains(&format!("image({}", str(src))));
            assert!(!t.page(&rows[0]).contains("NaN"));
            assert_ne!(before, t.key(&rows[0]));
            seen.push(src.clone());
        }
        // the name follows the picture
        assert_ne!(seen[0], seen[1]);
    }

    #[test]
    fn prepare_reads_an_image_file() {
        let dir = std::env::temp_dir().join(format!("stet-prepare-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        // no extension: what it is comes from its bytes
        let file = dir.join("picture");
        std::fs::write(&file, b"\x89PNG one").unwrap();
        let t = typesetter();
        let fresh = || [row(&t, figure(file.to_str().unwrap(), None))];
        let mut rows = fresh();
        let files = t.prepare(&mut rows);
        let RowData::Block(Block::Figure { src, w, h, .. }) = &rows[0].data else {
            panic!("no figure: {:?}", rows[0])
        };
        assert!(src.starts_with("/i-") && src.ends_with(".png"), "{src}");
        assert_eq!(files[src], b"\x89PNG one");
        assert_eq!((*w, *h), (320.0, 200.0));
        // the key follows the file's bytes
        let key = t.key(&rows[0]);
        std::fs::write(&file, b"\x89PNG two").unwrap();
        let mut again = fresh();
        t.prepare(&mut again);
        assert_ne!(key, t.key(&again[0]));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn json_numbers_as_javascript() {
        let fig = Block::Figure {
            src: "a.png".into(),
            w: 320.0,
            h: 200.5,
            caption: None,
            caption_bare: None,
            notes: vec![],
            diagram: false,
            source: None,
        };
        assert_eq!(
            js_json(&RowData::Block(fig)),
            r#"{"kind":"figure","src":"a.png","w":320,"h":200.5,"notes":[]}"#
        );
        assert_eq!(js_json(&RowData::NotesHeading), r#""notes""#);
        let note = Note {
            n: 3,
            spans: vec![],
        };
        assert_eq!(js_json(&RowData::Note(note)), r#"{"n":3,"spans":[]}"#);
        assert_eq!(js_num(-0.0), "0");
        assert_eq!(js_num(0.1), "0.1");
        assert_eq!(js_num(1e21), "1e+21");
        assert_eq!(js_num(1.5e-7), "1.5e-7");
        assert_eq!(js_num(123456789012345680000.0), "123456789012345680000");
        let t = typesetter();
        assert_eq!(
            t.looks,
            format!(
                r#"["rs-7",800,false,"{}",false,18,false,2,0.3,600,true]"#,
                t.style().hash
            )
        );
    }

    #[test]
    fn rounds_as_math_round() {
        assert_eq!(round(2.5), 3.0);
        assert_eq!(round(-2.5), -2.0);
        assert_eq!(round(-2.6), -3.0);
        assert_eq!(round(0.49999999999999994), 0.0);
    }

    // Each expected string is what typst-source.ts `breakable` gives under bun.
    #[test]
    fn breakable_as_the_typescript() {
        let z = |s: &str| s.replace('|', "\u{200B}");
        assert_eq!(
            breakable("short/path.rs and words"),
            "short/path.rs and words"
        );
        assert_eq!(
            breakable("src/some_module/file.rs"),
            z("src/|some_|module/|file.|rs")
        );
        // nothing follows the last run of punctuation, and a run takes one break
        assert_eq!(
            breakable("aaaaaaaa//bbbbbbbb.."),
            z("aaaaaaaa//|bbbbbbbb..")
        );
        // 28 letters or more break anywhere; 27 do not
        assert_eq!(breakable(&"a".repeat(27)), "a".repeat(27));
        assert_eq!(breakable(&"a".repeat(28)), z(&vec!["a"; 28].join("|")));
        // lengths are UTF-16 units: 14 emoji are 28 of them, and break between characters
        assert_eq!(breakable(&"😀".repeat(8)), "😀".repeat(8));
        assert_eq!(breakable(&"😀".repeat(14)), z(&vec!["😀"; 14].join("|")));
        // a no-break space ends a token, as \s does in JavaScript
        let nbsp = format!("{}\u{a0}{}", "a".repeat(17), "b".repeat(17));
        assert_eq!(breakable(&nbsp), nbsp);
    }

    #[test]
    fn settings_from_the_environment() {
        let var = |k: &str| match k {
            "STET_DARK" => Some("1".to_string()),
            "STET_DENSITY" => Some("compact".to_string()),
            "STET_SIZE" => Some("20".to_string()),
            "STET_EMBOLDEN" => Some("0".to_string()),
            _ => None,
        };
        let s = Settings::from_vars(640, 480, 1.0, Device::Mac, var);
        let want = Settings {
            w: 640,
            split_h: 480,
            scale: 1.0,
            dark: true,
            compact: true,
            justify: false,
            size: 20.0,
            embolden: 0.0,
            margin: true,
        };
        assert_eq!(s, want);
        assert_eq!(
            Settings::from_vars(800, 600, 2.0, Device::Mac, |_| None),
            settings()
        );
    }

    #[test]
    fn a_subtitle_in_two_lines_is_set_as_one() {
        let t = typesetter();
        let two = Block::Subtitle {
            text: "A subtitle\nin two lines".to_string(),
        };
        let one = Block::Subtitle {
            text: "A subtitle in two lines".to_string(),
        };
        let page = |b: &Block| {
            let rows = t.rows(&[Block::Title { text: "T".into() }, b.clone()]);
            t.page(&rows[1])
        };
        assert!(page(&two).contains("s.subtitle(ctx, "), "{}", page(&two));
        assert_eq!(page(&two), page(&one));
        assert!(!page(&two).contains("\\n"), "{}", page(&two));
        assert_eq!(
            unwrapped("A subtitle\nin two lines"),
            "A subtitle in two lines"
        );
        // a hard break stays one
        assert_eq!(
            unwrapped("A subtitle  \nin two\\\nlines\n"),
            "A subtitle\nin two\nlines"
        );
    }

    #[test]
    fn the_body_size_is_the_devices_unless_stet_size_says() {
        let size = |device, v: Option<&str>| {
            let v = v.map(str::to_string);
            let var = |k: &str| if k == "STET_SIZE" { v.clone() } else { None };
            Settings::from_vars(640, 480, 2.0, device, var).size
        };
        // nothing set: 18 px on the Mac, 26 on the phone
        assert_eq!(size(Device::Mac, None), 18.0);
        assert_eq!(size(Device::Phone, None), 26.0);
        // STET_SIZE is the size on both
        assert_eq!(size(Device::Mac, Some(" 20 ")), 20.0);
        assert_eq!(size(Device::Phone, Some("20")), 20.0);
        // no number keeps the device's default, and an empty value is 0
        assert_eq!(size(Device::Mac, Some("big")), 18.0);
        assert_eq!(size(Device::Phone, Some("big")), 26.0);
        assert_eq!(size(Device::Mac, Some("")), 0.0);
        assert_eq!(size(Device::Phone, Some("  ")), 0.0);
    }

    #[test]
    fn the_phones_page_has_no_margin_and_the_macs_has() {
        let margin = |device| Settings::from_vars(640, 480, 2.0, device, |_| None).margin;
        assert!(margin(Device::Mac));
        assert!(!margin(Device::Phone));
    }
}

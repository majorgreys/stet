//! Turns a markdown file into blocks: text chunks with the notes they reference, figures,
//! and the title and subtitle. A port of `doc.ts`, which reads marked's tokens; where
//! pulldown-cmark sees the source differently from marked, this follows marked.
use std::collections::HashMap;
use std::ops::Range;
use std::path::Path;
use std::sync::LazyLock;

use pulldown_cmark::{Alignment, CodeBlockKind, Event, LinkType, Options, Parser, Tag, TagEnd};
use regex::{Captures, Regex};
use serde::{Deserialize, Serialize};

fn is_false(b: &bool) -> bool {
    !*b
}

/// Inline text as styled spans: one run per change of style or link.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Span {
    pub t: String,
    #[serde(default, skip_serializing_if = "is_false")]
    pub b: bool,
    #[serde(default, skip_serializing_if = "is_false")]
    pub i: bool,
    #[serde(default, skip_serializing_if = "is_false")]
    pub code: bool,
    #[serde(default, skip_serializing_if = "is_false")]
    pub s: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub href: Option<String>,
    #[serde(default, skip_serializing_if = "is_false")]
    pub note: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Note {
    pub n: u32,
    pub spans: Vec<Span>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Align {
    Left,
    Right,
    Center,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct ListItem {
    #[serde(default, skip_serializing_if = "is_false")]
    pub task: bool,
    /// Present on a task item only.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub done: Option<bool>,
    pub blocks: Vec<Flow>,
}

/// Flow blocks can nest (list items and callouts hold flow blocks).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum Flow {
    Para {
        spans: Vec<Span>,
    },
    List {
        ordered: bool,
        start: u64,
        items: Vec<ListItem>,
    },
    Code {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        lang: Option<String>,
        code: String,
    },
    Table {
        align: Vec<Option<Align>>,
        header: Vec<Vec<Span>>,
        rows: Vec<Vec<Vec<Span>>>,
    },
    Quote {
        blocks: Vec<Flow>,
    },
}

/// The state of an org heading; markdown headings have none.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Todo {
    #[serde(rename = "TODO")]
    Todo,
    #[serde(rename = "DONE")]
    Done,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum Block {
    Title {
        text: String,
    },
    Subtitle {
        text: String,
    },
    Heading {
        depth: u8,
        text: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        todo: Option<Todo>,
    },
    Flow {
        flow: Flow,
        notes: Vec<Note>,
    },
    Figure {
        src: String,
        w: f64,
        h: f64,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        caption: Option<String>,
        #[serde(
            default,
            rename = "captionBare",
            skip_serializing_if = "Option::is_none"
        )]
        caption_bare: Option<String>,
        notes: Vec<Note>,
        #[serde(default, skip_serializing_if = "is_false")]
        diagram: bool,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        source: Option<String>,
    },
    Error {
        message: String,
    },
    Epigraph {
        text: String,
        #[serde(default, rename = "textBare", skip_serializing_if = "Option::is_none")]
        text_bare: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        footer: Option<String>,
        notes: Vec<Note>,
    },
    Rule,
}

macro_rules! re {
    ($name:ident, $re:expr) => {
        static $name: LazyLock<Regex> = LazyLock::new(|| Regex::new($re).unwrap());
    };
}

// A footnote definition's first line; its continuation lines are found by hand (the
// TypeScript's regex looks ahead, which the regex crate does not).
re!(DEF_HEAD, r"(?m)^\[\^([^\]]+)\]:[ \t]*(.*)");
re!(DEF_JOIN, r"\n[ \t]+");
re!(REF, r"\[\^([^\]]+)\]");
re!(SOFT_BREAK, r"[ \t]*\n[ \t]*");
re!(ATX, r"^#{1,6}(?:\s|$)");
re!(ANCHOR_OPEN, r"(?i)^<a ");
re!(ANCHOR_CLOSE, r"(?i)^</a>");
re!(BR, r"(?i)^<br\s*/?>$");
re!(SUBTITLE, r"(?s)^\s*[*_][^*_].*[*_]\s*$");
re!(QUOTE_MARKER, r"(?m)^ {0,3}>[ \t]?");
re!(PARA_SPLIT, r"\n\s*\n");
re!(LINE_JOIN, r"\s*\n\s*");
re!(DASH, r"^(?:—|--|―)\s*");
re!(CAPTION, r"(?m)^%%\s*caption:\s*(.*)$");
re!(CAPTION_LINE, r"(?m)^%%\s*caption:.*\n?");
// marked's GFM bare links: a URL, or an email address.
re!(
    AUTOLINK,
    r"((?:ftp|https?)://|www\.)(?:[a-zA-Z0-9\-]+\.?)+[^\s<]*|[A-Za-z0-9._+\-]+@[a-zA-Z0-9\-_]+(?:\.[a-zA-Z0-9\-_]*[a-zA-Z0-9])+"
);
re!(ENTITY_END, r"&[a-zA-Z0-9]+;$");
re!(SVG_TAG, r"(?s)<svg\b[^>]*>");
re!(
    SVG_SIZE,
    r#"\s(width|height)\s*=\s*["']\s*([0-9.]+)(?:px)?\s*["']"#
);
re!(
    SVG_VIEWBOX,
    r#"\sviewBox\s*=\s*["']\s*[-0-9.e]+[\s,]+[-0-9.e]+[\s,]+([0-9.e]+)[\s,]+([0-9.e]+)"#
);

/// Footnote markers are real superscript digits.
pub fn sup(n: u32) -> String {
    const SUP: [char; 10] = ['⁰', '¹', '²', '³', '⁴', '⁵', '⁶', '⁷', '⁸', '⁹'];
    n.to_string()
        .bytes()
        .map(|d| SUP[(d - b'0') as usize])
        .collect()
}

fn plain(s: &str) -> String {
    s.replace(['*', '_', '`'], "").trim().to_string()
}

// ---------- footnotes ----------

/// Takes the footnote definitions out of the source. Their lines stay, empty, so that
/// later blocks keep their line numbers.
fn extract_footnotes(src: &str) -> (String, HashMap<String, String>) {
    let mut defs = HashMap::new();
    let mut body = String::with_capacity(src.len());
    let mut pos = 0;
    let blank = |b: u8| b == b' ' || b == b'\t';
    while let Some(c) = DEF_HEAD.captures_at(src, pos) {
        let head = c.get(0).unwrap();
        let mut end = head.end();
        // continuation lines: indented by two or more, or blank with an indented line after
        while src[end..].starts_with('\n') {
            let start = end + 1;
            let stop = src[start..].find('\n').map_or(src.len(), |k| start + k);
            let line = &src.as_bytes()[start..stop];
            let indent = line.iter().take_while(|&&b| blank(b)).count();
            let after = &src.as_bytes()[stop..];
            let indented_next =
                after.len() >= 3 && after[0] == b'\n' && blank(after[1]) && blank(after[2]);
            if indent >= 2 || (indent == line.len() && indented_next) {
                end = stop;
            } else {
                break;
            }
        }
        let text = &src[c.get(2).unwrap().start()..end];
        defs.insert(
            c[1].to_string(),
            DEF_JOIN.replace_all(text, " ").trim().to_string(),
        );
        body.push_str(&src[pos..head.start()]);
        body.extend(text.matches('\n').map(|_| '\n'));
        pos = end;
    }
    body.push_str(&src[pos..]);
    (body, defs)
}

/// The footnotes of the document, and the notes referenced by the block being built.
#[derive(Default)]
struct Notes {
    defs: HashMap<String, String>,
    numbers: HashMap<String, u32>,
    notes: Vec<Note>,
}

impl Notes {
    /// Footnote reference `[^id]` -> superscript number; records the note for this block.
    fn note_ref(&mut self, id: &str) -> Option<String> {
        let def = self.defs.get(id)?;
        let next = self.numbers.len() as u32 + 1;
        let n = *self.numbers.entry(id.to_string()).or_insert(next);
        if !self.notes.iter().any(|x| x.n == n) {
            let mut spans = vec![
                Span {
                    t: sup(n),
                    note: true,
                    ..Span::default()
                },
                Span {
                    t: " ".into(),
                    ..Span::default()
                },
            ];
            spans.extend(note_spans(&REF.replace_all(def, "")));
            self.notes.push(Note { n, spans });
        }
        Some(sup(n))
    }

    /// A caption or an epigraph: its text with the markers, the same without them (for
    /// quoting), and the notes.
    fn with_notes(&mut self, raw: &str) -> (String, String, Vec<Note>) {
        self.notes = Vec::new();
        let text = REF
            .replace_all(raw, |c: &Captures| {
                self.note_ref(&c[1]).unwrap_or_else(|| c[0].to_string())
            })
            .into_owned();
        let bare = REF
            .replace_all(raw, |c: &Captures| {
                if self.defs.contains_key(&c[1]) {
                    String::new()
                } else {
                    c[0].to_string()
                }
            })
            .into_owned();
        (text, bare, std::mem::take(&mut self.notes))
    }
}

/// The spans of a footnote's text: those of its first block, when that holds inline text.
fn note_spans(def: &str) -> Vec<Span> {
    let mut d = Doc::new(def, false);
    match d.ev.first() {
        Some((Event::Start(Tag::Paragraph | Tag::Heading { .. }), _)) => {
            d.i = 1;
            d.inline(&mut Notes::default(), Style::default(), "")
        }
        // a quoted note: marked hands over the quote's text unread
        Some((Event::Start(Tag::BlockQuote(_)), range)) => {
            let text = QUOTE_MARKER.replace_all(def[range.clone()].trim_end_matches('\n'), "");
            vec![Span {
                t: SOFT_BREAK.replace_all(&text, " ").into_owned(),
                ..Span::default()
            }]
        }
        _ => Vec::new(),
    }
}

// ---------- inline text ----------

#[derive(Clone, Default)]
struct Style {
    b: bool,
    i: bool,
    s: bool,
    href: Option<String>,
}

/// Spans being built: text in the style of the last span joins it.
#[derive(Default)]
struct Out(Vec<Span>);

impl Out {
    fn push(&mut self, t: &str, st: &Style, code: bool, note: bool) {
        if t.is_empty() {
            return;
        }
        if let Some(l) = self.0.last_mut()
            && l.b == st.b
            && l.i == st.i
            && l.s == st.s
            && l.href == st.href
            && l.code == code
            && l.note == note
        {
            l.t.push_str(t);
            return;
        }
        self.0.push(Span {
            t: t.to_string(),
            b: st.b,
            i: st.i,
            s: st.s,
            href: st.href.clone(),
            code,
            note,
        });
    }
}

/// What follows a callout's `>` and the one space after it, on a line that has one.
fn past_quote(prefix: &str) -> &str {
    prefix.rfind('>').map_or(prefix, |k| {
        let rest = &prefix[k + 1..];
        rest.strip_prefix([' ', '\t']).unwrap_or(rest)
    })
}

/// marked takes trailing punctuation off a bare URL, an unmatched `)` and a closing entity.
fn backpedal(mut s: &str) -> &str {
    loop {
        let before = s;
        if let Some(m) = ENTITY_END.find(s) {
            s = &s[..m.start()];
        } else if s.ends_with(')') {
            if s.matches(')').count() > s.matches('(').count() {
                s = &s[..s.len() - 1];
            }
        } else if s.ends_with(['?', '!', '.', ',', ':', ';', '*', '_', '\'', '"', '~']) {
            s = &s[..s.len() - 1];
        }
        if s == before {
            return s;
        }
    }
}

/// The bare URLs and email addresses in a run of text, with what each links to.
fn autolinks(t: &str) -> Vec<(Range<usize>, String)> {
    let mut found = Vec::new();
    for c in AUTOLINK.captures_iter(t) {
        let m = c.get(0).unwrap();
        match c.get(1).map(|p| p.as_str()) {
            None => {
                // an address may not run on into more of a word
                let more = t[m.end()..]
                    .chars()
                    .next()
                    .is_some_and(|ch| ch.is_alphanumeric() || ch == '_' || ch == '-');
                if !more {
                    found.push((m.range(), format!("mailto:{}", m.as_str())));
                }
            }
            Some(protocol) => {
                let www = protocol == "www.";
                // "www." starts a link only at the start of a word
                let before = t[..m.start()].chars().next_back();
                if www && before.is_some_and(|ch| !ch.is_whitespace() && !"*_~(".contains(ch)) {
                    continue;
                }
                let url = backpedal(m.as_str());
                if !url.is_empty() {
                    let href = if www {
                        format!("http://{url}")
                    } else {
                        url.to_string()
                    };
                    found.push((m.start()..m.start() + url.len(), href));
                }
            }
        }
    }
    found
}

/// The alt text of an image as written, from its source (`![alt](href)`): marked keeps the
/// markup in it.
fn image_alt(raw: &str) -> Option<String> {
    let inner = raw.strip_prefix("![")?;
    let (mut depth, mut escaped) = (1, false);
    for (ix, ch) in inner.char_indices() {
        match ch {
            _ if escaped => escaped = false,
            '\\' => escaped = true,
            '[' => depth += 1,
            ']' => {
                depth -= 1;
                if depth == 0 {
                    return Some(inner[..ix].replace("\\[", "[").replace("\\]", "]"));
                }
            }
            _ => {}
        }
    }
    None
}

// ---------- markdown -> blocks ----------

type Events<'a> = Vec<(Event<'a>, Range<usize>)>;

/// The events of a markdown source, and the place reached in them.
struct Doc<'a> {
    src: &'a str,
    ev: Events<'a>,
    i: usize,
    /// Whether footnote references are looked for (not inside a footnote's own text).
    refs: bool,
    /// The task marker met since the list item began.
    task: Option<bool>,
    /// How many lists and callouts deep the block being read is.
    nested: usize,
    /// Between `<a ...>` and `</a>` marked links no bare URL; an `<a>` left open stays so.
    in_anchor: bool,
    /// The list items and callouts the block being read is in, innermost last.
    within: Vec<Within>,
}

enum Within {
    Quote,
    /// A list item: where the line of its marker starts, the column its text starts at,
    /// and whether that column is counted from after a callout's `>`.
    Item {
        line: usize,
        col: usize,
        quoted: bool,
    },
}

fn block_start(e: &Event) -> bool {
    matches!(
        e,
        Event::Rule
            | Event::Start(
                Tag::Paragraph
                    | Tag::Heading { .. }
                    | Tag::BlockQuote(_)
                    | Tag::CodeBlock(_)
                    | Tag::HtmlBlock
                    | Tag::List(_)
                    | Tag::Table(_)
            )
    )
}

impl<'a> Doc<'a> {
    fn new(src: &'a str, refs: bool) -> Self {
        // Footnotes are not pulldown-cmark's: they are taken out before it reads the source.
        let options =
            Options::ENABLE_TABLES | Options::ENABLE_STRIKETHROUGH | Options::ENABLE_TASKLISTS;
        Doc {
            src,
            ev: Parser::new_ext(src, options).into_offset_iter().collect(),
            i: 0,
            refs,
            task: None,
            nested: 0,
            within: Vec::new(),
            in_anchor: false,
        }
    }

    /// Past the end of the element whose start was just consumed.
    fn skip(&mut self) {
        let mut depth = 1;
        while depth > 0 && self.i < self.ev.len() {
            match self.ev[self.i].0 {
                Event::Start(_) => depth += 1,
                Event::End(_) => depth -= 1,
                _ => {}
            }
            self.i += 1;
        }
    }

    /// To marked a checkbox makes a task only with text after it on its line.
    /// Whether the character at `at` has a backslash escaping it.
    fn escaped(&self, at: usize) -> bool {
        let before = &self.src.as_bytes()[..at];
        before.iter().rev().take_while(|&&b| b == b'\\').count() % 2 == 1
    }

    fn line_start(&self, at: usize) -> usize {
        self.src[..at].rfind('\n').map_or(0, |k| k + 1)
    }

    /// The indentation of the paragraph starting at `at`, past that of what it is in:
    /// marked keeps it as the start of the paragraph's text.
    fn lead(&self, at: usize) -> String {
        let line = self.line_start(at);
        let prefix = &self.src[line..at];
        let lead = match self.within.last() {
            None => prefix.to_string(),
            Some(Within::Quote) => {
                if prefix.contains('>') {
                    past_quote(prefix).to_string()
                } else {
                    String::new()
                }
            }
            // the first line of an item starts at its text
            Some(Within::Item { line: first, .. }) if *first == line => String::new(),
            Some(Within::Item { col, quoted, .. }) => {
                // a tab reaches the next multiple of four columns
                let mut wide = String::new();
                for ch in if *quoted { past_quote(prefix) } else { prefix }.chars() {
                    let n = if ch == '\t' { 4 - wide.len() % 4 } else { 1 };
                    wide.extend(std::iter::repeat_n(if ch == '\t' { ' ' } else { ch }, n));
                }
                wide.get(*col..).unwrap_or("").to_string()
            }
        };
        if lead.bytes().all(|b| b == b' ' || b == b'\t') {
            lead
        } else {
            String::new()
        }
    }

    fn is_task(&self, marker: &Range<usize>) -> bool {
        !self.src[marker.end..]
            .lines()
            .next()
            .unwrap_or("")
            .trim()
            .is_empty()
    }

    /// A text token as marked has it: soft line breaks become spaces, bare URLs become
    /// links, and footnote references become their numbers.
    fn text(&self, cx: &mut Notes, out: &mut Out, t: &str, st: &Style, links: bool) {
        let t = SOFT_BREAK.replace_all(t, " ");
        let mut at = 0;
        if links && st.href.is_none() {
            for (range, href) in autolinks(&t) {
                self.text_refs(cx, out, &t[at..range.start], st);
                out.push(
                    &t[range.clone()],
                    &Style {
                        href: Some(href),
                        ..st.clone()
                    },
                    false,
                    false,
                );
                at = range.end;
            }
        }
        self.text_refs(cx, out, &t[at..], st);
    }

    fn text_refs(&self, cx: &mut Notes, out: &mut Out, t: &str, st: &Style) {
        let mut at = 0;
        if self.refs {
            for c in REF.captures_iter(t) {
                let Some(mark) = cx.note_ref(&c[1]) else {
                    continue;
                };
                let m = c.get(0).unwrap();
                out.push(&t[at..m.start()], st, false, false);
                out.push(&mark, st, false, true);
                at = m.end();
            }
        }
        out.push(&t[at..], st, false, false);
    }

    /// Inline events -> spans, up to the end of the element they are in. That end is
    /// consumed, unless the text sits bare in a list item: then it stops before the next
    /// block or the item's end.
    fn inline(&mut self, cx: &mut Notes, base: Style, lead: &str) -> Vec<Span> {
        let mut out = Out::default();
        let mut styles = vec![base];
        // Adjacent text is one token to marked: it is gathered here, then read as one.
        // `lead` is the indentation marked keeps at the start of a paragraph.
        let mut run = lead.to_string();
        macro_rules! flush {
            () => {
                if !run.is_empty() {
                    self.text(cx, &mut out, &run, styles.last().unwrap(), !self.in_anchor);
                    run.clear();
                }
            };
        }
        while self.i < self.ev.len() {
            let (e, range) = self.ev[self.i].clone();
            if styles.len() == 1 && (block_start(&e) || matches!(e, Event::End(TagEnd::Item))) {
                break;
            }
            self.i += 1;
            let st = styles.last().unwrap().clone();
            match e {
                Event::Text(t) => {
                    // marked leaves a named entity as written, and decodes a numeric one
                    let raw = &self.src[range.clone()];
                    if raw.starts_with('&') && raw.ends_with(';') && *raw != *t {
                        run.push_str(if raw.starts_with("&#") && &*t != "&" {
                            &t
                        } else if raw.starts_with("&#") {
                            "&amp;"
                        } else {
                            raw
                        });
                    } else if self.escaped(range.start)
                        && t.chars().next().is_some_and(|c| c.is_ascii_punctuation())
                    {
                        // an escaped character is a token of its own: `\[^x]` is no footnote
                        flush!();
                        self.text(cx, &mut out, &t[..1], &st, false);
                        run.push_str(&t[1..]);
                    } else {
                        run.push_str(&t);
                    }
                }
                Event::SoftBreak => run.push('\n'),
                Event::HardBreak => {
                    flush!();
                    out.push("\n", &st, false, false);
                }
                Event::Code(t) => {
                    flush!();
                    out.push(&t, &st, true, false);
                }
                Event::InlineHtml(t) | Event::Html(t) => {
                    flush!();
                    if BR.is_match(t.trim()) {
                        out.push("\n", &st, false, false);
                    } else {
                        // a tag is text as written: a URL in it is no link
                        if ANCHOR_OPEN.is_match(&t) {
                            self.in_anchor = true;
                        } else if ANCHOR_CLOSE.is_match(&t) {
                            self.in_anchor = false;
                        }
                        self.text(cx, &mut out, &t, &st, false);
                    }
                }
                Event::TaskListMarker(done) if self.is_task(&range) => self.task = Some(done),
                Event::TaskListMarker(_) => run.push_str(self.src[range].trim()),
                Event::Start(Tag::Image { .. }) => {
                    flush!();
                    let alt = image_alt(&self.src[range]);
                    let from = self.i;
                    self.skip();
                    let text = alt.unwrap_or_else(|| {
                        self.ev[from..self.i]
                            .iter()
                            .filter_map(|(e, _)| {
                                if let Event::Text(t) | Event::Code(t) = e {
                                    Some(&**t)
                                } else {
                                    None
                                }
                            })
                            .collect()
                    });
                    out.push(&text, &st, false, false);
                }
                Event::Start(tag) => {
                    flush!();
                    styles.push(match tag {
                        Tag::Strong => Style { b: true, ..st },
                        Tag::Emphasis => Style { i: true, ..st },
                        Tag::Strikethrough => Style { s: true, ..st },
                        Tag::Link {
                            link_type: LinkType::Email,
                            dest_url,
                            ..
                        } if !dest_url.starts_with("mailto:") => Style {
                            href: Some(format!("mailto:{dest_url}")),
                            ..st
                        },
                        Tag::Link { dest_url, .. } => Style {
                            href: Some(dest_url.to_string()),
                            ..st
                        },
                        _ => st,
                    });
                }
                Event::End(_) => {
                    flush!();
                    styles.pop();
                    if styles.is_empty() {
                        return out.0;
                    }
                }
                _ => {}
            }
        }
        flush!();
        out.0
    }

    /// The blocks up to the end of the element they are in, which is consumed.
    fn flows(&mut self, cx: &mut Notes) -> Vec<Flow> {
        let mut blocks = Vec::new();
        while self.i < self.ev.len() {
            if let Event::End(_) = self.ev[self.i].0 {
                self.i += 1;
                break;
            }
            blocks.extend(self.flow(cx));
        }
        blocks
    }

    fn item(&mut self, cx: &mut Notes) -> ListItem {
        let mut blocks = Vec::new();
        let mut task = None;
        // Where the item's text starts, as marked counts it: the marker's column, the marker,
        // and the space after it (a tab is three; one when there is none or more than four).
        let start = self.ev[self.i - 1].1.start;
        let bytes = self.src.as_bytes();
        let marker = start + bytes[start..].iter().take_while(|&&b| b == b' ').count();
        let line = self.line_start(marker);
        let quoted = self.within.iter().any(|w| matches!(w, Within::Quote));
        let before = &self.src[line..marker];
        let outside = if quoted {
            before.len() - past_quote(before).len()
        } else {
            0
        };
        let mark = bytes[marker..]
            .iter()
            .take_while(|b| !b.is_ascii_whitespace())
            .count();
        let gap = bytes[marker + mark..]
            .iter()
            .take_while(|&&b| b == b' ' || b == b'\t');
        let indent: usize = gap.map(|&b| if b == b'\t' { 3 } else { 1 }).sum();
        let col =
            marker - line - outside + mark + if (1..=4).contains(&indent) { indent } else { 1 };
        self.within.push(Within::Item { line, col, quoted });
        while self.i < self.ev.len() {
            match &self.ev[self.i].0 {
                Event::End(_) => {
                    self.i += 1;
                    break;
                }
                Event::TaskListMarker(done) => {
                    let (done, range) = (*done, self.ev[self.i].1.clone());
                    self.i += 1;
                    if self.is_task(&range) {
                        task = Some(done);
                    } else {
                        blocks.push(Flow::Para {
                            spans: vec![Span {
                                t: self.src[range].trim().to_string(),
                                ..Span::default()
                            }],
                        });
                    }
                }
                e if block_start(e) => blocks.extend(self.flow(cx)),
                // a tight item: its text sits in it without a paragraph
                _ => blocks.push(Flow::Para {
                    spans: self.inline(cx, Style::default(), ""),
                }),
            }
            // a loose item has its marker inside its first paragraph
            task = self.task.take().or(task);
        }
        self.within.pop();
        ListItem {
            task: task.is_some(),
            done: task,
            blocks,
        }
    }

    fn cells(&mut self, cx: &mut Notes) -> Vec<Vec<Span>> {
        let mut cells = Vec::new();
        while self.i < self.ev.len() {
            self.i += 1;
            match self.ev[self.i - 1].0 {
                Event::Start(Tag::TableCell) => cells.push(self.inline(cx, Style::default(), "")),
                Event::End(_) => break,
                _ => {}
            }
        }
        cells
    }

    /// One block -> a flow block, as `flow()` in doc.ts. None for what is not shown (a
    /// rule inside a list or a callout).
    fn flow(&mut self, cx: &mut Notes) -> Option<Flow> {
        let (e, range) = self.ev[self.i].clone();
        self.i += 1;
        match e {
            Event::Start(Tag::Paragraph) => Some(Flow::Para {
                spans: self.inline(cx, Style::default(), &self.lead(range.start)),
            }),
            // only a top-level heading is a heading
            Event::Start(Tag::Heading { .. }) => Some(Flow::Para {
                spans: self.inline(
                    cx,
                    Style {
                        b: true,
                        ..Style::default()
                    },
                    "",
                ),
            }),
            Event::Start(Tag::CodeBlock(kind)) => {
                let from = self.i;
                self.skip();
                let code: String = self.ev[from..self.i]
                    .iter()
                    .filter_map(|(e, _)| {
                        if let Event::Text(t) = e {
                            Some(&**t)
                        } else {
                            None
                        }
                    })
                    .collect();
                Some(match kind {
                    CodeBlockKind::Fenced(info) => Flow::Code {
                        lang: Some(info.trim().to_string()).filter(|l| !l.is_empty()),
                        // marked's text is without the last newline, but keeps it after a blank last line
                        code: if code.ends_with("\n\n") || code == "\n" {
                            code
                        } else {
                            code.strip_suffix('\n').unwrap_or(&code).to_string()
                        },
                    },
                    CodeBlockKind::Indented => {
                        // marked keeps the last newline of top-level indented code that the
                        // next block (or the end of the file) follows with no blank line between
                        let written = self.src[..range.end].trim_end_matches('\n').len();
                        let after = self.src[written..].strip_prefix('\n');
                        let kept = self.nested == 0
                            && after.is_some_and(|rest| {
                                rest.is_empty()
                                    || !rest.lines().next().unwrap_or("").trim().is_empty()
                            });
                        Flow::Code {
                            lang: None,
                            code: code.trim_end_matches('\n').to_string()
                                + if kept { "\n" } else { "" },
                        }
                    }
                })
            }
            Event::Start(Tag::BlockQuote(_)) => {
                self.nested += 1;
                self.within.push(Within::Quote);
                let blocks = self.flows(cx);
                self.within.pop();
                self.nested -= 1;
                Some(Flow::Quote { blocks })
            }
            Event::Start(Tag::List(start)) => {
                let mut items = Vec::new();
                self.nested += 1;
                while self.i < self.ev.len() {
                    self.i += 1;
                    match self.ev[self.i - 1].0 {
                        Event::Start(Tag::Item) => items.push(self.item(cx)),
                        Event::End(_) => break,
                        _ => {}
                    }
                }
                self.nested -= 1;
                Some(Flow::List {
                    ordered: start.is_some(),
                    start: start.unwrap_or(1),
                    items,
                })
            }
            Event::Start(Tag::Table(align)) => {
                let align = align
                    .iter()
                    .map(|a| match a {
                        Alignment::None => None,
                        Alignment::Left => Some(Align::Left),
                        Alignment::Right => Some(Align::Right),
                        Alignment::Center => Some(Align::Center),
                    })
                    .collect();
                let (mut header, mut rows) = (Vec::new(), Vec::new());
                while self.i < self.ev.len() {
                    self.i += 1;
                    match self.ev[self.i - 1].0 {
                        Event::Start(Tag::TableHead) => header = self.cells(cx),
                        Event::Start(Tag::TableRow) => rows.push(self.cells(cx)),
                        Event::End(_) => break,
                        _ => {}
                    }
                }
                Some(Flow::Table {
                    align,
                    header,
                    rows,
                })
            }
            // an HTML block is shown as it is written
            Event::Start(Tag::HtmlBlock) => {
                self.skip();
                let raw = self.src[range].trim();
                (!raw.is_empty()).then(|| Flow::Para {
                    spans: vec![Span {
                        t: raw.to_string(),
                        ..Span::default()
                    }],
                })
            }
            Event::Start(_) => {
                self.skip();
                None
            }
            _ => None,
        }
    }

    /// The image of a paragraph that is only an image: where it points, its title and its
    /// alt text.
    fn lone_image(&self) -> Option<(String, String, String)> {
        let blank = |e: &Event| {
            matches!(e, Event::SoftBreak) || matches!(e, Event::Text(t) if t.trim().is_empty())
        };
        let mut j = self.i + 1;
        while blank(&self.ev.get(j)?.0) {
            j += 1;
        }
        let (
            Event::Start(Tag::Image {
                dest_url, title, ..
            }),
            range,
        ) = self.ev.get(j)?
        else {
            return None;
        };
        let mut alt = String::new();
        let mut depth = 0;
        loop {
            j += 1;
            match &self.ev.get(j)?.0 {
                Event::Start(_) => depth += 1,
                Event::End(_) if depth == 0 => break,
                Event::End(_) => depth -= 1,
                Event::Text(t) | Event::Code(t) => alt.push_str(t),
                _ => {}
            }
        }
        j += 1;
        while blank(&self.ev.get(j)?.0) {
            j += 1;
        }
        matches!(self.ev[j].0, Event::End(TagEnd::Paragraph)).then(|| {
            (
                dest_url.to_string(),
                title.to_string(),
                image_alt(&self.src[range.clone()]).unwrap_or(alt),
            )
        })
    }
}

/// The text of a heading as written, without its markup: of `# text #`, or of text
/// underlined with `===` or `---`.
fn heading_text(raw: &str) -> String {
    let raw = raw.trim();
    if ATX.is_match(raw) {
        let mut text = raw
            .lines()
            .next()
            .unwrap_or("")
            .trim_start_matches('#')
            .trim();
        if text.ends_with('#') {
            let cut = text.trim_end_matches('#');
            if cut.is_empty() || cut.ends_with([' ', '\t']) {
                text = cut.trim();
            }
        }
        plain(text)
    } else {
        plain(raw.rsplit_once('\n').map_or(raw, |(text, _underline)| text))
    }
}

/// An attributed quote is an epigraph: a blockquote whose last paragraph starts with a dash.
fn epigraph(raw: &str, cx: &mut Notes) -> Option<Block> {
    let text = QUOTE_MARKER.replace_all(raw, "");
    let mut paras: Vec<String> = PARA_SPLIT
        .split(&text)
        .map(|x| LINE_JOIN.replace_all(x, " ").trim().to_string())
        .filter(|x| !x.is_empty())
        .collect();
    if paras.len() < 2 || !DASH.is_match(paras.last()?) {
        return None;
    }
    let footer = DASH.replace(&paras.pop()?, "").into_owned();
    if footer.is_empty() {
        return None;
    }
    let (text, bare, notes) = cx.with_notes(&paras.join("\n\n"));
    Some(Block::Epigraph {
        text: plain(&text),
        text_bare: Some(plain(&bare)),
        footer: Some(plain(&footer)),
        notes,
    })
}

fn percent_decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        let hex = (b[i] == b'%')
            .then(|| {
                s.get(i + 1..i + 3)
                    .and_then(|h| u8::from_str_radix(h, 16).ok())
            })
            .flatten();
        out.push(hex.unwrap_or(b[i]));
        i += if hex.is_some() { 3 } else { 1 };
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn svg_size(svg: &str) -> Option<(f64, f64)> {
    let tag = SVG_TAG.find(svg)?.as_str();
    let (mut w, mut h) = (None, None);
    for c in SVG_SIZE.captures_iter(tag) {
        let v = c[2].parse::<f64>().ok();
        if &c[1] == "width" { w = v } else { h = v }
    }
    if let (Some(w), Some(h)) = (w, h) {
        return Some((w, h));
    }
    let c = SVG_VIEWBOX.captures(tag)?;
    Some((c[1].parse().ok()?, c[2].parse().ok()?))
}

/// Where an image is and its size in px, or what went wrong. Nothing is fetched here: a
/// remote image keeps its URL as `src` and has no size until it is loaded (not in this
/// spike's parser). An SVG keeps its own path; the TypeScript rasterises it first.
fn load_image(href: &str, base_dir: &Path) -> Result<(String, f64, f64), String> {
    if href.starts_with("http://") || href.starts_with("https://") {
        return Ok((href.to_string(), 0.0, 0.0));
    }
    let path = base_dir.join(percent_decode(href));
    if !path.exists() {
        return Err(format!("image not found: {href}"));
    }
    let size = if path
        .extension()
        .is_some_and(|x| x.eq_ignore_ascii_case("svg"))
    {
        std::fs::read_to_string(&path)
            .ok()
            .and_then(|svg| svg_size(&svg))
    } else {
        image::image_dimensions(&path)
            .ok()
            .map(|(w, h)| (w as f64, h as f64))
    };
    match size {
        Some((w, h)) if w > 0.0 && h > 0.0 => Ok((path.to_string_lossy().into_owned(), w, h)),
        _ => Err(format!("unreadable image: {href}")),
    }
}

/// Markdown -> blocks. `base_dir` is where relative image paths start from.
pub fn parse(src: &str, base_dir: &Path) -> Vec<Block> {
    let (body, defs) = extract_footnotes(src);
    let mut cx = Notes {
        defs,
        ..Notes::default()
    };
    let mut d = Doc::new(&body, true);
    let mut blocks: Vec<Block> = Vec::new();
    while d.i < d.ev.len() {
        let (e, range) = d.ev[d.i].clone();
        let raw = &body[range];
        match e {
            Event::Start(Tag::Heading { level, .. }) => {
                d.i += 1;
                d.skip();
                let text = heading_text(raw);
                let depth = level as usize;
                if depth == 1 && !blocks.iter().any(|b| matches!(b, Block::Title { .. })) {
                    blocks.push(Block::Title { text });
                } else {
                    blocks.push(Block::Heading {
                        depth: if depth <= 2 { 2 } else { 3 },
                        text,
                        todo: None,
                    });
                }
                continue;
            }
            Event::Rule => {
                d.i += 1;
                blocks.push(Block::Rule);
                continue;
            }
            // Only an attributed quote is an epigraph; other blockquotes are callouts.
            Event::Start(Tag::BlockQuote(_)) => {
                if let Some(b) = epigraph(raw, &mut cx) {
                    d.i += 1;
                    d.skip();
                    blocks.push(b);
                    continue;
                }
            }
            Event::Start(Tag::Paragraph) => {
                // subtitle: an all-italic paragraph right after the title
                if matches!(blocks.last(), Some(Block::Title { .. })) && SUBTITLE.is_match(raw) {
                    d.i += 1;
                    d.skip();
                    blocks.push(Block::Subtitle { text: plain(raw) });
                    continue;
                }
                // figure: a paragraph that is only an image
                if let Some((href, title, alt)) = d.lone_image() {
                    d.i += 1;
                    d.skip();
                    let loaded = load_image(&href, base_dir);
                    let (text, bare, notes) =
                        cx.with_notes(if title.is_empty() { &alt } else { &title });
                    blocks.push(match loaded {
                        Err(message) => Block::Error { message },
                        Ok((src, w, h)) => {
                            let caption_bare = (!text.is_empty()).then_some(bare);
                            Block::Figure {
                                src,
                                w,
                                h,
                                caption: Some(text).filter(|t| !t.is_empty()),
                                caption_bare,
                                notes,
                                diagram: false,
                                source: None,
                            }
                        }
                    });
                    continue;
                }
            }
            // A diagram: its picture and size are filled in by the renderer (Task 6).
            Event::Start(Tag::CodeBlock(CodeBlockKind::Fenced(info)))
                if info.trim().eq_ignore_ascii_case("mermaid") =>
            {
                let Some(Flow::Code { code, .. }) = d.flow(&mut cx) else {
                    continue;
                };
                // An optional line "%% caption: ..." becomes the caption.
                let caption = CAPTION
                    .captures(&code)
                    .map_or(String::new(), |c| c[1].to_string());
                let (text, bare, notes) = cx.with_notes(&caption);
                let caption_bare = (!text.is_empty()).then_some(bare);
                blocks.push(Block::Figure {
                    src: String::new(),
                    w: 0.0,
                    h: 0.0,
                    caption: Some(text).filter(|t| !t.is_empty()),
                    caption_bare,
                    notes,
                    diagram: true,
                    source: Some(code),
                });
                continue;
            }
            _ => {}
        }
        cx.notes = Vec::new();
        if let Some(flow) = d.flow(&mut cx) {
            blocks.push(Block::Flow {
                flow,
                notes: std::mem::take(&mut cx.notes),
            });
        }
    }
    blocks
}

// ---------- plain text for quoting (text-render.ts) ----------

fn spans_text(spans: &[Span]) -> String {
    spans
        .iter()
        .filter(|x| !x.note)
        .map(|x| {
            if x.code {
                format!("`{}`", x.t)
            } else {
                x.t.clone()
            }
        })
        .collect()
}

fn flow_text(f: &Flow) -> String {
    let join = |blocks: &[Flow]| blocks.iter().map(flow_text).collect::<Vec<_>>().join("\n");
    match f {
        Flow::Para { spans } => spans_text(spans),
        Flow::Code { lang, code } => format!("```{}\n{code}\n```", lang.as_deref().unwrap_or("")),
        Flow::Quote { blocks } => join(blocks),
        Flow::Table { header, rows, .. } => std::iter::once(header)
            .chain(rows)
            .map(|r| {
                format!(
                    "| {} |",
                    r.iter()
                        .map(|c| spans_text(c))
                        .collect::<Vec<_>>()
                        .join(" | ")
                )
            })
            .collect::<Vec<_>>()
            .join("\n"),
        Flow::List {
            ordered,
            start,
            items,
        } => items
            .iter()
            .enumerate()
            .map(|(i, it)| {
                let mark = match it.done {
                    Some(true) if it.task => "- [x] ".to_string(),
                    _ if it.task => "- [ ] ".to_string(),
                    _ if *ordered => format!("{}. ", start + i as u64),
                    _ => "- ".to_string(),
                };
                mark + &join(&it.blocks).replace('\n', "\n   ")
            })
            .collect::<Vec<_>>()
            .join("\n"),
    }
}

/// The text of a block, for quoting it to the agent.
pub fn block_text(b: &Block) -> String {
    match b {
        Block::Flow { flow, .. } => flow_text(flow),
        // a diagram is quoted as its caption and then its source (less the line that gave the caption)
        Block::Figure {
            caption,
            caption_bare,
            diagram,
            source,
            ..
        } => {
            let caption = caption_bare
                .clone()
                .or_else(|| caption.clone())
                .unwrap_or_default();
            let code = match source {
                Some(s) if *diagram && !s.is_empty() => format!(
                    "```mermaid\n{}\n```",
                    CAPTION_LINE.replace(s, "").trim_end()
                ),
                _ => String::new(),
            };
            let parts: Vec<_> = [caption, code]
                .into_iter()
                .filter(|x| !x.is_empty())
                .collect();
            if parts.is_empty() {
                if *diagram { "(diagram)" } else { "(figure)" }.to_string()
            } else {
                parts.join("\n")
            }
        }
        Block::Epigraph {
            text,
            text_bare,
            footer,
            ..
        } => {
            let footer = footer
                .as_deref()
                .filter(|f| !f.is_empty())
                .map_or(String::new(), |f| format!("\n— {f}"));
            text_bare.as_ref().unwrap_or(text).clone() + &footer
        }
        Block::Title { text } | Block::Subtitle { text } | Block::Heading { text, .. } => {
            text.clone()
        }
        Block::Error { message } => message.clone(),
        Block::Rule => String::new(),
    }
}

/// The text of a note, for quoting it: without its number.
pub fn note_text(n: &Note) -> String {
    spans_text(&n.spans)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse_str(src: &str) -> Vec<Block> {
        parse(src, Path::new("."))
    }

    fn json(src: &str) -> serde_json::Value {
        serde_json::to_value(parse_str(src)).unwrap()
    }

    // The expected values in these tests are what doc.ts makes of the same source, but for
    // the pictures of figures: a remote image is not fetched here, and a diagram is not drawn.

    #[test]
    fn footnotes_are_numbered_by_first_use_and_keep_their_lines() {
        let (body, defs) =
            extract_footnotes("a[^x]\n\n[^x]: one\n  two\n\n    three\n[^y]: other\nend\n");
        assert_eq!(body, "a[^x]\n\n\n\n\n\n\nend\n");
        assert_eq!(defs["x"], "one two\n three");
        assert_eq!(defs["y"], "other");

        let blocks = parse_str(
            "B[^b] then A[^a] and B[^b].\n\n[^a]: first *defined*\n[^b]: second defined\n",
        );
        let Block::Flow { notes, .. } = &blocks[0] else {
            panic!()
        };
        assert_eq!(notes.iter().map(|n| n.n).collect::<Vec<_>>(), [1, 2]);
        assert_eq!(note_text(&notes[0]), " second defined");
        assert_eq!(block_text(&blocks[0]), "B then A and B.");
    }

    #[test]
    fn bare_urls_become_links() {
        let found = |t: &str| {
            autolinks(t)
                .into_iter()
                .map(|(r, href)| (t[r].to_string(), href))
                .collect::<Vec<_>>()
        };
        let link = |t: &str, href: &str| (t.to_string(), href.to_string());
        assert_eq!(
            found("(see https://a.b/c_(d)) and https://x.y/z..."),
            [
                link("https://a.b/c_(d)", "https://a.b/c_(d)"),
                link("https://x.y/z", "https://x.y/z")
            ]
        );
        assert_eq!(
            found("www.example.com/path, me@example.org; awww.x.org"),
            [
                link("www.example.com/path", "http://www.example.com/path"),
                link("me@example.org", "mailto:me@example.org")
            ]
        );
        assert_eq!(
            found("\"https://q.r/s?a=1&amp;\""),
            [link("https://q.r/s?a=1", "https://q.r/s?a=1")]
        );
    }

    #[test]
    fn text_is_as_marked_reads_it() {
        assert_eq!(
            json("A &copy; entity, &#65; numeric, ![an *img*](x.png) and a\\\nbreak.")[0]["flow"]["spans"],
            serde_json::json!([{ "t": "A &copy; entity, A numeric, an *img* and a\nbreak." }])
        );
        // a code block's last newline
        assert_eq!(
            json("```py\nprint(1)\n\n```\n")[0]["flow"]["code"],
            "print(1)\n\n"
        );
        assert_eq!(
            json("    a\n\n    b\ntext\n")[0]["flow"]["code"],
            "a\n\nb\n"
        );
        assert_eq!(json("    a\n    b\n\ntext\n")[0]["flow"]["code"], "a\nb");
        assert_eq!(json("```\n\n```\n")[0]["flow"]["code"], "\n");
        // a checkbox with nothing after it is not a task
        assert_eq!(
            json("- [ ] \n- [x] done\n")[0]["flow"]["items"],
            serde_json::json!([
                { "blocks": [{ "kind": "para", "spans": [{ "t": "[ ]" }] }] },
                { "task": true, "done": true, "blocks": [{ "kind": "para", "spans": [{ "t": "done" }] }] },
            ])
        );
    }

    #[test]
    fn headings_titles_and_epigraphs() {
        assert_eq!(
            json(
                "Setext *Title*\n===\n\n_A subtitle\nin two lines_\n\n### Closed ###\n\n# Again\n\n> Said[^n]\n> lazily\nso.\n>\n> -- Someone *Famous*\n\n[^n]: > quoted\n"
            ),
            serde_json::json!([
                { "kind": "title", "text": "Setext Title" },
                { "kind": "subtitle", "text": "A subtitle\nin two lines" },
                { "kind": "heading", "depth": 3, "text": "Closed" },
                { "kind": "heading", "depth": 2, "text": "Again" },
                { "kind": "epigraph", "text": "Said¹ lazily so.", "textBare": "Said lazily so.", "footer": "Someone Famous",
                  "notes": [{ "n": 1, "spans": [{ "t": "¹", "note": true }, { "t": " " }, { "t": "quoted" }] }] },
            ])
        );
    }

    #[test]
    fn a_url_in_an_inline_tag_is_no_link() {
        assert_eq!(
            json("Logo <img src=\"https://x.y/z.png\" width=\"30\"> here.")[0]["flow"]["spans"],
            serde_json::json!([{ "t": "Logo <img src=\"https://x.y/z.png\" width=\"30\"> here." }])
        );
        // nor is one between <a ...> and </a>; after it, links are found again
        assert_eq!(
            json("See <a href=\"http://k.l\">http://k.l</a> and http://m.n.")[0]["flow"]["spans"],
            serde_json::json!([
                { "t": "See <a href=\"http://k.l\">http://k.l</a> and " },
                { "t": "http://m.n", "href": "http://m.n" },
                { "t": "." },
            ])
        );
        // an <a> left open stays open in the paragraphs after it
        assert_eq!(
            json("Open <a href=\"x\">foo\n\nhttp://a.b next\n")[1]["flow"]["spans"],
            serde_json::json!([{ "t": "http://a.b next" }])
        );
    }

    #[test]
    fn a_paragraph_keeps_its_indentation() {
        let texts = |src: &str| parse_str(src).iter().map(block_text).collect::<Vec<_>>();
        assert_eq!(
            texts("1. item\n\n    continuation four\n"),
            ["1. item\n    continuation four"]
        );
        assert_eq!(
            json("1. item\n\n    continuation four\n")[0]["flow"]["items"][0]["blocks"][1]["spans"],
            serde_json::json!([{ "t": " continuation four" }])
        );
        assert_eq!(texts("- item\n\n   text\n"), ["- item\n    text"]);
        assert_eq!(
            texts("- [ ] t\n\n   loose\n- 1. n\n\n      deep\n"),
            ["- [ ] t\n    loose\n- 1. n\n       deep"]
        );
        assert_eq!(texts("- item\n\n\tby a tab\n"), ["- item\n     by a tab"]);
        // a list whose marker is itself indented
        assert_eq!(texts("  - item\n\n    exact\n"), ["- item\n   exact"]);
        assert_eq!(texts(" 1. one\n\n    aligned\n"), ["1. one\n   aligned"]);
        assert_eq!(
            json(" - a\n\n    b\n\n   c\n")[0]["flow"]["items"][0]["blocks"],
            serde_json::json!([
                { "kind": "para", "spans": [{ "t": "a" }] },
                { "kind": "para", "spans": [{ "t": " b" }] },
                { "kind": "para", "spans": [{ "t": "c" }] },
            ])
        );
        // a tab after the marker, and a callout with no space after its `>`
        assert_eq!(texts("-\ttab item\n\n\tcont\n"), ["- tab item\n   cont"]);
        assert_eq!(texts(">- item\n>\n>   text\n"), ["- item\n   text"]);
        assert_eq!(texts("-   wide\n\n    para\n"), ["- wide\n   para"]);
        assert_eq!(
            texts("   top three\n  second line\n"),
            ["   top three second line"]
        );
        assert_eq!(texts(">    text\n>  more\n"), ["   text more"]);
        assert_eq!(
            texts("- a\n\n  > q\n  >\n  >   in\n"),
            ["- a\n   q\n     in"]
        );
        assert_eq!(
            texts("para\n\n  [^a]: not a definition\n"),
            ["para", "  [^a]: not a definition"]
        );
    }

    #[test]
    fn escapes_and_setext_hashes() {
        assert_eq!(
            json("An escaped \\[^x] and a real[^x].\n\n[^x]: note\n")[0]["flow"]["spans"],
            serde_json::json!([{ "t": "An escaped [^x] and a real" }, { "t": "¹", "note": true }, { "t": "." }])
        );
        assert_eq!(
            json("#foo\n===\n"),
            serde_json::json!([{ "kind": "title", "text": "#foo" }])
        );
    }

    #[test]
    fn figures() {
        let blocks = parse_str(
            "![A *remote* one[^n]](https://example.com/a.png)\n\n![gone](missing.png)\n\n```mermaid\n%% caption: Made so.\nflowchart LR\n  A --> B\n```\n\n[^n]: A note.\n",
        );
        let Block::Figure {
            src,
            caption,
            caption_bare,
            notes,
            diagram: false,
            ..
        } = &blocks[0]
        else {
            panic!("{:?}", blocks[0])
        };
        assert_eq!(
            (
                src.as_str(),
                caption.as_deref(),
                caption_bare.as_deref(),
                notes.len()
            ),
            (
                "https://example.com/a.png",
                Some("A *remote* one¹"),
                Some("A *remote* one"),
                1
            )
        );
        assert_eq!(
            blocks[1],
            Block::Error {
                message: "image not found: missing.png".into()
            }
        );
        let Block::Figure {
            diagram: true,
            source: Some(source),
            ..
        } = &blocks[2]
        else {
            panic!("{:?}", blocks[2])
        };
        assert_eq!(source, "%% caption: Made so.\nflowchart LR\n  A --> B");
        assert_eq!(
            block_text(&blocks[2]),
            "Made so.\n```mermaid\nflowchart LR\n  A --> B\n```"
        );
        assert_eq!(
            svg_size(r#"<svg xmlns="x" viewBox="0 0 320 200"><rect width="1" height="2"/></svg>"#),
            Some((320.0, 200.0))
        );
        assert_eq!(
            svg_size(r#"<svg width="40px" height="30">"#),
            Some((40.0, 30.0))
        );
    }
}

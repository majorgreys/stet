//! Mermaid source to SVG, in the page's font and colours. Typst sets the SVG with
//! `image()`, so a diagram is typeset like the text around it (`doc.ts` drew a PNG
//! with pele and resvg).

use std::cell::Cell;
use std::collections::HashMap;
use std::panic::{self, AssertUnwindSafe};
use std::sync::Mutex;

use mermaid_rs_renderer::{
    DiagramKind, Graph, LayoutConfig, Theme, compute_layout, measure_svg_dimensions,
    parse_mermaid_strict, render_svg,
};

use crate::style::Colours;

/// The crate's modern theme in the style's colours (as `resolveCssVars` in
/// `doc.ts` gave them to pele): surfaces for the shapes, the muted colour for
/// their borders, the text and line colours as they are. `font` is a CSS family
/// list, the body's: Typst finds it for the SVG's text as it does for the body.
fn theme(p: &Colours, font: &str) -> Theme {
    let s = String::clone;
    Theme {
        font_family: font.to_string(),
        font_size: 16.0,
        background: s(&p.page),
        line_color: s(&p.line),
        text_color: s(&p.text),
        primary_color: s(&p.surface),
        primary_text_color: s(&p.text),
        primary_border_color: s(&p.muted),
        secondary_color: s(&p.rule),
        tertiary_color: s(&p.page),
        edge_label_background: s(&p.page),
        cluster_background: s(&p.page),
        cluster_border: s(&p.muted),
        sequence_actor_fill: s(&p.surface),
        sequence_actor_border: s(&p.muted),
        sequence_actor_line: s(&p.line),
        sequence_note_fill: s(&p.surface),
        sequence_note_border: s(&p.muted),
        sequence_activation_fill: s(&p.rule),
        sequence_activation_border: s(&p.muted),
        pie_title_text_color: s(&p.text),
        pie_section_text_color: s(&p.text),
        pie_legend_text_color: s(&p.text),
        pie_stroke_color: s(&p.line),
        pie_outer_stroke_color: s(&p.muted),
        ..Theme::modern()
    }
}

/// What the lenient parser lets through but is no diagram: a flowchart of
/// nothing, or one with a shape left open, which it reads as a node named
/// `A[` (see `tests::probe`). A node's id never has a bracket in it otherwise.
fn check(graph: &Graph) -> Result<(), String> {
    if graph.kind != DiagramKind::Flowchart {
        return Ok(());
    }
    if graph.nodes.is_empty() {
        return Err("empty flowchart".to_string());
    }
    match graph.nodes.keys().find(|id| id.contains(['[', '(', '{'])) {
        Some(id) => Err(format!("unclosed shape: {id}")),
        None => Ok(()),
    }
}

/// A drawn diagram, or why there is none.
type Drawn = Result<(String, f32, f32), String>;

/// Diagrams drawn before, by colours and source: drawing one takes tens of
/// milliseconds, and the rows are made ready again at every resize.
static DRAWN: Mutex<Option<HashMap<String, Drawn>>> = Mutex::new(None);
const KEPT: usize = 64;

/// The families as a CSS list: `Literata, Libertinus Serif`. The renderer takes
/// quotes off a family, so a name keeps none, nor a comma.
pub fn css_families(families: &[String]) -> String {
    families
        .iter()
        .map(|f| f.replace(['\'', '"', ',', '<', '>', '&'], ""))
        .collect::<Vec<_>>()
        .join(", ")
}

/// The SVG with an outline `width` wide, in its own SVG units, round every label
/// in the label's fill, or `colour` where the label names none: the `embolden`
/// outline of the text around it.
pub fn outlined(svg: &str, width: f64, colour: &str) -> String {
    static FILL: std::sync::LazyLock<regex::Regex> =
        std::sync::LazyLock::new(|| regex::Regex::new(r#"\sfill="([^"]*)""#).unwrap());
    let mut out = String::with_capacity(svg.len() + 64);
    let mut rest = svg;
    while let Some(at) = rest.find("<text") {
        let (before, tag) = rest.split_at(at);
        out.push_str(before);
        let end = tag.find('>').map_or(tag.len(), |e| e + 1);
        let fill = FILL
            .captures(&tag[..end])
            .map_or(colour, |c| c.get(1).map_or(colour, |m| m.as_str()));
        let stroke = if fill == "none" { colour } else { fill };
        out.push_str(&format!(
            "<text stroke=\"{stroke}\" stroke-width=\"{width:.3}\""
        ));
        out.push_str(&tag["<text".len()..end]);
        rest = &tag[end..];
    }
    out.push_str(rest);
    out
}

/// A mermaid diagram as an SVG in the style's colours and the body's `font` (a
/// CSS family list), and its size in px.
pub fn svg(source: &str, p: &Colours, font: &str) -> Result<(String, f32, f32), String> {
    let key = format!("{p:?}\n{font}\n{source}");
    let mut drawn = DRAWN.lock().unwrap_or_else(|e| e.into_inner());
    let drawn = drawn.get_or_insert_with(HashMap::new);
    if let Some(known) = drawn.get(&key) {
        return known.clone();
    }
    if drawn.len() >= KEPT {
        drawn.clear();
    }
    let made = draw(source, p, font);
    drawn.insert(key, made.clone());
    made
}

/// Where this thread is with [`guard`].
#[derive(Clone, Copy, PartialEq, Eq)]
enum Guard {
    /// Not in it.
    Off,
    /// In it: drawing a diagram.
    Drawing,
    /// In it, and a panic is on its way there.
    Unwinding,
}

thread_local! {
    static GUARD: Cell<Guard> = const { Cell::new(Guard::Off) };
}

/// Is this thread drawing a diagram?
pub fn guarded() -> bool {
    GUARD.with(Cell::get) != Guard::Off
}

/// For the panic hook, once for each panic of this thread: will [`guard`]
/// catch it? Then it is that diagram's error, and the hook must leave the
/// terminal alone. It catches the first panic while a diagram is drawn. A
/// second before the first has reached it is not caught by anybody: it is
/// one in a destructor the first runs, or what Rust says when the first
/// cannot unwind any further (through a function that may not), and either
/// aborts stet.
///
/// `PanicHookInfo::can_unwind` would say so outright, and of a first panic
/// that cannot unwind too, but is not stable Rust (rust-lang/rust#92988).
pub fn catches_panic() -> bool {
    GUARD.with(|g| {
        let drawing = g.get() == Guard::Drawing;
        if drawing {
            g.set(Guard::Unwinding);
        }
        drawing
    })
}

/// What `draw` makes; a panic in it is an `Err`. The rows are made ready on
/// the UI thread, where a panic in the mermaid crate would otherwise end stet
/// (the render thread catches the compiler's the same way, in
/// `render/compile.rs`).
fn guard(draw: impl FnOnce() -> Drawn) -> Drawn {
    GUARD.with(|g| g.set(Guard::Drawing));
    let made = panic::catch_unwind(AssertUnwindSafe(draw));
    GUARD.with(|g| g.set(Guard::Off));
    made.unwrap_or_else(|panic| {
        let said = panic
            .downcast_ref::<&str>()
            .map(|s| s.to_string())
            .or_else(|| panic.downcast_ref::<String>().cloned())
            .unwrap_or_default();
        Err(format!("mermaid: the renderer panicked: {said}"))
    })
}

fn draw(source: &str, p: &Colours, font: &str) -> Drawn {
    guard(|| draw_unguarded(source, p, font))
}

fn draw_unguarded(source: &str, p: &Colours, font: &str) -> Drawn {
    let err = |m: String| format!("mermaid: {m}");
    let parsed = parse_mermaid_strict(source).map_err(|e| err(e.to_string()))?;
    check(&parsed.graph).map_err(err)?;
    let (theme, config) = (theme(p, font), LayoutConfig::default());
    let layout = compute_layout(&parsed.graph, &theme, &config);
    let size = measure_svg_dimensions(&layout, &config, None);
    if !(size.width.is_finite() && size.height.is_finite())
        || size.width <= 0.0
        || size.height <= 0.0
    {
        return Err(err("a diagram of no size".to_string()));
    }
    Ok((
        render_svg(&layout, &theme, &config),
        size.width,
        size.height,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::style::{self, Colours};
    use mermaid_rs_renderer::{RenderOptions, render_with_options};

    const FONT: &str = "Libertinus Serif";

    fn light() -> Colours {
        style::builtin("house").unwrap().light.clone()
    }

    /// What mermaid-rs-renderer 0.3.1 does, found by running it:
    /// - a flowchart renders, with its labels as SVG `<text>`;
    /// - a source without a diagram header is an `Err`, and so is an edge to nothing;
    /// - but `"flowchart TD\n A["` is `Ok`: the parser is lenient, and makes a node
    ///   whose id and label are `A[`. A header alone (`"flowchart TD\n"`) is `Ok`
    ///   too, an SVG of the background only.
    ///
    /// So `svg` looks at the parsed graph itself: see `check`.
    #[test]
    fn probe() {
        let render = |src: &str| render_with_options(src, RenderOptions::default());
        let svg = render("flowchart TD\n A[Start] --> B[End]").unwrap();
        assert!(svg.contains("Start"), "{svg}");
        assert!(render("no diagram here").is_err());
        assert!(render("flowchart TD\n A --> ").is_err());
        assert!(render("flowchart TD\n A[").is_ok());
        assert!(render("flowchart TD\n").is_ok());
        let parsed = mermaid_rs_renderer::parse_mermaid_strict("flowchart TD\n A[").unwrap();
        assert_eq!(parsed.graph.nodes.keys().collect::<Vec<_>>(), ["A["]);
    }

    #[test]
    fn flowchart_svg_themed() {
        let src = "flowchart TD\n A[Start] --> B{Go?}\n B -->|yes| C[(Store)]";
        let house = style::builtin("house").unwrap();
        for p in [&house.light, &house.dark] {
            let (svg, w, h) = svg(src, p, FONT).unwrap();
            assert!(svg.starts_with("<svg"), "{svg}");
            assert!(svg.contains("Start") && svg.contains("yes"), "{svg}");
            for colour in [&p.text, &p.page, &p.line] {
                assert!(svg.contains(colour), "{colour} in {svg}");
            }
            assert!(svg.contains("font-family=\"Libertinus Serif\""), "{svg}");
            // none of the crate's own theme is left
            for theirs in ["#0F172A", "#FFFFFF", "#64748B", "Inter"] {
                assert!(!svg.contains(theirs), "{theirs} in {svg}");
            }
            assert!(w > 50.0 && h > 100.0, "{w} x {h}");
            // and the same again, from memory
            assert_eq!(super::svg(src, p, FONT), Ok((svg, w, h)));
        }
    }

    #[test]
    fn bad_source_is_err() {
        for bad in [
            "flowchart TD\n A[",
            "flowchart TD\n A[Start] --> B[End",
            "flowchart TD\n",
            "",
            "no diagram here",
        ] {
            let got = svg(bad, &light(), FONT);
            assert!(
                matches!(&got, Err(m) if m.starts_with("mermaid: ")),
                "{bad:?}: {got:?}"
            );
        }
        // brackets inside a label are not an open shape
        assert!(
            svg(
                "flowchart TD\n A[\"f(x) [1]\"] --> B(\"{}\")",
                &light(),
                FONT
            )
            .is_ok()
        );
    }

    #[test]
    fn a_panic_is_err() {
        assert!(!guarded());
        let got = guard(|| {
            assert!(guarded());
            panic!("index out of bounds: {}", 7)
        });
        assert_eq!(
            got,
            Err("mermaid: the renderer panicked: index out of bounds: 7".to_string())
        );
        assert!(!guarded());
        assert_eq!(
            guard(|| std::panic::panic_any(7)),
            Err("mermaid: the renderer panicked: ".to_string())
        );
        // the hook is told of the first panic in a guard that it is caught,
        // and of a second before that one is that it is not
        assert!(!catches_panic());
        let got = guard(|| {
            assert!(catches_panic());
            assert!(!catches_panic());
            assert!(guarded());
            Err(String::new())
        });
        assert_eq!(got, Err(String::new()));
        assert!(!catches_panic());
        assert_eq!(
            guard(|| Err(catches_panic().to_string())),
            Err("true".to_string())
        );
        // and what does not panic is as it was
        assert_eq!(
            guard(|| Ok(("<svg/>".to_string(), 1.0, 2.0))).unwrap().1,
            1.0
        );
        // nothing is left locked: the next diagram is drawn
        assert!(svg("flowchart TD\n A[After] --> B[Panic]", &light(), FONT).is_ok());
    }

    #[test]
    fn other_diagrams_render() {
        for src in [
            "sequenceDiagram\n Alice->>Bob: Hello\n Bob-->>Alice: Hi",
            "pie\n \"a\": 3\n \"b\": 5",
            "stateDiagram-v2\n [*] --> On\n On --> [*]",
        ] {
            let got = svg(src, &light(), FONT);
            assert!(got.is_ok(), "{src:?}: {got:?}");
        }
    }

    #[test]
    fn families_are_a_css_list() {
        let families = ["Literata".to_string(), "Libertinus Serif".to_string()];
        assert_eq!(css_families(&families), "Literata, Libertinus Serif");
        // nothing that would end the attribute or the list
        assert_eq!(css_families(&["A\"B,C'D".to_string()]), "ABCD");
    }

    /// Every label takes an outline in its own fill, or in the text colour where
    /// it names none; nothing else is touched.
    #[test]
    fn labels_are_outlined_in_their_own_fill() {
        let svg = r##"<svg><rect fill="#fff"/><text x="1" fill="#123456">a</text><g><text x="2">b</text></g></svg>"##;
        assert_eq!(
            outlined(svg, 0.5, "#000000"),
            r##"<svg><rect fill="#fff"/><text stroke="#123456" stroke-width="0.500" x="1" fill="#123456">a</text><g><text stroke="#000000" stroke-width="0.500" x="2">b</text></g></svg>"##
        );
        let (drawn, ..) = super::svg("flowchart TD\n A[Start] --> B[End]", &light(), FONT).unwrap();
        let out = outlined(&drawn, 0.3, "#000000");
        assert_eq!(
            out.matches("<text").count(),
            out.matches("<text stroke=").count()
        );
        assert!(out.matches("<text").count() >= 2, "{out}");
    }
}

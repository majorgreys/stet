// house.typ: stet's house style, and the reference for writing a style.
//
// WHAT A STYLE IS
//
// stet typesets every block of a document as a page of its own, and writes each page
// as one call of a function of the active style: `s.heading(ctx, level: 2, …)`,
// `s.paragraph(ctx, …)`, and so on. A style is a Typst file that has those functions.
// This file defines all of them. A style of your own starts from it and redefines
// only what it changes:
//
//     #import "house.typ": *
//     #let colours = (light: (accent: "#005f5f"))
//     #let fonts = (heading: "Helvetica Neue")
//
// A style reads its other files (an `import`, an `include`, `read`, `image`) at the
// top of its file, not inside a function for some pages only: stet takes the files a
// style read when it loaded it, and a page that asks for another of the style's
// folder is an error row.
//
// `"house.typ"` (and `"tufte.typ"`) always mean the built-in files, wherever your
// style is. A redefined value (`colours`, `fonts`, `sizes`, `gaps`, `metrics`,
// `hairline`) is laid over house's, key by key, and reaches every function through `ctx`. A redefined
// function is the one stet calls wherever that kind of text is drawn: the paragraphs
// inside a list item, a quote, a table cell and the abstract are calls of
// `s.paragraph` too.
//
// ADDING TO A FUNCTION OF HOUSE'S
//
// A `let` function sees itself in its own body, so calling `title` inside your new
// `title` would call itself. Import house a second time, by name, and call that:
//
//     #import "house.typ": *
//     #import "house.typ" as house
//     #let title(ctx, body) = {
//       house.title(ctx, body)
//       line(length: 100%, stroke: 0.5pt + ctx.colours.rule)
//     }
//
// NAMES THAT SHADOW TYPST'S
//
// `heading`, `list`, `table`, `figure`, `quote` and `title` here are stet's functions,
// and after `#import "house.typ": *` they are in your file too. Typst's own are
// `std.heading`, `std.list`, `std.table`, `std.figure`, `std.quote`, `std.title`
// (and `std.grid`, `std.text`, … for anything else you shadow yourself).
//
// THE CONTEXT, `ctx`
//
// Every function takes `ctx` first: a dictionary of what stet knows of the pane and
// of the active style. Lengths in it are numbers of logical px; `px(n)` makes a
// Typst length of one.
//
//     page      the pane's width, px
//     width     the width of the text column, px
//     wide      the width of the wide column (code and tables), px
//     size      the body size, px
//     dark      true in the dark mode
//     compact   true when the density is compact
//     justify   true when paragraphs are justified
//     embolden  the hairline outline that levels the weight of text, px (0: none)
//     scale     physical px per logical px
//     colours   the mode's twelve colours, as Typst colours (see `colours`)
//     fonts, sizes, gaps, metrics, hairline   the style's values laid over house's
//     style     the active style itself, as a dictionary of its names
//
// Where a function of house's draws through another kind, it calls the style's, not
// its own: `diagram` calls `(ctx.style.figure)(ctx, …)`, and `list` calls
// `(ctx.style.at("task-list"))(ctx, …)` with items that are no tasks. So a redefined
// `figure` is the one diagrams are drawn by, and a redefined `task-list` draws every
// list. Do the same in a function of your own that draws another kind.
//
// THE VALUES
//
//     colours   (light: (…), dark: (…)), each with `page text muted line surface
//               accent rule keyword call string number comment`, as "#rrggbb"
//               strings. A key that is missing takes house's value, also in a
//               style that starts from `"tufte.typ"`: give all of a mode's colours
//               to keep none of house's.
//     fonts     (body: …, heading: …, code: …): a family name, or an array of them.
//               `heading` sets the title and the headings, `code` the code and the
//               error row, `body` everything else.
//     sizes     ratios of the body size:
//                 line, line-compact       the body's line height
//                 title, title-line        the title's size and line height
//                 subtitle, subtitle-line  the subtitle's
//                 heading-2, heading-2-line  a `##` heading's
//                 heading-3, heading-3-line  a deeper heading's
//                 notes-heading            the "Notes" heading's size
//                 small                    captions, notes, the abstract's label
//                 code                     code, as a ratio of the text it sits in
//                                          (0.78: the x-height of DejaVu Sans Mono
//                                          at that of Libertinus Serif)
//     gaps      ratios of the body line:
//                 below, below-compact     the space below a row
//                 heading                  of that space, the part below a heading
//                 tight, tight-compact     between the blocks of a list item or quote
//                 above-heading-2, above-heading-3   the space above a heading
//                 above-heading-compact    of that space, the part kept when compact
//                 note                     below a note, as a ratio of the small size
//     hairline  (code: …, diagram: …): true where the `embolden` outline is drawn
//               beyond the text, in each code token's own colour and on a diagram's
//               labels. tufte has both false: its pages are those stet had.
//     metrics   per family, (ascent: …, descent: …) per em (hhea), which centre the
//               glyphs in a line of exactly the line height. A family that is not
//               here is measured by Typst.
//
// THE FUNCTIONS
//
// One per kind of row. `body` is content; stet has already made the spans.
//
//     title(ctx, body)
//     subtitle(ctx, body)
//     abstract(ctx, body)            body: an `s.paragraph` call
//     heading(ctx, level: 2, number: (), todo: none, body)
//                                    todo: "TODO", "DONE" or none
//     paragraph(ctx, align: none, body)
//                                    align: none, "right" or "center"
//     list(ctx, ordered: false, start: 1, items)
//                                    items: an array of contents, each an `s.flow` call
//     task-list(ctx, ordered: false, start: 1, items)
//                                    items: an array of (done: true/false/none, body:
//                                    content); none is an item that is no task
//     flow(ctx, parts)               the blocks inside a list item or a quote, stacked
//     quote(ctx, body)               body: an `s.flow` call
//     epigraph(ctx, footer: none, body)
//     code(ctx, lang: none, body)    body: the code, a string
//     table(ctx, columns: (), align: (), header: (), rows: ())
//                                    columns: px widths, which assume cells padded by
//                                    0.4 of the body size at each side; cells are
//                                    `s.paragraph` calls
//     figure(ctx, number: (), caption: none, body)
//     diagram(ctx, number: (), caption: none, body)
//                                    body: an `image(…)` of the right size
//     rule(ctx)                      a thematic break
//     notes-heading(ctx)
//     note(ctx, number: 1, body)     body starts with the note's mark already
//     error(ctx, message)            message: a string
//
// Inside text (bold and italic are Typst's `strong` and `emph`):
//
//     code-span(ctx, body)
//     link-span(ctx, href, body)
//     struck-span(ctx, body)
//
// Around the rows:
//
//     gap(ctx, kind)                 the space below a row, a length; `kind` is the
//                                    name of the row's function ("heading", "note", …)
//     setup(ctx, theme, body)        the document's set and show rules; `theme` is the
//                                    path of the syntax theme of code
//
// The phone's bar, below the page:
//
//     bar(ctx, buttons)              a page as wide as the pane and one line of it
//                                    tall; buttons: an array of (label: a string,
//                                    width: px, lit: true/false), left to right,
//                                    whose widths fill the page
//
// Helpers a style may call: `px(n)`, `body-line(ctx)`, `small(ctx)`, `tight(ctx)`,
// `ink(ctx, colour)`, `face(ctx, font: …, size: …, line: …, colour: …, body)`,
// `stacked(parts, gap)`. House's functions use house's own helpers, so redefining
// one changes nothing: redefine the function that calls it. `phi`, `checkbox` and
// `colour-names` come into your file with the import too, and are house's own.
// `stet-context`, `stet-colours` and `stet-diagram` are stet's own: do not redefine them.
//
// COUNTERS
//
// Each row is a separate page, typeset when it is needed and in no fixed order, so
// Typst counters and `query` do not work across rows. What a row needs to know of
// the others stet passes in its arguments, as `number`:
//
//     heading   its path, one count for each level from 2 to its own: `(2,)` for the
//               second `##`, `(2, 1)` for the first `###` under it. A level that was
//               skipped is 0: a `###` before any `##` is `(0, 1)`.
//     figure, diagram
//               its ordinal among the figures, diagrams included, from 1, as an
//               array of one: `(3,)`
//     note      its number, an integer
//
// house draws the note's and no other. A style that numbers its headings or its
// figures draws `number` in its own `heading` or `figure`.

// ---- the values ----

// Modus Operandi Tinted and Modus Vivendi Tinted.
#let colours = (
  light: (
    page: "#fbf7f0",
    text: "#000000",
    muted: "#595959",
    line: "#595959",
    surface: "#efe9dd",
    accent: "#a0132f",
    rule: "#dfd5cf",
    keyword: "#0031a9",
    call: "#602938",
    string: "#00598b",
    number: "#531ab6",
    comment: "#7f0000",
  ),
  dark: (
    page: "#0d0e1c",
    text: "#ffffff",
    muted: "#989898",
    line: "#989898",
    surface: "#1d2235",
    accent: "#b6a0ff",
    rule: "#61647a",
    keyword: "#79a8ff",
    call: "#f78fe7",
    string: "#2fafff",
    number: "#b6a0ff",
    comment: "#ef8386",
  ),
)

#let hairline = (code: true, diagram: true)

#let fonts = (
  body: "Libertinus Serif",
  heading: "Libertinus Serif",
  code: "DejaVu Sans Mono",
)

#let sizes = (
  line: 1.4,
  line-compact: 1.35,
  title: 1.75,
  title-line: 2.05,
  subtitle: 1.2,
  subtitle-line: 1.6,
  heading-2: 1.4,
  heading-2-line: 1.7,
  heading-3: 1.12,
  heading-3-line: 1.45,
  notes-heading: 1.1,
  small: 0.85,
  code: 0.78,
)

#let gaps = (
  below: 0.55,
  below-compact: 0.3,
  heading: 0.5,
  tight: 0.25,
  tight-compact: 0.15,
  above-heading-2: 1.0,
  above-heading-3: 0.6,
  above-heading-compact: 0.6,
  note: 0.6,
)

#let metrics = (
  "Libertinus Serif": (ascent: 0.894, descent: 0.246),
  "DejaVu Sans Mono": (ascent: 1901 / 2048, descent: 483 / 2048),
)

// ---- helpers ----

/// A length of `n` logical px: 1 px is 0.75 pt, to four decimals.
#let px(n) = calc.round(n * 0.75, digits: 4) * 1pt

// The line height where a text sets none of its own, as a ratio of its size.
#let phi = 1.618034

/// The body's line height, px.
#let body-line(ctx) = calc.round(
  ctx.size * (if ctx.compact { ctx.sizes.line-compact } else { ctx.sizes.line }),
)

/// The size of small text (captions, notes), px.
#let small(ctx) = calc.round(ctx.size * ctx.sizes.small)

/// The space between the blocks of a list item or a quote, px.
#let tight(ctx) = calc.round(
  body-line(ctx) * (if ctx.compact { ctx.gaps.tight-compact } else { ctx.gaps.tight }),
)

/// `text` arguments for a colour: its fill, and the hairline outline that levels the
/// weight of the glyphs with the terminal's.
#let ink(ctx, colour) = if ctx.embolden > 0 {
  (fill: colour, stroke: px(ctx.embolden) + colour)
} else {
  (fill: colour)
}

/// `body` in a face at `size` px, in line boxes of exactly `line` px.
#let face(ctx, font: none, size: none, line: none, colour: none, weight: none, style: none, body) = {
  let args = (font: font, size: px(size), ..ink(ctx, colour))
  if weight != none {
    args.insert("weight", weight)
  }
  if style != none {
    args.insert("style", style)
  }
  let family = if type(font) == array { font.at(0, default: none) } else { font }
  let m = ctx.metrics.at(family, default: none)
  if m != none {
    let half = (line - (m.ascent + m.descent) * size) / 2
    text(
      ..args,
      top-edge: px(m.ascent * size + half),
      bottom-edge: px(-(m.descent * size + half)),
      body,
    )
  } else {
    // a family with no metrics here: Typst measures it
    context {
      let probe = (font: font, size: px(size))
      let a = measure(text(..probe, top-edge: "ascender", bottom-edge: "baseline", "x")).height
      let d = measure(text(..probe, top-edge: "baseline", bottom-edge: "descender", "x")).height
      let half = (px(line) - (a + d)) / 2
      text(..args, top-edge: a + half, bottom-edge: -(d + half), body)
    }
  }
}

/// `parts` one under the other, each as wide as the column, `gap` px apart.
#let stacked(parts, gap) = if parts.len() == 1 {
  block(width: 100%, parts.first())
} else {
  stack(dir: ttb, spacing: px(gap), ..parts.map(part => block(width: 100%, part)))
}

// ---- inside text ----

/// Inline code: on the surface colour, as tall as the line box of the text it is in,
/// and scaled from that text's size.
#let code-span(ctx, body) = context {
  let size = calc.round(text.size / 0.75pt * ctx.sizes.code)
  highlight(
    fill: ctx.colours.surface,
    top-edge: text.top-edge,
    bottom-edge: text.bottom-edge,
    extent: 0pt,
    text(font: ctx.fonts.code, size: px(size), body),
  )
}

#let link-span(ctx, href, body) = text(..ink(ctx, ctx.colours.accent), body)

#let struck-span(ctx, body) = text(..ink(ctx, ctx.colours.muted), body)

// ---- the rows ----

#let title(ctx, body) = par(face(
  ctx,
  font: ctx.fonts.heading,
  size: calc.round(ctx.size * ctx.sizes.title),
  line: calc.round(ctx.size * ctx.sizes.title-line),
  colour: ctx.colours.text,
  body,
))

#let subtitle(ctx, body) = par(face(
  ctx,
  font: ctx.fonts.body,
  size: calc.round(ctx.size * ctx.sizes.subtitle),
  line: calc.round(ctx.size * ctx.sizes.subtitle-line),
  colour: ctx.colours.muted,
  style: "italic",
  body,
))

/// The abstract: its paragraph set in from both edges of the column, under a
/// small-caps label that is the page's, not the file's.
#let abstract(ctx, body) = {
  let sm = small(ctx)
  let label = par(face(
    ctx,
    font: ctx.fonts.body,
    size: sm,
    line: calc.round(sm * 1.4),
    colour: ctx.colours.muted,
    smallcaps("Abstract"),
  ))
  pad(x: px(calc.round(ctx.size * 1.5)), stacked((label, body), tight(ctx)))
}

/// A heading. TODO and DONE are a small-caps muted label before the text.
#let heading(ctx, level: 2, number: (), todo: none, body) = {
  let (s, g) = (ctx.sizes, ctx.gaps)
  let h2 = level == 2
  let size = calc.round(ctx.size * (if h2 { s.heading-2 } else { s.heading-3 }))
  let line = calc.round(ctx.size * (if h2 { s.heading-2-line } else { s.heading-3-line }))
  let words = if todo == none {
    body
  } else {
    text(..ink(ctx, ctx.colours.muted), smallcaps(todo))
    " "
    body
  }
  let above = calc.round(
    body-line(ctx)
      * (if h2 { g.above-heading-2 } else { g.above-heading-3 })
      * (if ctx.compact { g.above-heading-compact } else { 1.0 }),
  )
  pad(top: px(above), par(face(
    ctx,
    font: ctx.fonts.heading,
    size: size,
    line: line,
    colour: ctx.colours.text,
    weight: 700,
    words,
  )))
}

#let paragraph(ctx, align: none, body) = {
  let p = par(face(
    ctx,
    font: ctx.fonts.body,
    size: ctx.size,
    line: body-line(ctx),
    colour: ctx.colours.text,
    body,
  ))
  if align == "right" {
    std.align(right, p)
  } else if align == "center" {
    std.align(center, p)
  } else {
    p
  }
}

/// The blocks inside a list item or a quote.
#let flow(ctx, parts) = stacked(parts, tight(ctx))

// A box drawn, not typeset: it needs no glyph from any font.
#let checkbox(ctx, done) = {
  let c = if done { ctx.colours.muted } else { ctx.colours.text }
  let (s, sw) = (10, 1.25)
  let (base, line) = (ctx.size, body-line(ctx))
  let family = if type(ctx.fonts.body) == array { ctx.fonts.body.first() } else { ctx.fonts.body }
  let m = ctx.metrics.at(family, default: ctx.metrics.at("Libertinus Serif"))
  let baseline = m.ascent * base + (line - (m.ascent + m.descent) * base) / 2
  let tick = if done {
    place(top + left, curve(
      stroke: px(1) + c,
      curve.move((px(s * 0.2), px(s * 0.55))),
      curve.line((px(s * 0.42), px(s * 0.78))),
      curve.line((px(s * 0.82), px(s * 0.18))),
    ))
  }
  box(width: 100%, height: px(line), place(
    top + left,
    dx: px(2 + sw / 2),
    dy: px(baseline - s + sw / 2),
    box(width: px(s - sw), height: px(s - sw), stroke: px(sw) + c, tick),
  ))
}

/// A list with tasks in it: a checkbox for each, the list's mark for the others.
#let task-list(ctx, ordered: false, start: 1, items) = {
  let cells = ()
  for (i, item) in items.enumerate() {
    cells.push(if item.done == none {
      par(face(
        ctx,
        font: ctx.fonts.body,
        size: ctx.size,
        line: body-line(ctx),
        colour: ctx.colours.accent,
        if ordered { str(start + i) + "." } else { "•" },
      ))
    } else {
      checkbox(ctx, item.done)
    })
    cells.push(item.body)
  }
  grid(
    columns: (px(calc.round(ctx.size * (if ordered { 1.6 } else { 1.3 }))), 1fr),
    row-gutter: px(tight(ctx)),
    ..cells,
  )
}

/// A list with no tasks: the style's `task-list` of items that are none.
#let list(ctx, ordered: false, start: 1, items) = (ctx.style.at("task-list"))(
  ctx,
  ordered: ordered,
  start: start,
  items.map(body => (done: none, body: body)),
)

/// A quote: on the surface colour, with a 3 px bar of the accent at its left.
#let quote(ctx, body) = grid(
  columns: (px(3), 1fr),
  fill: (x, y) => if x == 0 { ctx.colours.accent } else { ctx.colours.surface },
  [],
  block(width: 100%, inset: (x: px(ctx.size), y: px(calc.round(ctx.size * 0.5))), body),
)

#let epigraph(ctx, footer: none, body) = {
  let (line, sm) = (body-line(ctx), small(ctx))
  let parts = (
    par(face(
      ctx,
      font: ctx.fonts.body,
      size: ctx.size,
      line: line,
      colour: ctx.colours.text,
      style: "italic",
      body,
    )),
  )
  if footer != none {
    parts.push(align(right, par(face(
      ctx,
      font: ctx.fonts.body,
      size: sm,
      line: sm * phi,
      colour: ctx.colours.muted,
      {
        "—\u{a0}"
        footer
      },
    ))))
  }
  pad(
    x: px(calc.round(ctx.size * 1.5)),
    y: px(calc.round(line * 0.3)),
    stacked(parts, calc.round(ctx.size * 0.5)),
  )
}

/// A block of code. A line is 1.3 of the size code had before it was scaled to the serif.
#let code(ctx, lang: none, body) = block(
  width: 100%,
  fill: ctx.colours.surface,
  radius: px(3),
  inset: px(calc.round(ctx.size * 0.75)),
  face(
    ctx,
    font: ctx.fonts.code,
    size: calc.round(ctx.size * ctx.sizes.code),
    line: calc.round(ctx.size * ctx.sizes.code * 1.3 / 0.92),
    colour: ctx.colours.text,
    raw(block: true, lang: lang, body),
  ),
)

/// A table: a rule under the header and a fainter one under each row.
#let table(ctx, columns: (), align: (), header: (), rows: ()) = {
  let inset = (x: px(calc.round(ctx.size * 0.4)), y: px(calc.round(body-line(ctx) * 0.25)))
  let widths = columns.map(px)
  let row(cells, colour) = (
    grid(columns: widths, ..cells.map(cell => block(width: 100%, inset: inset, cell))),
    rect(width: 100%, height: px(1), fill: colour),
  )
  let parts = row(header, ctx.colours.muted)
  for cells in rows {
    parts += row(cells, ctx.colours.rule)
  }
  // on pages that follow one another, a table breaks between its rows
  if ctx.at("paged", default: false) {
    parts.join()
  } else {
    stack(dir: ttb, ..parts)
  }
}

#let figure(ctx, number: (), caption: none, body) = {
  let (line, sm) = (body-line(ctx), small(ctx))
  let parts = (align(center, body),)
  if caption != none {
    parts.push(align(center, par(face(
      ctx,
      font: ctx.fonts.body,
      size: sm,
      line: calc.round(sm * 1.4),
      colour: ctx.colours.muted,
      style: "italic",
      caption,
    ))))
  }
  pad(y: px(calc.round(line * 0.3)), stacked(parts, calc.round(line * 0.4)))
}

/// A diagram is drawn as the style's figure.
#let diagram(ctx, number: (), caption: none, body) = (ctx.style.figure)(
  ctx,
  number: number,
  caption: caption,
  body,
)

/// A thematic break: ⁂ built from the text font's own asterisk, so that no font
/// outside the built-ins is needed.
#let rule(ctx) = {
  let (size, line) = (ctx.size * 0.8, ctx.size * phi)
  let star(dx, dy) = place(top + left, dx: px(dx), dy: px(dy), face(
    ctx,
    font: ctx.fonts.body,
    size: size,
    line: line,
    colour: ctx.colours.muted,
    "*",
  ))
  pad(y: px(body-line(ctx) * 0.3), align(center, box(width: px(size * 1.1), height: px(line), {
    star(size * 0.3, -size * 0.1)
    star(0, size * 0.34)
    star(size * 0.6, size * 0.34)
  })))
}

#let bar(ctx, buttons) = {
  // the surface parts the bar from the page; a hairline between the buttons
  let hair = (paint: ctx.colours.rule, thickness: px(1))
  let size = small(ctx)
  block(width: 100%, height: 100%, fill: ctx.colours.surface, stack(
    dir: ltr,
    ..buttons.enumerate().map(((i, b)) => box(
      width: px(b.width),
      height: 100%,
      stroke: if i > 0 { (left: hair) } else { none },
      align(center + horizon, face(
        ctx,
        font: ctx.fonts.body,
        size: size,
        line: size * 1.3,
        colour: if b.lit { ctx.colours.accent } else { ctx.colours.text },
        b.label,
      )),
    )),
  ))
}

#let notes-heading(ctx) = {
  let line = body-line(ctx)
  let size = calc.round(ctx.size * ctx.sizes.notes-heading)
  stack(
    dir: ttb,
    v(px(line)),
    rect(width: 100%, height: px(1), fill: ctx.colours.muted),
    v(px(calc.round(line * 0.6))),
    par(face(
      ctx,
      font: ctx.fonts.body,
      size: size,
      line: size * phi,
      colour: ctx.colours.text,
      style: "italic",
      "Notes",
    )),
  )
}

#let note(ctx, number: 1, body) = {
  let sm = small(ctx)
  par(face(
    ctx,
    font: ctx.fonts.body,
    size: sm,
    line: calc.round(sm * 1.45),
    colour: ctx.colours.text,
    body,
  ))
}

/// A block that could not be drawn, as its message. The red is no colour of the twelve.
#let error(ctx, message) = {
  let sm = small(ctx)
  par(text(
    font: ctx.fonts.code,
    size: px(sm),
    top-edge: px(sm * 1.1),
    bottom-edge: px(-sm * 0.5),
    fill: rgb("#c0392b"),
    "⚠ " + message,
  ))
}

// ---- around the rows ----

/// The space below a row of `kind`.
#let gap(ctx, kind) = {
  let g = ctx.gaps
  let below = if ctx.compact { g.below-compact } else { g.below }
  px(if kind == "heading" {
    calc.round(body-line(ctx) * below * g.heading)
  } else if kind == "notes-heading" or kind == "note" {
    calc.round(small(ctx) * g.note)
  } else {
    calc.round(body-line(ctx) * below)
  })
}

/// The set and show rules of every page.
#let setup(ctx, theme, body) = {
  set page(margin: 0pt, fill: ctx.colours.page)
  set par(
    leading: 0pt,
    spacing: 0pt,
    justify: ctx.justify,
    linebreaks: if ctx.justify { "optimized" } else { "simple" },
  )
  set text(
    font: ctx.fonts.body,
    fill: ctx.colours.text,
    lang: "en",
    hyphenate: ctx.justify,
    number-type: "lining",
    overhang: ctx.justify,
  )
  set block(spacing: 0pt)
  set raw(theme: theme, tab-size: 4)
  show raw: set text(font: ctx.fonts.code, size: 1.25em, stroke: none)
  // the outline in each token's own colour, not the text's
  show raw: it => if ctx.embolden > 0 and ctx.hairline.code {
    show std.text: t => context std.text(stroke: px(ctx.embolden) + std.text.fill, t)
    it
  } else {
    it
  }
  show raw.line: it => it.body
  body
}

// ---- stet's own ----

#let colour-names = (
  "page",
  "text",
  "muted",
  "line",
  "surface",
  "accent",
  "rule",
  "keyword",
  "call",
  "string",
  "number",
  "comment",
)

/// The colours of a style (`style` is `dictionary(s)`): house's twelve for each mode
/// with the style's laid over them, as the style wrote them. stet reads them when it
/// loads a style, and takes none that is not "#rrggbb".
#let stet-colours(style) = {
  let theirs = style.at("colours", default: (:))
  if type(theirs) != dictionary {
    panic("colours must be a dictionary")
  }
  let out = (:)
  for mode in ("light", "dark") {
    let over = theirs.at(mode, default: (:))
    if type(over) != dictionary {
      panic("colours." + mode + " must be a dictionary")
    }
    let merged = colours.at(mode)
    for name in colour-names {
      if name in over {
        merged.insert(name, over.at(name))
      }
    }
    out.insert(mode, merged)
  }
  out
}

/// `ctx`: the pane's values, and the style's (`dictionary(s)`) laid over house's.
#let stet-context(style, pane) = {
  let laid(name, ours, ok, what) = {
    let theirs = style.at(name, default: (:))
    if type(theirs) != dictionary {
      panic(name + " must be a dictionary")
    }
    for (key, value) in theirs {
      if not ok(value) {
        panic(name + "." + key + " must be " + what)
      }
    }
    ours + theirs
  }
  let number(v) = type(v) == int or type(v) == float
  let family(v) = type(v) == str or (type(v) == array and v.len() > 0 and v.all(f => type(f) == str))
  let face-metrics(v) = (
    type(v) == dictionary and number(v.at("ascent", default: none)) and number(v.at("descent", default: none))
  )
  let mode = stet-colours(style).at(if pane.dark { "dark" } else { "light" })
  let shades = (:)
  for (name, c) in mode {
    if type(c) != str or c.match(regex("^#[0-9a-fA-F]{6}$")) == none {
      panic("colours." + name + " must be a colour as \"#rrggbb\"")
    }
    shades.insert(name, rgb(c))
  }
  pane + (
    style: style,
    colours: shades,
    fonts: laid("fonts", fonts, family, "a string or an array of strings"),
    sizes: laid("sizes", sizes, number, "a number"),
    gaps: laid("gaps", gaps, number, "a number"),
    metrics: laid("metrics", metrics, face-metrics, "(ascent: …, descent: …)"),
    hairline: laid("hairline", hairline, v => type(v) == bool, "true or false"),
  )
}

/// What stet draws a diagram's SVG with, read before any page: the body's
/// families, in order, and whether its labels take the outline.
#let stet-diagram(style) = {
  let body = (fonts + style.at("fonts", default: (:))).body
  let lines = hairline + style.at("hairline", default: (:))
  (
    font: if type(body) == array { body } else { (body,) },
    hairline: lines.diagram,
  )
}

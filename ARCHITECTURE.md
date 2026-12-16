# stet architecture

What is built in stet 0.1.0: one Rust program, a cargo crate at the root of the repository. It has about 17,000 lines of Rust, tests included, about 800 lines of Typst in its two built-in styles, and one vendored crate.

Before this stet there was one in TypeScript, with a separate render daemon. Its code is not in this repository. Comments in `src` that name `doc.ts`, `review.ts`, `launcher.ts` or `ui/app.ts` point at those files.

## The big picture

stet is a terminal program that runs in a Rex pane. It reads a markdown file and turns it into a list of **blocks**: paragraphs, lists, tables, code, figures and notes. Each block becomes one **row** of the page. A **style**, a Typst file, says how each kind of row is drawn. Typst typesets every row into PNG images, and the terminal shows them with kitty graphics. Sections of the page fold, which hides rows and typesets nothing.

The reader selects a row and sends it to an agent's Rex pane, as a quote pasted into the prompt or as a note (a comment, a question or a revision request). Every one is also written to `FILE.review.jsonl`.

[ADR 0001](docs/adr/0001-a-page-is-rows-of-images.md) says why it is built this way, and what each choice was weighed against.

```mermaid
flowchart TD
  F[(plan.md)] --> W[watch thread: notify]
  W -->|FileChanged| UI[UI thread: app.rs]
  F --> P[doc.rs: markdown to blocks]
  UI --> P
  P --> K[typeset.rs: one Typst page per row, id and key]
  S[(house.typ, tufte.typ, ~/.config/stet/styles)] --> SR[style.rs: the style, tried once]
  SR --> K
  S --> W
  W -->|StyleChanged| UI
  K --> Q{PNGs in the cache?}
  Q -->|yes| V[view.rs: rows as lines of the pane]
  Q -->|no| T[render thread: warm Typst world]
  T --> C[(~/.cache/stet/tiles-rs)]
  T -->|Rendered| UI
  C --> V
  V --> I[images.rs: send once, keep under a budget]
  I --> D[draw.rs + ratatui-image: placeholder cells]
  D --> X[Rex pane: Mac or phone]
  X -->|keys, mouse, taps| IN[input thread]
  IN -->|Term| UI
  UI --> R[review.rs]
  R -->|rex send| AG[agent pane]
  R --> J[(FILE.review.jsonl)]
```

## Modules

All paths are under `src/`.

### Entry

| Module | Role |
|---|---|
| `main.rs` | Picks the command: `--version`, `--licenses`, `open`, `skill`, `style`, or the viewer. Maps failures to exit codes: 2 for a usage error, 1 for anything else. |
| `cli.rs` | Parses `stet FILE [--agent BLOCK] [--style NAME]`. Holds the usage text. `STET_AGENT` stands in for `--agent`. A `.org` file is refused by name, here and in `stet open`: The TypeScript stet read org and this one does not. |
| `demo.rs` | `stet demo`: the tour (`sample/demo.md`, compiled in) written to `demo/stet-tour.md` in the cache folder, then shown as `stet FILE` shows a file. |
| `open.rs` | `stet open FILE [--focus] [--style NAME]`. Splits a pane to the right of the agent's (`rex run … --split right --ratio 45`), running this same binary with `--agent`, and with `--style` when one was given. It records the new pane in `$STET_CACHE/panes/<agent>` and closes the pane it recorded before, so there is one stet pane per agent pane. |
| `skill.rs` | `stet skill setup\|status\|remove\|show`. The skill text is `skills/stet/SKILL.md`, compiled in. It installs to `~/.claude/skills/stet` and `~/.agents/skills/stet`, marks what it installed, and never overwrites a skill it did not install unless `--force`. |
| `licenses.rs` | `stet --licenses`: prints `NOTICES.txt`, compiled in. `tests/notices.rs` generates that file and checks it against `Cargo.lock`. |
| `cache.rs` | The cache root: `$STET_CACHE`, else `$XDG_CACHE_HOME/stet`, else `~/.cache/stet`. Images go in `tiles-rs/` under it. |

### Document

| Module | Role |
|---|---|
| `doc.rs` | Markdown → `Vec<Block>` with pulldown-cmark. Blocks are the title, subtitle, headings, flow (paragraphs, lists, tables, code, quotes), figures, epigraphs, rules and errors. Footnotes are gathered as notes for the end. It follows what `marked` made of the same source in the TypeScript stet, because the golden fixtures hold it to that. |
| `diagram.rs` | Mermaid source → SVG with `mermaid-rs-renderer`, in the style's body fonts and colours (`Style.diagram`, read by the probe from house's `stet-diagram`), its labels outlined as the text is when the style's `hairline.diagram` is on. Typst sets the SVG with `image()`. The renderer can panic on input it does not know; the panic is caught and becomes that row's error. |
| `style.rs` | Which style, and the style itself: `choose` and `resolve` find it by name, `Style::load` tries it and reads its colours and its files. Also `stet style list\|show NAME\|path`. See [Styles](#styles). |
| `styles/` | `house.typ` and `tufte.typ`, compiled in. `house.typ` holds all the drawing: one Typst function per kind of row, and the values they read. Its header comment is the reference for writing a style. `tufte.typ` is house with other colours. |
| `typeset.rs` | Builds Typst source: one `#page` per row (as wide as the page, height auto), each a call of the active style's function for that kind of row, under a preamble that imports the style and builds `ctx`. It also gives each row its two names, below, its number, and marks the abstract's row (`lead`). It only builds strings: every size, colour, face and gap is the style's. |
| `page.rs` | The size of the page from the pane and the device: its columns, its width in px, the scale, and the tallest piece an image may be. Holds the two image budgets, and `Device`: the Mac, or the phone, whose gutters are one column each side, not one left and two right. On the phone the tallest piece is the budget's alone, not held to the pane, whose height the on-screen keyboard changes. |

**A row has two names.** Its **id** is a hash of the block as written. The scroll anchor, the selection, the marks and the review file go by it, so they survive a resize. Its **key** is a hash of the block and of everything that decides how it looks: the page width, whether the page has a side margin of its own (the phone's has none), the scale, the type settings, the style's hash (over its files and its fonts' stamp, see [Styles](#styles)), the row's number, and for a figure the image file's bytes. The id never depends on the style. The image files and the terminal's images go by it, so a block that did not change keeps its images after an edit, and a resize makes new ones. The key also takes in `VERSION` (`rs-7` now), which is raised whenever the typesetting changes, so images cached by an older stet are not reused.

**A row's number** is what a style may number it by: a heading's path (`(2, 1)` for the first `###` under the second `##`), a figure's or a note's ordinal. Rows are separate pages, so Typst's counters cannot do this. The number is in the key, so a new section typesets the headings after it again. Neither built-in style prints the numbers.

**The abstract is a row's mark, not a block.** `doc.rs` does not know it: the abstract is a paragraph block like any other. When `typeset.rs` builds the rows it marks one as the lead: the block after the title (after the subtitle, if there is one) when that block is a plain paragraph. A marked row is set in by 1.5 em from both edges of the column, under a small-caps label. Its id is the paragraph's, so review entries written before there was an abstract still find it. Its key takes the mark in, so it gets images of its own. The screen knows the row as kind `abstract`.

### Rendering

| Module | Role |
|---|---|
| `render/mod.rs` | The render thread and its protocol (below). |
| `render/world.rs` | The compiler's view of the outside: the fonts (a job's fonts folder, then the system's when a job asks for them, then those compiled in: stet's own from `fonts/`, Literata and ET Book, and Typst's from `typst-assets`), the generated main file, and files by path, a job's in-memory files before the disk. |
| `render/compile.rs` | Runs a request: typesets its pages as one document, rasterises them in parallel, cuts tall pages into pieces, and writes the PNGs. If the compiler reports errors, the pages they point into are left out and the rest is compiled again, so one bad page does not take the others with it. An error that names no page is looked for page by page (see [Styles](#styles)). |
| `render/pdf.rs` | The whole document as a PDF (`make`): the rows of every block, their pictures made ready for the PDF's own typesetter, `Typesetter::document`'s one source compiled once in a world of its own, and `typst_pdf::pdf`. Not the render thread's work: `app/pdf.rs` runs it on a thread per PDF, writes the file under the image cache (`pdf/HASH/NAME.pdf`), runs `rex open` on it and answers the UI thread with `Msg::Pdf`. The pages are a `Layout` (`typeset.rs`): print on paper for the Mac, the pane as pages for the phone; the style is told `ctx.paged`, at which house's table breaks between its rows. |
| `render/probe.rs` | Tries a style before it is used: compiles a preamble and some pages in a world of its own, on a thread of its own, for at most 2 s. It says how many pages were drawn, which files were read and which font families nobody had. |

### Screen

| Module | Role |
|---|---|
| `app.rs` | The UI thread: startup, the event loop, the cell size and the device, drawing a frame. It asks Rex which device shows the pane (`Review::device`, `rex::device_of`) at start and when the pane's columns or cells change, before it sizes the page: a move to another device changes them, and the phone's keyboard, which changes only the lines, is not asked about. On the phone it keeps the phone's client and asks it to show the keyboard when a line to type opens, to hide it when the line closes, and to hide it after a tap that leaves none open (`App::keyboard`). |
| `app/rows.rs` | Reads the file, builds the rows, submits render jobs, takes their answers, and re-reads on a change. A bar's answer (its key starts with `b`, a row's with `t`) goes to `app/bar.rs`. |
| `app/keys.rs` | What an action does: scrolling, the selection, the folds, the search, the quote and the note. It also decides what a tap is on: the bar's word, a fold mark, or a row. |
| `app/bar.rs` | The phone's bar as an image the style typesets: its look for the pane (the buttons of the mode over their columns, the lit `outline`), `Typesetter::bar`'s page for it asked of the render thread once per look or found in the cache, and its image in an `Images` of its own, outside the rows' budget, since it is always on screen. A bar that fails is logged and its labels stand in. |
| `view.rs` | The scroll model. Every row has a height in lines: its images' rows of cells, or its wrapped text. Where a row is, what is on screen and which row a click hit are arithmetic over those heights. It keeps the reading place across a new layout by row id and the fraction of the row scrolled past. It holds the fold (below). |
| `images.rs` | The images the terminal holds. A piece is sent once under a kitty id and placed by placeholder cells from then on. It deletes images by id to stay under the budget, furthest from the screen first. Making a piece (decode, pad, encode) is measured when it is made, not when it is sent, and `take_made` hands the measurements to the meter. |
| `draw.rs` | A frame: each row on screen as its images, or as its text, dimmed, until it has them; the selection bar and the fold marks (`▸` folded, `▾` open) in the left gutter; the changed (amber) and noted (blue) marks in the right gutter; the bar on the last line, which ends in the word `outline`. On the phone the page and its gutters are filled with the style's paper (`Ink`), the stand-in text and fold marks are in its muted colour, and the changed and noted marks are not drawn: the view keeps them for the Mac. On the phone the bar is one line, on the style's surface: the bar's image, or until it is made its labels as text in their columns (`draw::buttons`, `phone_bar`), `↑ ↓ quote note outline pdf` on the page, and while a line is typed that line as text with `cancel` and `send` or `find` in the right 18 columns; a status shows over the page's last line, on the paper (`overlay`). |
| `input.rs` | Keys and mouse events → actions. Two-key bindings (`gg`, `zM`), the note prompt, the search line, and taps: a press and a release on the same line or the next, which carry the column as well as the line. It holds `FOLD_ZONE`, the width of a fold mark's target. While a line is typed it passes on presses and releases, for the phone's buttons, and `keys::tap` takes no other tap. |
| `backend.rs` | A ratatui backend that never clears the whole screen (see the Rex rules). |
| `out.rs` | Everything written to the terminal goes through it. It counts bytes, image uploads and the time spent writing, per frame, and copies every byte to `STET_REC`. Its meter writes `STET_BYTES`: a `piece` line per image made, the `frame` line, and the `total` when stet is quit. |
| `log.rs` | `STET_LOG`: one line per event. `verify.sh` drives stet by waiting on its `idle` lines. |

**The fold** is all in `view.rs`, and nothing outside the screen knows of it.

- **Sections.** A head is a heading, the title or the "Notes" row. Its section is the rows under it up to the next head. The subtitle and the abstract are in no section, so they are never hidden, and neither is any head.
- **The state** is one default (`outline`: every section folded, or every one open) and the set of heads that differ from it, by row id. `zM` and `zR` set the default and empty the set; a toggle puts a head in the set or takes it out. A head keeps its fold through an edit by its id, and a new head, or one whose text changed, follows the default. Nothing is saved between runs.
- **A hidden row is 0 lines tall.** Scrolling, the hit test, what is on screen and the image budget are arithmetic over the rows' heights, so they leave hidden rows out with no other change. `draw.rs` places no image for one.
- **Folding changes no id and no key and submits no render job.** The images of hidden rows stay in the cache, so opening a section typesets nothing.
- **The selection** passes over hidden rows. When a fold hides the selected row, its head is selected.
- **The reading place** is kept across a fold as across a new layout, by row id. When the row at the top of the pane is hidden, the place falls to its head. The folded page is often shorter than the pane and is then shown from its top, so the place cannot be read back from the pane: `zM` stores it (`kept`) and `zR` goes back to it, to the row and not only its head. A reader who has moved in the outline is not taken back: a scroll that moves the pane, the selection of another row and a toggle each forget the stored place. `zR` then leaves the selected row on its line when it is on screen, and failing that the row at the top of the pane at the top.
- **Marks.** A head with rows under it has `▸` when folded. While any row is hidden, an open head with rows has `▾`. A head with no rows has neither. A folded head shows the changed and noted marks of its hidden rows with its own. On a selected head the fold mark stands in the selection bar's place, in its colour, on the head's first line.
- **Taps.** A tap is a place: a column and a line. On the bar's line it counts only on `outline` (`draw::outline_zone`), where it folds all or opens all. On a row with a fold mark, a tap left of `page_left + FOLD_ZONE` (5 columns from the page's left, and the pane's margin beside it) toggles that section and does not select. Any other tap on a row selects it, or quotes the selected one. On the phone a tap in a button's columns on the bar does what the button's key does (`keys::press`); every column is a button's, but for the typed line's while a line is typed, which take no tap.
- **The bar's word.** `outline` is at the right of the bar, in the accent colour while the default is folded. The bar's text stops two columns short of it. A status too long for that takes the whole bar; the word is then not drawn and `outline_zone` is empty, so no tap lands on a word that is not there. The key hints are shown whole or not at all, as many as fit. The first key of a two-key binding shows in the column left of the word, or in the bar's last column when the word is not drawn.
- **Search** reaches hidden rows: a match has its section opened before it is selected.

### Review

| Module | Role |
|---|---|
| `review.rs` | Sends quotes and notes to the agent pane and appends them to `FILE.review.jsonl`. |
| `rex.rs` | Runs the `rex` CLI. It is a trait, so tests use a fake that records the commands. `device_of` names the device showing a pane: the phone while its owner (`rex block call size`) is a client whose `info.platform` in `rex client list --json` is `ios`; the Mac otherwise, and whenever Rex does not say. It returns the phone's client id with the device; `keyboard_action` names the iOS app's `client.keyboard.show` and `hide`, which it takes from a program only with Remote Control on in its Settings under General. |
| `watch.rs` | The two watches: the document's, and the config folder's. |
| `msg.rs` | The one message type the other threads send the UI thread. |

### Vendored

`vendor/ratatui-image` is ratatui-image 11.1 with stet's patches:

- the kitty id of an image can be read (`Kitty::id()`, `SlicedProtocol::kitty_id()`), so stet can delete an image by id;
- the cell size can be set after the picker is made (`Picker::set_font_size()`);
- an upload names the cells it covers (`c=`, `r=`);
- uploads can be zlib-compressed (`Picker::set_kitty_compression()`).

It is a workspace member so that its own tests run. Nothing else in it is changed.

## Threads

Every thread but the UI thread talks to it over one channel of `Msg`.

- **UI thread** (`main`). It owns the terminal, the view and all the state. It blocks on the channel, handles every message that is waiting, and draws one frame if anything changed. It never typesets. It does run `rex send` itself, so a quote or a note holds the page for as long as that command takes.
- **Input thread** (`stet-input`). It reads terminal events (keys, mouse, paste, resize) and sends each as `Msg::Term`.
- **Render thread** (`stet-render`). One per process, so the Typst world stays warm. It takes jobs and answers with `Msg::Rendered`.
- **Watch thread.** `notify` watches the file's directory, so a file replaced by a rename is still followed. Events within 100 ms are one change. It sends `Msg::FileChanged` only when the file's time or size differs from what it last saw.
- **Config watch.** A second `notify` watch, on stet's config folder, sends `Msg::StyleChanged` (see [Styles](#styles)).
- **Style thread** (`stet-style`). Short-lived, one per probe of a style. The UI thread waits for it for at most 2 s; one that runs over is left to end by itself.
- **Focus thread** (`stet-focus`). Short-lived, one per quote or note sent. It moves the reader's device to the agent pane, which can take several tries of 400 ms.
- **Keyboard thread** (`stet-keyboard`). One per run, started on the phone's first keyboard request. It sends the requests in the order they were made, so a hide never overtakes the show after it, and logs a refusal.

A panic on the UI thread restores the terminal before it is printed. A panic on the render thread is caught there and reported as an error, so the UI never waits for an answer that will not come.

## The render protocol

The UI thread sends a `Job`. The render thread answers with `Rendered` messages.

A **`Job`** carries:

- `generation`: a number the UI raises on every new layout;
- `pages`: `(key, Typst source)` pairs, each source making exactly one page;
- `preamble`: the imports of house and of the style, `ctx`, and the style's set and show rules (`setup`);
- `files`: in-memory files by path, which shadow the disk: the syntax theme, the diagrams' SVGs, and every file of the style, as the bytes that were read and hashed when it was loaded;
- `sealed`: the style's folder. A file under it that is not in `files` is not read from disk: the page that asks for it fails;
- `fonts`: the fonts folder and its stamp. The render thread scans the folder again when either differs from the last job's;
- `scale`: physical px per logical px;
- `split_h`: the tallest a piece may be, in physical px;
- `dir`: where the PNGs go;
- `system_fonts`: whether to scan the system fonts: the document or the style names a family stet does not carry.

The answers are:

- **`Page { generation, key, w, h, pieces }`**: the page is on disk as `KEY-0.png`, `KEY-1.png`, …, top to bottom, each with its height.
- **`Error { generation, key, message }`**: a page that failed, or (with no key) a job that could not run. The UI typesets a failed page once more as an error row that shows the message.
- **`Done { generation, ms }`**: once per job, after everything else of it.

Rules:

- **Cancelling.** On a resize or a file change the UI raises the generation and calls `cancel_before`. The render thread drops queued jobs of older generations and stops a running one before its next page's image. The UI ignores answers of an older generation.
- **Order.** The UI submits the rows the cache has no images of, closest to the top of the screen first. A long job, one of more than 24 pages, is run as two requests, its first 12 pages ahead of the rest, so the first screen does not wait for the whole document.
- **The cache is the file system.** Before submitting, the UI looks for `KEY-0.png` in the cache directory; a row whose files are there needs no job. Nothing is ever invalidated: a new look gives a new key.

## Styles

A style is a Typst file that has one function per kind of row. `typeset.rs` writes each row as a call of the active style's function: the preamble imports the built-in house as `house` and the active style as `s`, builds `ctx`, and a paragraph's page is `s.paragraph(ctx, …)`. A user's style starts `#import "house.typ": *` and redefines some names, so the names it leaves alone are house's.

Typst binds a name where it is defined, so a style's new `colours` would not by itself reach house's `heading`. Two rules make a redefinition reach everything:

- **Values go through `ctx`.** House's functions never read `colours` or `fonts` from their own file. They read `ctx`, which `stet-context` builds from the active style's values laid over house's.
- **Nested calls are generated, or go through `ctx.style`.** The paragraphs inside a list item, a quote, a table cell and the abstract are written by `typeset.rs` as `s.paragraph` calls. Where a house function draws another kind itself (`diagram` draws a `figure`), it calls `(ctx.style.figure)(ctx, …)`.

### The interface

`src/styles/house.typ`'s header comment is the reference; this is its outline. Every function takes `ctx` first. Numbers in `ctx` and in arguments are logical px, and `px(n)` makes a length.

| Name | What it is |
|---|---|
| `colours` | `(light: (…), dark: (…))`, each with `page text muted line surface accent rule keyword call string number comment`, as `"#rrggbb"` strings |
| `fonts` | `(body: …, heading: …, code: …)`: family names |
| `sizes`, `gaps` | ratios of the body size, and of the body line |
| `hairline` | `(code: …, diagram: …)`: where the `embolden` outline is drawn beyond the text. In code it takes each token's colour; on a diagram's labels, each label's fill, scaled to the drawn size. tufte turns both off, keeping its pixels |
| `metrics` | per family, `(ascent: …, descent: …)` per em: the measured constants of Libertinus Serif and DejaVu Sans Mono. A family that is not there is measured by Typst |
| `title(ctx, body)`, `subtitle(ctx, body)`, `abstract(ctx, body)` | `abstract`'s body is a generated `s.paragraph` call |
| `heading(ctx, level: 2, number: (), todo: none, body)` | `todo` is `"TODO"`, `"DONE"` or `none` |
| `paragraph(ctx, align: none, body)` | `align` is `none`, `"right"` or `"center"` |
| `list(ctx, ordered: false, start: 1, items)` | `items`: an array of contents, each a generated `s.flow` call |
| `task-list(ctx, ordered: false, start: 1, items)` | `items`: an array of `(done: true/false/none, body: content)`; used when any item is a task |
| `flow(ctx, parts)` | the blocks inside a list item or a quote, stacked |
| `quote(ctx, body)`, `epigraph(ctx, footer: none, body)`, `code(ctx, lang: none, body)` | `code`'s body is a string |
| `table(ctx, columns: (), align: (), header: (), rows: ())` | `columns` are px widths from Rust; cells are generated `s.paragraph` calls |
| `figure(ctx, number: (), caption: none, body)`, `diagram(ctx, number: (), caption: none, body)` | `body` is a generated `image(…)` |
| `rule(ctx)`, `notes-heading(ctx)`, `note(ctx, number: 1, body)`, `error(ctx, message)` | |
| `code-span(ctx, body)`, `link-span(ctx, href, body)`, `struck-span(ctx, body)` | inside text; bold and italic are Typst's `strong` and `emph` |
| `gap(ctx, kind)` | the space below a row of that kind, as a length; `kind` is the row function's name |
| `setup(ctx, theme, body)` | the document's set and show rules |
| `stet-context(style, pane)` | house's only: builds `ctx`, and checks the types of the style's values so that a bad one fails with a plain message |
| `stet-colours(style)` | house's only: each mode's twelve colours, house's with the style's laid over them |

`ctx` holds the pane's `page`, `width`, `wide`, `size`, `dark`, `compact`, `justify`, `embolden` and `scale`; the active style's `colours` (the mode's twelve, as Typst colours), `fonts`, `sizes`, `gaps`, `metrics` and `hairline`; and `style`, the active style's module as a dictionary.

**The bar** is typeset by the style too: `bar(ctx, buttons)` in `house.typ` draws the phone's buttons on the style's surface, a hairline between them, the lit one in the accent; stet gives it a page as wide as the pane and one line tall, and each button's width from the columns its taps use.

**What stays in Rust:** parsing, the split into rows, each page's width and side margins, the column widths of a table, the syntax theme file, figures and diagrams as images, the ids and keys, and the terminal's cells. The gap below a row is the style's (`gap`); the space above the first row is stet's. The terminal takes the accent from the style: the selection bar, a selected heading's fold mark and the lit `outline`. The amber and blue marks are constants. On the Mac stet paints no cell backgrounds; on the phone it fills the page and its gutters with the style's `page` colour and draws on it in `muted`, so the page reads edge to edge, and the page has no side margin of its own (`Settings::margin`).

### Where a style is found

- **Which name:** `--style`, else `STET_STYLE`, else `style = "NAME"` in `config.toml`, else `house` (`style::choose`). `config.toml` is read line by line for that one key; any other line is logged and passed over.
- **Which file:** `house` and `tufte` are compiled in. Any other name is `NAME.typ` in `$XDG_CONFIG_HOME/stet/styles/`, else `~/.config/stet/styles/` (`style::resolve`). A name is letters, digits, `_` and `-`, so it is never a path.
- **The built-ins shadow the disk.** For the compiler they are in a folder that exists only in memory, and beside every user style too, so `"house.typ"` always imports the built-in. A user file named `house.typ` or `tufte.typ` is never read; the log says so, and the bar when it has nothing else to say.
- **Fonts.** A user style is loaded with the fonts folder, `…/stet/fonts/`. The system's fonts are scanned only for a style that names a family found in neither the folder nor the binary. A family nobody has is logged once, `font not found: FAMILY`, the family as Typst names it, in lower case.

### The probe

`Style::load` tries a style before any page is drawn with it, through `render/probe.rs`. A probe compiles in a Typst world of its own, on a thread of its own (`stet-style`), under `catch_unwind`, and the caller waits at most 2 s for it. A style is probed twice:

1. **The colours.** A document with no page, whose only content is the metadata: `house.stet-colours(style)`, and `house.stet-diagram(style)` under `diagram`. This gives both modes' colours as strings, and the diagrams' fonts and whether their labels are outlined. The syntax theme, the diagrams and the terminal's accent are made from them, and none of those can ask Typst.
2. **The sample.** One row of every kind (`typeset::sample`), light, 800 px wide, compiled as the render thread compiles a job. It shows whether the style can draw at all, and which font families it did not find.

Both probes record every file the compiler read. Those bytes are the style's `files`. The style's **hash** covers them, and the stamp of the fonts it may be set in: the path, size and time of every file in the fonts folder, and of the system's font folders when the style needs those.

**A style is broken only when no row can be drawn with it:** a probe's preamble does not compile (a syntax error, a missing import, a value of the wrong type), a colour is not `#rrggbb`, every page of the sample fails, the compiler panics, or the 2 s run out (`took too long`). A probe that ran out of time is left running, unheard; while two of them are still running, a new one fails at once. A function that fails for some rows does not break the style: those rows become error rows when they are rendered, and the others are drawn.

### The fallback

`resolve` always gives a style to draw with. For an unknown name and for a broken style that is house, with a line for the bar:

| The bar | When |
|---|---|
| `no style NAME: using house` | no such style. A status, shown for 3 s |
| `style NAME: LINE: MESSAGE` | broken, and the error is in the style's own file |
| `style NAME: FILE:LINE: MESSAGE` | broken, and the error is in a file it imports (`FILE` is relative to the styles folder) |
| `style NAME: MESSAGE` | broken, and no line of the user's files is known |

The message is the first error's, as Typst words it (a failed check of `stet-context` reads `panicked with: fonts.heading must be a string or an array of strings`). The line is the nearest one in the user's own files: the error's own span, or else the first span of its trace that is not in a built-in file or the generated one. A broken style's line stays in the bar for as long as the style is broken (`App.style_error`): a status shows over it for its 3 s and gives the bar back. stet never exits over a style.

### Rendering with a style

- **The render thread never reads a style from disk.** A job carries the style's files, as the bytes the probe read and hashed, so a page is never drawn from a file its key does not cover, even when the file changes between the probe and the job. `Job.sealed` closes the gap: a file under the style's folder that the probes did not see is refused. So a style must read its files at the top, where the probes meet them, and not inside a function that runs for some pages only.
- **An error that names no page.** An error inside a style's function is often reported where the function is written, not at the page that called it, and a job whose pages do not come to the number asked for has no span at all. `compile.rs` then compiles each page alone after the preamble. The pages that fail alone are left out, each with its own message, and the rest is compiled again. All pages fail only when the preamble fails, or when every page passes alone and they still fail together.
- **One row, one page.** A function that makes two pages of a row (content with a `pagebreak()` inside it) fails that row: it is an error row saying it made 2 pages. A bare `pagebreak()` as a function's whole result makes one empty page, and the row is drawn empty.

### The watch

`watch_config` watches stet's config folder, recursively, with the document watch's 100 ms debounce. A change under `styles/` or `fonts/`, or of `config.toml`, sends `Msg::StyleChanged` with the time it was seen. A `styles` or `fonts` that is a symlink to a folder elsewhere is watched there too. A config folder that does not exist is not watched and not made.

On `StyleChanged` the UI thread chooses and loads the style again (`App::restyle`), which probes it. If the hash is the one in use, nothing is typeset. Otherwise every row gets a new key and the page is typeset as after a file change: rows whose images are in the cache keep them, and the rest go to the render thread, the rows in view first. `STET_LOG` gets `style NAME MS` for the load and `retypeset MS` from the change to the last new page. A probe runs only at startup and on this message: a scroll typesets nothing and probes nothing.

Not followed: a single style file that is a symlink, a link made after the pane opened, and the system's font folders. Those show at the next watched change or in a new pane.

## Images and placeholders

- **Sent once.** A piece is uploaded with one kitty command (`a=T,U=1`, RGBA, zlib-compressed) the first time it is drawn. After that the terminal places it from **placeholder cells**: `U+10EEEE` characters whose colour carries the image id and whose diacritics carry the row and column. Scrolling only rewrites those cells: a few hundred bytes a line. Each frame is sent as one synchronized update (DEC 2026, `App::draw`), so the terminal never shows a half-moved page.
- **Whole cells.** Each piece is padded to a whole number of cells, so it is shown pixel for pixel. The padding is the page's background.
- **Pieces.** A page taller than `split_h` is cut into pieces. Each piece is its own image, named `KEY-N`, and comes and goes on its own.
- **One image's size.** `split_h` is chosen so one piece is at most `STET_BUDGET_ONE` decoded bytes (width × height × 4; default 9,000,000), but never shorter than one row of cells and never taller than the pane.
- **All images together.** Pieces within one screen of the screen hold their images. When the live images add up to more than `STET_BUDGET_ALL` (default 64 MiB), those furthest from the screen are deleted by id (`a=d`). Pieces near the screen are never deleted, even over the budget; the bar says so.
- **The widest page is 297 columns.** A placeholder names its column by one of 297 diacritics. In a wider pane the page is centred.
- **Scale.** A cell 24 px tall or taller means a dense display: the page is typeset at 2 physical px per logical px.
- **On exit** stet deletes every image it sent.

## The cell size

stet needs the size of a cell in pixels before it can typeset, because the page is as wide as the pane in pixels.

- It reads the window size in pixels (`TIOCGWINSZ`) and divides by the columns and rows.
- Until that gives a non-zero size it asks again every 100 ms and shows the rows as text.
- On every resize it asks again. If the cell size changed, every image is deleted and the page is typeset again at the new size.

## File changes

When the watch reports a change, the UI reads the file again.

- Rows whose key is in the cache keep their images. The rest go to the render thread.
- Rows whose id was not in the last reading are marked changed. The marks are of the last reading only.
- A file that cannot be read, or reads as empty where there was a document, is taken for one caught half-written: the page stays as it is.
- A document that is the start of the last one may also be half-written. Its marks are held against the last whole document until the next reading.
- `STET_LOG` gets `retypeset MS`: the time from the file event to the last new page.

## Review

`review.rs` talks to the agent pane through the `rex` CLI.

- **A quote** is a bracketed paste (`rex send`) of a tag line and the block, each line after `> `. It is not submitted: the reader types their comment after it. One tap can arrive as several events, so a block is quoted once in 2 s.
- **A note** is one line, `TAG KIND on "first 120 characters…": TEXT`, followed by `rex send-key enter`. It is written to the review file before it is sent; a note that cannot be saved is not sent.
- **The tag** is `[review FILE § Heading]`, or `[review FILE]` for a block under no heading or one that is the heading.
- **Control characters** are stripped from everything sent: the block's text, the heading, the file's name and the reader's note lose U+0000 to U+001F (but newline and tab), U+007F and the C1 controls U+0080 to U+009F, and a paste into the prompt or a search leaves them out too. So document text cannot end the paste, and nothing in a note can submit the prompt or act on the agent's terminal. A note goes as typed input, so its line has no newline or tab, and the tag's white space is single spaces.
- **`FILE.review.jsonl`** gets one JSON object per entry: `ts`, `file`, `kind`, `block`, `key` (the row id), `heading`, `excerpt`, and `text` for a note. On startup, and after every quote and note, stet reads it to mark the rows that have entries.
- **After a send** the device showing the stet pane is switched to the agent pane: `rex focus`, then the client's own pane actions, until Rex says that client shows the agent pane.
- **With no agent** nothing is sent or written; the bar says it is a preview.

## Rex rules

What stet does because of how Rex behaves. The measurements are in `probe/RESULTS.md`; the bug reports are in the Rex Beta Discord.

| Rex behaviour | What stet does |
|---|---|
| Rex on iOS frees uploaded image data on `ESC[2J`, not just the placements. | **Never clears the whole screen.** ratatui clears on every resize, so `backend.rs` wipes row by row with `ESC[2K`. `verify.sh` searches every recording for `ESC[2J`. |
| A pane's image store is finite. On the Mac it holds 128 MiB of decoded RGBA and drops the oldest image silently, even one on screen. The phone's was not measured. | Keeps the live images under `STET_BUDGET_ALL` (64 MiB, half the Mac's store) and deletes by id. |
| One image over a cap is refused. On the Mac the cap is 128 MiB decoded. The phone's was not measured. | Cuts pieces to `STET_BUDGET_ONE` (9 MB). Both budgets can be lowered without a rebuild. |
| A new pane can report 0×0 pixels for a while. | Waits for a non-zero cell size before the first typeset. |
| A program cannot learn the viewing display's scale. Rex reports device pixels. | Uses the reported cell pixels as they are, and logs them. |
| Rex inflates zlib uploads, and the link to a phone is the scarce resource. | Compresses every upload. |
| `rex focus` moves the server's focus; a phone showing one pane of a split may not follow. | Tries the client's own pane actions after it. |
| A detached block has no client, so nothing draws it. | `verify.sh` uses detached blocks for exact, repeatable pane sizes, and a shown tab only for the screenshot and Rex.app's CPU. |

stet does not detect a phone. A pane sized for a phone reports its own columns and cell pixels, and the page is typeset for those. The one phone rule is in `input.rs`: a wheel notch scrolls one line, not three, when cells are 48 px tall or taller.

## Tests and verification

- **Unit tests** sit beside the code. The app's tests run it with no terminal (`app/testing.rs`).
- **`tests/golden.rs`** holds `doc.rs` and `typeset.rs` to fixtures in `tests/golden/`: the blocks and the Typst source the TypeScript stet made of four documents. The fixtures came from the TypeScript stet; the tool that dumped them left with the TypeScript. A deliberate change to the output rewrites `rows`, `preamble` and `pages` from the code with the ignored test `rewrite_goldens` (`STET_UPDATE_GOLDEN=1`, see the README), and the diff is reviewed.
- **`tests/pixels.rs`** is the proof that `tufte` looks as stet did before it had styles. `tests/before-styles/` holds the Typst source of seven documents as the code wrote it then (the four golden fixtures, and `tests/fixtures/kinds.md`, which has every kind of block, light, dark and compact). The test renders that source and what the code writes now in the style `tufte`, and compares every row's image pixel by pixel. `TOLERANCE`, the most one channel of one pixel may differ, is 0. The file also holds the tests that a user's style changes only what it names.
- **`tests/render.rs`** runs real jobs through the render thread. **`tests/watch.rs`** edits real files, the config folder's among them.
- **`tests/notices.rs`** generates and checks `NOTICES.txt`. It is `#[ignore]`d in an everyday run; `bin/build-release` runs it.
- **`verify/verify.sh`** drives the built binary in real Rex panes: it sends keys and clicks with `rex send`, waits on `idle` lines, records every byte, replays the recording into a fresh pane, and reads the result with `rex capture`. `verify/README.md` describes each step.

## Not built

The spike that became this stet cut these from the TypeScript stet, and they are still out: the terminal (text) view, org files, the `:` command line, the `e` key, `:reload` and web images. The Modus themes came back as the colours of the house style. [docs/roadmap.md](docs/roadmap.md) lists them under "Maybe"; the text view is dropped. The spike's own design is not in this repository.

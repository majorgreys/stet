## Context

stet typesets each row of the document as its own Typst page (`Typesetter::page`), renders it to PNG and places the pieces. The style (`house.typ`, `tufte.typ`, a user's) draws every block through functions that take `ctx`, built in `Typesetter::preamble` from the page width, column, size, dark, justify, embolden and scale. Diagrams are made into pictures by `Typesetter::prepare` before typesetting. The device is known (`Device::Mac|Phone`), and `rex open FILE` downloads a file to the client that owns the pane and opens it there, on the Mac and in the iOS app.

## Goals / Non-Goals

**Goals:** one action gives a PDF on the device in hand; on the Mac it is a print layout, on the phone it reads as the pane does; it is in the active style; the pane stays usable while it is made.

**Non-Goals:** see the proposal's out of scope. No change to how the pane is typeset.

## Decisions

**One Typst document, made by the same style.** A new `Typesetter::document(rows, layout)` gives one source: the preamble with a `ctx` for the layout, a `set page`, then every row's `row_expr` in order, each followed by `v(s.gap(ctx, KIND))`. It is compiled once and exported by `typst_pdf::pdf`. The alternative, a PDF of the PNGs stet already has, is cheap but gives raster text that cannot be searched, selected or printed well, so it is not taken.

**A second `Typesetter` for the PDF, not the pane's.** The layout's settings differ from the pane's (width, size, dark, embolden), and `prepare` sizes diagrams by them. `pdf::make` builds a `Typesetter` from layout settings and the same `Arc<Style>`, runs `rows` over all blocks with no folds, `prepare`, `document`, compile, export.

**The two layouts:**

| | Mac: print | Phone: as shown |
|---|---|---|
| Page | Letter 816 × 1056 px, or A4 794 × 1123 px (CSS px, as stet's `px`) | the pane's width (550 for 44 columns) × the pane's height in logical px |
| Margins | 96 px (1 in) sides, 96 top and bottom | what the pane has beside its page (12.5 px a side), 24 px top and bottom |
| Column | page less margins, capped at the style's measure for the size | the pane's column |
| Size | 15 px (11.25 pt) | the pane's (26 px, or `STET_SIZE`) |
| Dark | never | as the pane |
| Embolden | 0 | 0 |
| Page numbers | foot, centred, the style's small size and muted colour | none |

`embolden` is a screen correction for thin strokes on the glass and is 0 in both. The print size is my call: 15 px with house's measure gives about 75 characters a line on Letter; the task that makes the first PDF checks it on paper and may move it.

**Paper.** `STET_PAPER=letter|a4`; unset, `letter` where `LC_ALL`/`LC_PAPER`/`LANG` name `US`, `CA` or `MX`, else `a4`. Anything else in `STET_PAPER` is the unset case.

**Page breaks.** Rows are separate blocks in one flow, so Typst breaks between them and inside paragraphs and lists. A heading is kept with what follows by wrapping heading rows in `block(sticky: true)`. Figures, diagrams and table rows do not break; a code block or table taller than a page does (Typst breaks a `block` that is breakable; if house draws code in an unbreakable block, the document passes the style a `ctx.paged: true` it may read, and house's `code` and `table` break when it is set). A user's style that ignores `paged` still makes a PDF; a block taller than a page is then clipped by Typst, which the spec does not promise against.

**Made off the input thread.** `p` sets `pdf: Making`, says `making pdf…`, and a thread makes the bytes, writes them to `CACHE/pdf/<hash16 of the document's path>/NAME.pdf` (a folder each so the file keeps the document's name), and runs `rex open PATH` through the `Rex` trait. Its result comes back as an app event: `pdf opened` or the failure (`pdf: …` with Typst's first error or what `rex` complained of). `p` while one is being made says `making pdf…` again and starts nothing. A document changed on disk meanwhile is not chased: the PDF is of the blocks at the press.

**On the phone the PDF opens in a preview.** The iOS Rex app shows a file from `rex open` in its preview (Tahir, 2026-12-14), so a tap on `pdf` ends with the document on screen, and the preview's share button saves or sends it.

**Which client.** `rex open` run in stet's pane goes to the client that owns that block, which is the device stet typesets for. No `--client` is passed.

**The button.** `Button::Pdf`, label `pdf`, last in the row: six buttons over 44 columns are 7, 7, 7, 7, 8, 8 by the present rule (columns left over go to the last buttons). `outline` in 8 columns (100 logical px) at the bar's small size of a 26 px body must fit; the render test of `phone-body-size` is extended to six buttons, and if `outline` does not fit the label becomes `fold`. That would be a wording change to the touch spec, raised with Tahir before it is made.

**The key.** `p` alone is free (`]p` and `[p` are two-key bindings whose first key is not `p`). The hint `p pdf` goes before `q quit`.

**Metadata.** The PDF's title is the document's title row, else the file's name. No author. The creation date is the time it is made.

## Risks / Trade-offs

- [typst-pdf adds to the binary and the build] → measure `dist/stet` before and after in the dependency task and record it; no gate.
- [A large document over a slow link: the PDF is the whole document's fonts and figures] → fonts are subset by typst-pdf; the size of the report and figures test documents' PDFs is recorded, and `measure-phone-remote` can add the step later.
- [A user's style built only for single-row pages misbehaves when paged] → every row is still drawn by the same functions; the failure message names Typst's error and the pane is unaffected.
- [`one-piece-height` and `phone-body-size` touch the same files] → this change is applied after `phone-body-size` is merged; it reads settings, it does not change them.

## Open Questions

- Whether the print layout wants a title block or date in the foot. Left out until Tahir has printed one.

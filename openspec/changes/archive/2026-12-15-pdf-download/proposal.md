## Why

A page in stet can only be read in the pane that shows it. A reader who wants to keep a plan, read it in Preview, print it, or read it on the phone with no pane open has nothing to take away. Tahir wants this in the first public release: one press on the Mac, one tap on the phone, and the document is a PDF on the device in hand.

## What Changes

- `p` on the page makes a PDF of the document and opens it on the device that shows the pane, by `rex open`. On the phone the bar gets a sixth button, `pdf`, that does the same.
- The PDF is shaped for the device that asked for it:
  - **Mac: a print layout.** Paper pages (US Letter or A4) with print margins, black on white whatever the pane's mode, text at a print size. Made to be printed or kept.
  - **Phone: the page as stet shows it.** Pages as wide and as tall as the phone's pane, text at the phone's size (26 px), in the pane's light or dark. Fit to width, it reads as stet does.
- Both are in the active style, with the whole document: folded sections are open in the PDF. Diagrams and charts are vector.
- The file is named after the document (`plan.md` gives `plan.pdf`).
- `STET_PAPER=letter|a4` chooses the Mac's paper; unset, it follows the locale.
- New dependency: `typst-pdf`, at the version of the other Typst crates. `NOTICES.txt` is written again.

## Capabilities

### New Capabilities
- `pdf`: making a PDF of the document and handing it to the reader's device.

### Modified Capabilities
- `touch`: the phone's bar has six buttons; a tap on `pdf` does what `p` does.
- `navigation`: `p` is bound; the key hints gain `p pdf`.
- `settings`: `STET_PAPER`.

## Impact

- `Cargo.toml`, `Cargo.lock`, `NOTICES.txt` (typst-pdf and what it brings); the binary grows.
- `src/typeset.rs` (a whole document as one Typst source), new `src/pdf.rs`, `src/input.rs`, `src/draw.rs`, `src/app.rs`, `src/styles/house.typ` only if a block must be told it may break across pages.
- The pane's own typesetting does not change: no `VERSION` change, tufte's pixels stay.
- `README.md`, `ARCHITECTURE.md`, `skills/stet/SKILL.md` if it lists keys.

## Out of scope

- A `stet pdf FILE` command, or any way to make a PDF without an open pane.
- Choosing the layout by hand (a print layout from the phone, or the reverse).
- The review's notes and quotes in the PDF; a table of contents; PDF bookmarks; page numbers and running heads on the phone's layout.
- PDF/A or tagged (accessible) PDF.
- Sharing the file anywhere but the device showing the pane.

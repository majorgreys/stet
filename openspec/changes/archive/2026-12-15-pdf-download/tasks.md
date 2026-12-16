## 1. The document as a PDF

- [x] 1.1 Add `typst-pdf = "=0.15.1"`; write `NOTICES.txt` again (`STET_UPDATE_NOTICES=1 cargo test --release --test notices -- --ignored`); record `dist/stet`'s size before and after in the commit message. Tests: `cargo test --release`, `bin/build-release` passes its notices check. Commit.
- [x] 1.2 `Layout` (print with a paper, or phone with the pane's page, height, size and mode) and its settings; `Typesetter::document(rows, layout)` giving one Typst source: preamble, `set page`, each row and its gap, heading rows sticky, page numbers in the print foot. Tests: the source of the sample for each layout; the print layout is never dark and has embolden 0; the phone layout has the pane's width, size and mode. Commit.
- [x] 1.3 `src/pdf.rs`: `make(blocks, style, layout, title) -> Result<Vec<u8>, String>` (rows with no folds, prepare, document, compile, `typst_pdf::pdf`). If house's code or table cannot break across pages, add `ctx.paged` and make them break when it is set, leaving the pane's output as it is (tufte's pixels and the goldens unchanged, no `VERSION` change). Tests in `tests/pdf.rs`: the sample makes a PDF for each layout; page sizes are Letter, A4 and 525 px wide; the print PDF of the 3,000-word report has more than one page; the text `margin` can be found in the bytes' text (pdftotext if present, else the uncompressed content check); a code block taller than a page spans two pages; a broken style gives an error and no panic. Commit.
- [x] 1.4 `STET_PAPER` and the locale rule. Tests: the settings scenarios. Commit.

## 2. The key and the button

- [x] 2.1 `p` → `Action::Pdf` in `src/input.rs`; the hint `p pdf`; the app makes the PDF on a thread, writes `CACHE/pdf/HASH/NAME.pdf`, runs `rex open`, and says `making pdf…`, `pdf opened` or `pdf: REASON`; a second `p` meanwhile starts nothing. Tests: with the fake `Rex`, `p` gives one `open` call with a path ending `plan.pdf`; a failing `rex` gives the `pdf: ` message; two presses give one call; `j` is handled while the thread runs; the hints' scenarios at 72 and 44 columns. Commit.
- [x] 2.2 `Button::Pdf`, sixth on the phone's bar; a tap does `Action::Pdf`. Tests: `buttons(44, page)` is 7, 7, 7, 7, 8, 8; the bar's render test at 26 px with six buttons shows every label inside its button (if `outline` does not fit, stop and ask Tahir about the label); a tap in the last columns gives the action. Commit.

## 3. On the devices

- [x] 3.1 `verify/verify.sh` gains a step: `p` in the Mac geometry and the phone geometry, the fake-free path, and checks the file made is a PDF of the right page width. Run it. Commit.
- [x] 3.2 With Tahir, on the Mac: press `p` on the sample and the report; Preview opens it; print one page or view at 100 %, and settle the print size and whether the foot wants more than a number. On the phone: tap `pdf`; the iOS app's preview opens; record how it reads fit to width in light and dark, and that it can be saved from the preview. Record both in `docs/roadmap.md`. Commit.
- [x] 3.3 `README.md` (the key, the button, the two layouts, `STET_PAPER`), `ARCHITECTURE.md` (where the PDF is made), `skills/stet/SKILL.md` if it lists keys. Tests: `cargo test --release`. Commit.

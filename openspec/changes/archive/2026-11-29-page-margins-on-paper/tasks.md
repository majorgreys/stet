# Tasks

Commits are named `page-margins-on-paper N.M: …`, as earlier changes were, and carry no Co-Authored-By line.

## 1. Which device shows the pane

- [x] 1.1 With the phone connected to Rex, run `rex client list --json` and `rex block call -b $REX_BLOCK size '{}'` from a pane shown on the phone, and note the iOS app's `info.platform` in design.md (Open Questions resolved, or the constant changed); no code, no commit of its own
- [x] 1.2 Add `enum Device { Mac, Phone }` with `gutters()` (`(1, 2)`, `(1, 1)`) to `src/page.rs`, and `device_of(rex, block)` to `src/rex.rs` (owner, then that client's `info.platform` in `rex client list --json`; `Mac` on any failure); unit tests with a fake `Rex`: the Mac app, the iOS app, no owner, an owner not in the list, no `info`, a failing `rex`, output that is not JSON; `cargo test` passes; commit

## 2. The page's columns follow the device

- [x] 2.1 Replace `GUTTERS` by `Device::gutters()`: `page_cols`, `page_left` and `page_size` take the device; the tests in `page.rs` keep the Mac's numbers and add the phone's (44 columns give a page of 42, 25×55 cells give 525 logical px at scale 2; the 297-column cap and the centring on both); `cargo test` passes; commit
- [x] 2.2 `View` keeps the device (`View::resize` takes it; a new device rewraps the stand-in text), `draw::frame` sizes the page's `Rect` from it, and `keys::tap` finds the fold zone with `page_left(cols, device)`; tests: on the phone a row's stand-in text wraps to the pane less 2, the page's `Rect` is the pane less 2, and a tap in the fold zone still folds; the Mac's draw and tap tests unchanged; `cargo test` passes; commit

## 3. No margin of the page's own on the phone

- [x] 3.1 Add `margin: bool` to `Settings` (true from `from_env`), set `pad = 0` in `Typesetter::new` when it is false, put it in `looks`, raise `VERSION` to `rs-6`; tests: a 525 px page with no margin has `col` 525 and `wide` 525, one with a margin keeps today's numbers, the looks string test shows the new field, and the same width with and without a margin gives two keys; `cargo test` and `cargo test --test pixels` (house and tufte unchanged to the pixel) pass; update `ARCHITECTURE.md` (the key's parts, `rs-6`); commit

## 4. The app asks Rex and sets the page for the device

- [x] 4.1 `App` takes the review's `Rex` and `REX_BLOCK`, holds `device` and `want_device` (set at start and on `Event::Resize`), asks `device_of` in `ask_cell` before sizing the page, and builds `Settings` with `margin` from the device; app tests with the fake `Rex`: opened on the phone, the first `Settings` has the phone's width and no margin; a resize whose owner is now the phone typesets for it, and back for the Mac; a resize with no owner keeps the Mac; the changed marks are kept across the move; `cargo test` passes; commit

## 5. Paper and marks on the phone

- [x] 5.1 `App` keeps the style's `page` and `muted` colours for the mode beside `accent` (updated by `restyle`), and `draw::frame` takes them: on the phone it fills the page's `Rect` with the paper background, draws the stand-in text and the fold marks in `muted`, the selection bar in the accent, and no changed or noted mark; `TestBackend` tests: on the phone the left and right columns and a line below the last block have the paper background and the bar does not; a changed and noted block, and a folded head hiding one, show no `▎` or `●` while `▸` and `▌` are drawn; the same frame on the Mac is unchanged (its existing tests pass); `cargo test` passes; commit
- [x] 5.2 Update `ARCHITECTURE.md` (the gutters per device, the paper, where the device comes from) and `docs/roadmap.md` (milestone 6's first item done, with what was checked on glass); verify the documented behaviour against the code; commit

## 6. On glass

- [x] 6.1 `cargo install --path .`, open the cache report in a stet pane, read it on the phone and then on the Mac: on the phone the page runs edge to edge on paper in light and dark (`STET_DARK=1`), with no seam between the image and the paper columns, and with `STET_JUSTIFY=1` no punctuation cut at the edge; selecting, folding with a tap on `▸`, and a note sent from the phone work and draw no amber or blue mark; back on the Mac the page, gutters and marks are as before. Record the result in `docs/roadmap.md`; fix what fails in its own commit, with a test where one can catch it; commit

## Workflow follow-up

- Archive the change once the checks on glass pass (`/openspec-archive-change page-margins-on-paper`).

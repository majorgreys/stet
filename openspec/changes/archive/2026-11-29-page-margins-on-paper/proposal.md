# Proposal

## Why

On a phone, part of the pane's narrow width holds no text. The page does not fill the pane: three gutter columns (`GUTTERS`, `src/view.rs`) are drawn in the terminal's dark colour, one left for the selection bar and two right for the change and note marks, and the page keeps an inner margin of its own (2.5% of its width a side, 10 px at least). On a phone's pane of about 44 columns that is about 5 columns, an eighth of the width, and the page reads as a card in a dark pane (a phone screenshot of the cache report, 29 Nov). The Mac has room to spare and its margin is redrawn by milestone 7 (proofreaders' marks), so this change is for the phone alone.

## What Changes

Decided with the user, 29 Nov (milestone 6 in `docs/roadmap.md`). All of it applies only while the pane is shown on a phone; on the Mac nothing changes.

- **The page runs edge to edge.** The columns beside the page are painted in the page's own paper colour, the style's, light or dark, so they read as the page's margins and not as a strip of terminal.
- **The page drops its inner margin.** Its text column is the page's width, no longer less 2.5% a side; the columns beside it are the only margin, so the text still does not touch the glass.
- **The margin shows the selection only.** The selection bar is drawn on the paper. The amber changed mark and the blue noted mark are not drawn on the phone, on a block or on a folded heading; the bar's `N blocks changed` still says what changed. Marks on the phone come back with milestone 7, which redesigns them for the text as well as the margin.
- **Nothing is typeset again when the selection moves.** The selection stays in the terminal's cells beside the image, as now; only the cells' colours change.
- **Which device is the phone.** Rex says which client shows the pane (`owner` of `rex block call size`, already read by `owner_of` in `src/rex.rs`) and each client says its platform (`rex client list --json`: `info.platform`, `macos` for the Mac app). The pane is on a phone while its owner is the iOS app. The owner changes when the user moves between devices, and the pane's size changes with it, so stet looks again then; when Rex does not say, stet keeps the Mac's layout.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `typesetting`: "The page is as wide as the pane" (on the phone one column of paper each side, so the page is the pane less 2); "The text column keeps a measure" (no inner margin on the phone); "Changed blocks are marked in amber" (not drawn on the phone; the bar's count stays); the look a page is cached under now includes whether it was set for the phone. A new requirement says how stet knows the pane is on a phone and when it looks again.
- `review`: "A block with an entry has a blue mark" (not drawn on the phone; the entries are still written to `FILE.md.review.jsonl`).
- `folding`: "A folded head carries the marks of the blocks it hides" (not on the phone). The fold marks `▸` `▾` stay, on the paper, since a tap on them folds and opens a section on the phone.

## Impact

- `src/view.rs` (`GUTTERS`), `src/page.rs` (the page's columns and the columns left of it), `src/draw.rs` (the gutters and their marks, and the stand-in text inside them), `src/typeset.rs` (`pad`, and the page's `looks` key), `src/rex.rs` (the owner's platform), `src/app.rs` (looking again on a resize).
- The styles: the gutter cells take the style's paper colour, read from the probe as the other colours are. `house` and `tufte` keep their pages to the pixel on the Mac (`tests/pixels.rs`); the phone's pages are new images.
- The cache: phone pages are typeset under their own key, once per width as now.

Out of scope:
- The Mac's layout, gutters and marks: unchanged until milestone 7.
- Easier reading on the phone (paragraph gaps, inline code boxes, the body font): the second change of milestone 6.
- Any new mark, or showing changes and notes on the phone another way: milestone 7.
- An iPad, if Rex reports it as `ios`: it is treated as the phone; the design says if that is wrong.

Open, for the design:
- ~~Whether the right side keeps two columns of paper on the phone, or one.~~ Decided 29 Nov: one each side, so the phone's page is the pane less 2 columns.
- The platform string the iOS app reports (`ios` is assumed; check with `rex client list --json` while the phone is connected).

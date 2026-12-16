# Proposal

## Why

The Rex probes (30 Nov, `probe/RESULTS.md` section 5) found that the phone's limits are the server's: 128 MiB for one image and 128 MiB of images per pane, on both devices. stet's budgets were set before that was known. `STET_BUDGET_ONE` is 9,000,000 bytes, a guess for the phone. `STET_BUDGET_ALL` is 64 MiB, half the Mac's store. Two things follow from them:

- **Images are made again.** On a 192×62 Mac pane the three screens stet keeps images for (the screen, and one screen above and below) are about 79 MB. That is more than 64 MiB, so scrolling back makes images again: 8 of 40 on 29 Nov.
- **On the Mac, a change of the pane's height typesets the whole page again.** The piece height is in every block's key, and on the Mac it follows the pane's height whenever the pane is shorter than the budget allows (about 43 rows of 16×35 px cells at 95 columns). The phone already takes its piece height from the budget alone, because its keyboard changes the pane's height.

Bigger pieces are limited by the store, not by the 128 MiB cap on one image. stet keeps a whole piece while any part of it is near the screen, so the pieces that hang past the three screens count against the same 128 MiB. On a full-screen Mac pane that leaves room for pieces of about 13 MB, not 128 MiB.

## What Changes

- **One piece height on every device.** The piece height comes from `STET_BUDGET_ONE` and the page's width alone, on the Mac as on the phone, and is never more than 297 rows of cells (the most a placeholder image can show). A change of the pane's height alone typesets nothing.
- **New default budgets, chosen by measurement.** `verify/measure.sh` (the measurement scroll of `measure-image-pipeline`, kept until now outside the repo) runs over the test document `verify.sh` builds, with its 90-line code block. It is run with the old defaults (9 MB and 64 MiB) and with `STET_BUDGET_ALL` at 120 MiB and `STET_BUDGET_ONE` at 9, 16 and 32 MB, on the Mac and on the phone. The defaults are then set from the results:
  - `STET_BUDGET_ALL` goes up to 120 MiB (125,829,120). stet counts the bytes as the store does and deletes before it uploads within a frame, so the 8 MiB left of the store is for the bar's images, which are not counted;
  - `STET_BUDGET_ONE` goes to the largest of the three sizes whose worst frame is no more than one frame (16 ms) slower than 9 MB's and that never says `images near the screen are over the budget` on a 192×62 Mac pane.

  The planned value is 16,000,000. If the measurement picks another, the specs and this proposal are changed to match before the code is.
- **Each frame is one synchronized update.** stet writes `CSI ? 2026 h` before a frame's image deletes and uploads, and `CSI ? 2026 l` after the frame is written, so Rex shows the frame whole. Both devices honour it (`SYNC_SHOT=yes`). Nothing was seen tearing on 29 Nov, so this is a guard, not a fix.
- The `measure-image-pipeline` numbers are measured again under the new defaults and recorded in `verify/RESULTS.md` beside the 29 Nov ones.

Out of scope:
- holding the images near the screen up to a byte budget instead of one screen each way (pieces of up to 297 rows where the store has room, and very large Mac panes that overflow the store today);
- making and sending images off the UI thread;
- the caches (failed pages, pruning `tiles-rs/`), keeping encoded bytes, `t=f`, and cropped placements;
- any change to how a block looks: the pixels of every block, `tufte` included, stay the same, only cut at other heights.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `typesetting`: the piece height no longer depends on the pane's height on the Mac, and is held to 297 rows of cells. A change of the pane's height alone typesets nothing on either device. Each frame is written as one synchronized update.
- `settings`: the defaults of `STET_BUDGET_ONE` and `STET_BUDGET_ALL`.

## Impact

- `src/page.rs`: `page_size`, the budget defaults and their doc comments.
- `src/app.rs`: `draw_frame` writes the synchronized update's start and end.
- Tests: `src/page.rs`'s piece-height tests, `tests/render.rs` if it names the defaults, and `verify/verify.sh`'s step 7, which checks the piece sizes against the budgets.
- `verify/measure.sh` (new, from the scratchpad), `verify/lib.sh` (the test document moves here so both scripts can build it), `verify/README.md`, `README.md`'s budget notes, `ARCHITECTURE.md`, `docs/roadmap.md`.
- Every block's key changes on the Mac (its piece height changes), so the Mac typesets every document once more, to the same pixels. `VERSION` stays `rs-6`: the typesetting does not change.

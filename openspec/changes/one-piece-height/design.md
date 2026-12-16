# Design

## Context

- **`page_size`** (`src/page.rs`) gives the page's width, the piece height `split_h` and the scale.
  - `split_h` is the most whole rows of cells whose image fits `budget_one` at the width sent (`page_cols × cell_w`).
  - On the Mac it is also held to the pane's height. On the phone it is not, since `touch-controls-on-phone`.
  - `split_h` is in every block's key (`Settings`), so any change to it typesets the page again.
  - Nothing holds it to 297 rows: the pane's height did that on the Mac, and on the phone the budget always did.
- **`Images::window`** (`src/images.rs`) gives an image to every piece within one screen of the screen (`NEAR = 1`). When the live bytes are over `budget_all`, it deletes the furthest pieces that are not near.
  - The deletes are written to the backend before `terminal.draw`, which then uploads the new images and draws their cells. So within a frame, deletes come before uploads.
  - The bar's images are kept apart, with no budget (`Images::new(usize::MAX)` in `src/app/bar.rs`). Each is one row of cells (about 0.4 MB at 192 columns).
- **The store.** It holds 128 MiB of RGBA per pane and drops the oldest image silently, on both devices (`probe/RESULTS.md` section 5). One image may be 128 MiB.
- **The near set's size.** Three screens of page, plus the overhang of a piece cut by the window's edges, at most one piece less a row at each end.

  | Pane | Page px wide | Three screens | 9 MB pieces | 16 MB pieces | 32 MB pieces |
  |---|---|---|---|---|---|
  | Mac 192×62 of 16×35 | 3024 | 79 MB | 21 rows, worst 96 MB | 37 rows, worst 109 MB | 75 rows, worst 141 MB |
  | Mac 95×62 of 16×35 | 1472 | 38 MB | 43 rows, worst 55 MB | 77 rows, worst 69 MB | 155 rows, worst 102 MB |
  | Phone 44×36 of 25×55 | 1050 | 25 MB | 38 rows, worst 42 MB | 69 rows, worst 57 MB | 138 rows, worst 88 MB |

- **`verify/check.py`** works out `split_h` again to check step 7's piece sizes, with the pane's cap (`min(rows * cell_h, …)`), and it hard-codes the defaults (`9_000_000`, `64 << 20`).
- **The scratchpad's `measure.sh`** (from `measure-image-pipeline`, never committed):
  - it opens stet in a new tab of the session, starts it only once a device owns the pane, sends `C-d` ×12 and `C-u` ×12 (waiting for `idle` after each), then `q`;
  - it runs `check.py times` on the result.

## Goals / Non-Goals

**Goals:**
- A piece height that is the same at every height of the pane, on both devices, and never more than 297 rows.
- Defaults that keep the near set of a full-screen Mac pane under `STET_BUDGET_ALL`, chosen from measurements rather than guessed.
- Frames that Rex shows whole.
- A measurement anyone can run again: `verify/measure.sh`.

**Non-Goals:**
- A window held in bytes rather than screens, so that pieces can grow where the store has room.
- Making images off the UI thread, and the caches.
- Panes past the table above: a 297-column page 80 rows tall has three screens of 160 MB, more than any budget. stet says `images near the screen are over the budget` there today, and will still say it.

## Decisions

**`split_h = min(fits, 297 × cell_h)`, rounded down to whole cells, at least one cell, on every device.** The `Device` match in `page_size` goes. The phone's rule becomes everyone's, so a change of the pane's height alone leaves the page's settings and keys as they were. `resized` already compares the new settings with the old and typesets only when they differ, so nothing else needs to change for "a change of height typesets nothing".

The alternative, a fixed number of rows (say, one Mac screen), would tie the piece height to a pane's size again, or be wrong for some width. The budget already scales with the width.

**297 rows is a constant beside `MAX_PAGE_COLS`**, under its own name (`MAX_PIECE_ROWS`). Both come from the 297 diacritics, which the vendored `kitty.rs` uses to stop drawing past its last row and column. A cell under 16 px tall needs a page narrower than about 20 columns to reach it at 16 MB, so it is only a guard, but it removes a silently cut piece.

**`STET_BUDGET_ALL` defaults to 120 MiB (125,829,120).** stet counts `w × h × 4` per image, as the store does. Its deletes go before its uploads within a frame, so at no point does it hold more than `budget_all` plus the bar's images and whatever near set is over the budget (which it already says in the bar). The 8 MiB left of the 128 MiB is for the bar's images, a few rows of cells. 100 MiB, the first plan, is under the worst near set of 16 MB pieces on a 192×62 Mac pane (109 MB), which would make the bar say "over the budget" for nothing.

**`STET_BUDGET_ONE` defaults to the measurement's pick, planned 16,000,000.**
- **Runs** (the matrix): `verify/measure.sh` on the `verify.sh` document (`plan.md` with the 90-line listing, then `sample.md`), with:
  - 9 MB / 64 MiB (today's defaults, the baseline);
  - 9, 16 and 32 MB under 120 MiB.

  Each runs on the Mac at 192×62 and on the phone at 44×36: 8 runs.
- **Read from each run:** the first screen's frame, the worst scroll frame, `made`, `again`, the total making time (`check.py times`), and whether the log has `status images near the screen are over the budget`.
- **Pick:** the largest `STET_BUDGET_ONE` whose worst scroll frame is within 16 ms of the baseline's on both devices, and which never says it is over the budget on the Mac. From the table, 32 MB would fail that on the Mac (141 MB worst), so 16 MB is expected.

If the pick is not 16 MB, the specs, the proposal and this section are changed before the code is.

**The synchronized update is written by `draw_frame`.** It writes `CSI ? 2026 h` to the backend before `Images::window`, so the frame's deletes are inside it, and `CSI ? 2026 l` after `terminal.draw`, then flushes. The two sequences go through `Out`, so `STET_BYTES` counts them in the frame's bytes (16 bytes a frame). Writes outside `draw_frame` stay unwrapped: deletes at exit, after a cell change, and when a page is replaced. They draw nothing new by themselves.

The alternative, a backend wrapper that brackets every `flush`, would also wrap writes that aren't frames, and ratatui flushes once per `draw` anyway.

**`measure.sh` moves to `verify/`, and the test document to `lib.sh`.** `make_doc` moves from `verify.sh` to `lib.sh`, and both scripts call it. `measure.sh` takes the run's name and passes `STET_BUDGET_ONE` and `STET_BUDGET_ALL` through, as `verify.sh` does. Its outputs go to `verify/out/measure/NAME.*` as before.

**`check.py` follows `page_size`.** Its `split_h` drops the pane's cap and gains the 297-row cap. Its defaults become the new ones, still overridden by the same variables.

## Risks / Trade-offs

- [Taller pieces cost more to make the first time; the first screen on the Mac was 32 ms of making at 9 MB pieces] → the pick limits the worst frame to within 16 ms of the baseline's; the first screen is reported beside it, and is the cost the roadmap's off-the-UI-thread step would remove.
- [A piece taller than the window is held whole: on a short Mac pane a 77-row piece is held for a 10-row screen] → the near set's worst case is in the table, and stays under 120 MiB at every pane in it with 16 MB.
- [Every block's key changes, so the Mac and the phone typeset every document once more, and `tiles-rs/` gains a full set of images] → once per document; pruning the cache is the roadmap's caches step.
- [16 more bytes a frame, which `check.py`'s cross-checks might count] → `check.py` counts transmits and the recording's bytes per frame; `verify.sh` is run, and any check that counts exact bytes is changed to expect them.
- [The 8 MiB margin assumes the bar's images stay small] → each is one row of cells; `ARCHITECTURE.md` says the margin is theirs.

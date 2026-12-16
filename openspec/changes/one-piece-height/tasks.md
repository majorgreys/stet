# Tasks

Commits are titled `one-piece-height X.Y: …` and end with the Co-Authored-By line of the agent that helped write them.

## 1. The measurement script

- [ ] 1.1 `make_doc` moves from `verify/verify.sh` to `verify/lib.sh`, unchanged, and `verify.sh` calls it from there. The scratchpad's `measure.sh` becomes `verify/measure.sh`:
  - it shows the `make_doc` document, not `sample/sample.md`;
  - it passes `STET_BUDGET_ONE` and `STET_BUDGET_ALL` through to stet;
  - it writes their values and the pane's geometry into `verify/out/measure/NAME.geometry`.

  `verify/README.md` says how to run it. Test: `verify/verify.sh` passes; `verify/measure.sh mac` on the Mac (the Mac app on this session, the tab clicked) ends with a `total` line and `check.py times` output. Commit.

## 2. One piece height

- [ ] 2.1 `page_size` takes the piece height from the budget alone on every device, held to `MAX_PIECE_ROWS` (297) rows of cells, at least one row.
  - `page_size` keeps its `rows` and `device` parameters only if something else still needs them; otherwise they go, and `App` calls it without them.
  - The doc comments of `MAX_PAGE_COLS`, `BUDGET_ONE` and `page_size` say why.

  Tests in `src/page.rs`, for the current defaults:
  - the 95×62 and 95×10 Mac panes give the same piece height;
  - a 20-column Mac pane of 8×16 px cells with a 16 MB budget gives 297 rows;
  - the phone's pieces are as before.

  An app test (`src/app/keys.rs` or beside the resize tests) shows that a change of the pane's height alone sends nothing to typeset. `cargo test` passes, `tests/pixels.rs` included. Commit.
- [ ] 2.2 `verify/check.py` works out `split_h` as `page_size` now does (no cap at the pane, a cap at 297 rows). Test: `verify/verify.sh` passes, and `STET_BUDGET_ONE=2000000 verify/verify.sh` passes step 7. Commit.

## 3. Frames shown whole

- [ ] 3.1 `draw_frame` writes `CSI ? 2026 h` before `Images::window` and `CSI ? 2026 l` after `terminal.draw`, then flushes, both through `Out`. Tests:
  - a unit test over `draw_frame`'s output (or `Out`'s recorded bytes) finds every delete and upload of a frame between the two;
  - `verify/verify.sh` passes, its byte counts changed only if they count exact bytes.

  ARCHITECTURE.md's frame section says so. Commit.

## 4. The budgets, from measurement (with the user)

- [ ] 4.1 `verify/measure.sh` runs on the Mac at 192×62 cells (the Mac app on this session, full screen) for:
  - `STET_BUDGET_ONE=9000000 STET_BUDGET_ALL=67108864` (the baseline);
  - `STET_BUDGET_ALL=125829120` with `STET_BUDGET_ONE` of 9000000, 16000000 and 32000000.

  The same four run on the phone at 44×36, with the Mac app on another tab. For each run, record from `check.py times` and the log:
  - the first screen's frame and the worst scroll frame;
  - `made` and `again`, and the total making time;
  - whether `status images near the screen are over the budget` appears.

  Pick `STET_BUDGET_ONE` by the rule in design.md. If it is not 16000000, change the specs, the proposal and the design to the pick, and say so to the user before going on. Commit the table into design.md's Decisions.
- [ ] 4.2 `BUDGET_ONE` and `BUDGET_ALL` in `src/page.rs` take the picked values, with doc comments that cite `probe/RESULTS.md` section 5 and the 4.1 table. `check.py`'s defaults follow. The tests that name the old defaults change:
  - `src/page.rs`'s `budgets_from_the_environment`, with the messages' `using N`;
  - `page_size`'s numbers in the tests;
  - any in `tests/`.

  Test: `cargo test`, `verify/verify.sh` and `verify/perf.sh` pass. Commit.

## 5. Docs and the roadmap

- [ ] 5.1 README.md's budget notes, verify/README.md and ARCHITECTURE.md give the new defaults, the piece height's rule and the 297-row cap. Verify by reading them against `src/page.rs`. Commit.
- [ ] 5.2 The roadmap's Performance item:
  - "One piece height on every device" is marked done;
  - the "bigger pieces" step is marked done, with the 4.1 table's numbers beside the 29 Nov ones;
  - the backlog's DEC 2026 item is marked done.

  `verify/measure.sh` is named as the way to measure again. Verify by reading it against 4.1. Commit.

## Workflow follow-up

- Archive the change (`/openspec-archive-change one-piece-height`) and sync its `typesetting` and `settings` deltas.
- The next Performance step is making images off the UI thread.

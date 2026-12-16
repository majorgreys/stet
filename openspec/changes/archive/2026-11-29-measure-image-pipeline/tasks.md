# Tasks

Commits are titled `measure-image-pipeline X.Y: …`, as earlier changes are, and name only human authors.

## 1. The encoder's times (vendored ratatui-image)

- [x] 1.1 `transmit_virtual` times zlib and base64 apart. `KittyProtoState` keeps both, with the transmission's length. `SlicedProtocol::kitty_encoding()` returns `Encoding { zlib, base64, len }` (`None` for other protocols) without marking the string sent. The transmission's bytes are unchanged. Tests in `sliced.rs`:
  - a compressed transmit has both times set and `len` equal to the rendered string's length;
  - calling `kitty_encoding()` first still lets the first render emit the transmit;
  - an uncompressed transmit has `zlib` zero;
  - the existing `forced_compression_inflates_back_to_the_image` and kitty snapshot tests pass (`cargo test -p ratatui-image`).

  Add `kitty_encoding()` to the patch list in `Cargo.toml`'s vendor comment and to the roadmap's upstreaming item. Commit.

## 2. What making a piece costs (`src/images.rs`)

- [x] 2.1 `Images::show` times decoding, padding and `SlicedProtocol::new` (as `encode`). It keeps the piece's measurement for `Images::take_made()`: name, kitty id, decoded bytes, `kitty_encoding()`'s length and times, and `again`, true when `(name, cols, cell)` was made before by this `Images`. `delete_at` counts the pieces deleted without being sent. `Images` reports that count and the count made. Tests:
  - `show` measures once per piece made, with `bytes` matching `bytes()`;
  - in `a_tall_row_stays_under_the_budget`, `tall-0` made again after its eviction says `again` under a new id, and a piece of a new key does not;
  - the same name made at another cell size says not `again`;
  - `an_image_never_drawn_is_dropped_without_a_delete` counts one unsent.

  `cargo test`. Commit.

## 3. The lines in `STET_BYTES` (`src/out.rs`, `src/app.rs`)

- [x] 3.1 `Out` times its inner writer's `write` and `flush` into the frame's `write`. `Meter::piece` writes a `piece` line and counts it into the frame (`made`, `again`) and the run. `end_frame` writes `frame N bytes B transmits T ms M write W made K again A`. `App::draw_frame` passes the measurements from `images.window` and `bar_shown`'s `show` to the meter before `end_frame`. Tests in `out.rs`:
  - a frame's line ends `write W made K again A`;
  - `piece` lines come before their frame's line, in the spec's format;
  - a write into a sink that sleeps 5 ms gives `write` ≥ 5000;
  - with no bytes file nothing is written and the counts still work (`Frame`).

  `cargo test`. Commit.
- [x] 3.2 `Meter::total` writes `total frames F made P sent T unsent U again A decode … pad … encode … zlib … base64 … write W`. The step times are the sums of the `piece` lines, `write` is the sum of the `frame` lines, and made and unsent come from both `Images`. `run` calls it after the exit deletes and flush, before `restore`. It is not called from the panic hook. Tests: a meter given three frames and four pieces writes a total that sums them, as the file's last line. `cargo test`. Commit.
- [x] 3.3 Docs:
  - The settings spec's wording is in the change's delta, applied at archive.
  - `README.md`'s `STET_BYTES` row, `verify/README.md`'s `out/*.bytes` entry and `ARCHITECTURE.md`'s `out.rs` and `images.rs` rows name the `piece` and `total` lines and the µs fields.
  - The same three say that a piece is measured when it is made, not when it is sent, and what made again means.

  Verify by reading the three against the delta spec. Commit.

## 4. The checks read the new lines (`verify/`)

- [x] 4.1 `check.py` and `verify.sh`:
  - `verify.sh`'s `mark()` counts only lines that start `frame ` (`grep -c '^frame '`).
  - `frames()` accepts the frame line with or without `write W made K again A`, and skips `piece` and `total` lines. A new `pieces()` reads the piece lines, with the frame each comes before.
  - `check_bytes` also checks that:
    - each frame's `made` and `again` match the `piece` lines before it;
    - every `show NAME ID` in the log has a `piece NAME ID` line at or before its frame;
    - every piece the log shows sent again says `again 1` on its piece line;
    - every `again 1` names a `(name)` with an earlier piece line;
    - when a `total` line is there, it equals the sums of the lines.
  - A new subcommand `check.py times BYTES [STEPS]` prints, over the run's pieces:
    - the median and p90 of each step in ms, `encode − zlib − base64` among them;
    - each step's share of the total;
    - the pieces made, sent, unsent and made again;
    - the frames' `write`, and their unaccounted time (`ms` − steps − write);
    - with STEPS, the bytes and transmits of each step.

  Tests: `check.py bytes` and `check.py times` on a `.bytes` file from task 3, and on an old four-field file written by hand (both parse, and the old one has no times to print). Commit.
- [x] 4.2 `perf.sh` prints `check.py times` under its key-to-screen numbers. `verify.sh` passes on the Mac with the new lines: steps 1 to 7, plus a run with `STET_BUDGET_ALL` small enough that step 2's scroll deletes and makes pieces again (confirm `again 1` and the cross-checks pass). This is the integration test of `draw_frame`'s wiring. Commit.

## 5. The measurement, on the Mac and on glass

- [x] 5.1 On the Mac:
  - run `verify/perf.sh`;
  - run stet on `sample/sample.md` with `STET_BYTES` and `STET_LOG` set, scroll to the end with `C-d` and back with `C-u` (keys sent by `rex`, with a steps file written as `verify.sh` writes one), then `q`.

  Keep `check.py times` for both. Commit nothing yet.
- [x] 5.2 On the phone (with the user, Rex for iOS):
  - the same document and scroll, sent by `rex` to the phone's block, with `STET_BYTES` set and a steps file, then `q`;
  - the Mac's pane closed, so the phone's geometry is the one typeset;
  - an iOS screen recording of the scroll, giving each step's time from key to settled glass.

  Run `check.py times` with the steps file, and set each step's bytes beside its time on glass.
- [x] 5.3 In the roadmap's Performance item, mark "Measure first" done with:
  - the date and the document;
  - for each device, the medians and p90s per step and each step's share;
  - the pieces made again and unsent per scroll;
  - the phone's bytes per step against its time on glass.

  Then say which of the item's next steps the numbers favour and which they rule out:
  - keep the encoded bytes, if encoding leads and made again is common;
  - off the UI thread, if making is large on either device;
  - `t=f` or shared memory, by zlib's share and the copy's;
  - the link and Rex, if the glass is slow while stet's steps and `write` are small.

  Verify by reading it against the `times` outputs. Commit.

## Workflow follow-up

- Archive the change (`/openspec-archive-change measure-image-pipeline`), which applies the settings delta.
- The next change of the Performance item is named from 5.3's finding.

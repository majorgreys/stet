# Design

## Context

A piece's image is made and sent in two moments, both on the UI thread:

1. **Made**, in `Images::window` (`src/images.rs`), called from `App::draw_frame` (`src/app.rs`) for every piece within one screen of the screen (`NEAR = 1`). That is usually some frames before the piece is drawn. `Images::show` reads and decodes the PNG (`image::open`), pads it to whole cells (`pad`), and calls `SlicedProtocol::new`. For kitty, that builds the whole transmission at once (`transmit_virtual` in `vendor/ratatui-image/src/protocol/kitty.rs`): `img.to_rgba8()` (a copy of up to 9 MB), zlib (`flate2`, `Compression::fast()`), then base64 in 4096-byte chunks, kept as one private string.
2. **Sent**, in the first frame that draws the piece: the string is the symbol of the piece's first cell, and ratatui's `try_draw` writes and flushes it through `Out` (`src/out.rs`) before `end_frame`. `Images::sent` logs `show KEY-N ID`.

A piece made and deleted before it is drawn (it moved out of reach, or the cell size changed, or stet quit) costs steps 1 and nothing else. A piece deleted for the budget and scrolled back to is made again, under a new kitty id.

`Out` counts each frame's bytes and transmits, and its `Meter` writes the `frame` line. The frame's `ms` covers making and writing. `Out`'s inner writer is a 64 KiB `BufWriter` over stdout. Writes and flushes that reach the pty block while the Rex server is slow to read it.

The bar's image goes through a second `Images` (`app/bar.rs`), by the same steps.

`verify/verify.sh`'s `mark()` writes the line count of the bytes file to the steps file as "frames so far", and `check.py` slices the frames by it.

## Goals / Non-Goals

**Goals:**
- Charge each step's time to the frame that pays it, so that a slow frame's line has its pieces above it.
- Count every image made, including those never sent.
- Leave the bytes written to the terminal exactly as they are: `verify.sh`'s byte checks and the recordings stay comparable with older runs.

**Non-Goals:**
- A profiler, a histogram, or any summary inside stet beyond the `total` line. `check.py times` does the summing.
- The time from the pty to the glass. stet sees only how long its write blocked. The rest is measured from outside: `perf.sh` on the Mac, a screen recording on the phone.

## Decisions

**The `piece` line is written when the image is made, with its kitty id.** That puts the decode, pad and encode times in the frame that paid for them, and includes pieces that are never drawn. The kitty id ties the line to the transmit that later sends it: `check.py` already reads ids from the recording and the `show` lines. Rejected: writing at `sent`. It charges the time to a later, fast frame, and drops the pieces never drawn. Also rejected: writing at `sent` with the making frame's number, which is the same data in a harder form.

**`Images::show` hands its measurement out; the meter writes it.** `show` returns the measurement (or `window` collects one per piece made), and `App::draw_frame` passes each to `Meter::piece` before `end_frame`. `Images` stays free of the meter. `delete_at` counts a deletion of a piece never sent, and `App::run` passes that count, with the made count, to `Meter::total`.

**The encoder's own times, inside the vendored crate.** zlib and base64 run in one function on one buffer, and only the crate sees the line between them. `KittyProtoState` keeps both `Duration`s and the transmission's length. `SlicedProtocol::kitty_encoding() -> Option<Encoding>` returns `{ zlib, base64, len }`, as `kitty_id()` returns the id. Reading the length by rendering is not an option: rendering marks the string as sent.

**`encode` times all of `SlicedProtocol::new`, from stet.** zlib and base64 lie within it. The rest (`needs_resize`, `to_rgba8`'s copy, building the string) is `encode − zlib − base64`, which `check.py times` prints. The roadmap's options split here: zlib is what `t=f` and shared memory save, base64 is what any transmission over a pty pays, and the copy is what encoding from the PNG's own buffer would save.

**Times in µs on the new fields, `ms` kept.** A small piece decodes in well under a millisecond. The frame line's first four fields are unchanged, and the new ones follow them. Rejected: a second file. One file keeps a frame's pieces next to it.

**"Again" means made again: by name, width and cell size, per `Images`.** Each `Images` keeps the `(name, cols, cell)` it has made in this run. The key names the content, style, width, scale and piece height, but not the cell size, and `pad` depends on the cell. So the cell is in the set's key, and after a change of cell size nothing counts as again. A piece made again is one whose encoded bytes a cache would have held. That covers a piece deleted for the budget and scrolled back to, one that left reach before it was drawn and came back, and a style shown again after another. The frame counts its pieces made again. `check.py` counts *sent* again from the `show` and `delete` lines, as it does now, and the two are checked against each other (task 4.1).

**Writing timed in `Out`.** `Out::write` and `Out::flush` time the inner writer's calls and add them to the frame's `write`. That captures every byte the frame sends to the pty, including the flush in `try_draw` that carries the transmissions. It does not capture time inside ratatui. `check.py times` prints each frame's unaccounted time (`ms` − the steps of its pieces − `write`), so time spent elsewhere shows instead of hiding. Writes after a frame's `end_frame` (the end of the synchronized update and its flush, and the deletes at exit) go into the next frame, or into no frame after the last. `total`'s `write` is the sum of the frame lines, so it matches what `check.py` computes when the total is missing.

**The `total` line when stet is quit**, from `run` in `src/app.rs`, after the last deletes and before `restore`. A stet that is killed (as `verify.sh` kills it) or that panics writes none. `check.py` treats the total as optional and sums the lines itself.

**The clock is read regardless.** `Instant::now()` costs tens of ns, beside a write of kilobytes or a decode of megabytes. Not gating it keeps `Out` and `Images` simple, and leaves nothing to test about gating.

**Bytes per step, for the link.** `write` can show a slow reader, but a small `write` says nothing about the link beyond the Rex server. So `check.py times`, given the steps file, prints the bytes and transmissions of each scroll step. On the phone, a screen recording gives each step's time to the glass. Bytes over seconds is the throughput the link gave.

## Risks / Trade-offs

- [The write time is the pty's, not the phone's] → covered by bytes per step and the phone's screen recording (task 5.2). The finding may be that the link is slow while stet is fast, and that is a finding.
- [`check.py` and `verify.sh` count frames by lines] → `mark()` counts only `frame ` lines, and `frames()` skips the rest, in the same task as the new lines. Older `.bytes` files (four fields, no `piece` lines) still parse, so old runs can be compared.
- [The app tests' meter is not the terminal's] (`src/app/testing.rs` builds it over `io::sink()`) → the wiring in `draw_frame` and `run` is proven by `verify.sh` and `check.py`'s cross-checks (task 4.2). `out.rs` and `images.rs` unit tests prove the parts.
- [The vendor patch grows] → one struct and an accessor, listed with the other patches to upstream, and asked of the owner first, as the roadmap says.

## Migration Plan

None: the file is for checks and bug reports, and stet reads nothing from it.

## Open Questions

- Which document and which scroll to measure on the phone. The default is `sample/sample.md`, with a scroll to the end and back, which is where pieces are made again. Task 5 records what was used.

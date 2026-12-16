# Proposal

## Why

The roadmap's Performance item (milestone 6) lists five ways to make scrolling faster, on the phone above all: encode off the UI thread, keep the encoded bytes, send PNGs by path, shared memory, one upload per block. Each fixes a different cost, and nothing has been measured. `STET_BYTES` says how long a frame took, but not whether the time went to reading the PNG, padding it, zlib, base64 or writing to the terminal, nor how often a piece is sent a second time. This change measures, so the next change is chosen by numbers. It is the item's first step: "Measure first."

## What Changes

- `STET_BYTES` gets a `piece` line for every image stet makes, before the line of the frame that makes it. The line gives:
  - its name and kitty id;
  - its decoded and sent bytes;
  - the time it spent in decoding the PNG, padding it to whole cells, encoding, and the zlib and base64 within encoding;
  - whether it was made before at the same width and cell size.

  An image is made a little before it is drawn, when it comes within a screen. So the times fall in the frame that paid for them, and images made but never sent are counted too.
- The `frame` line gets three fields at its end: the time spent writing to the terminal, the images it made, and how many of those were made again. Its first four fields are unchanged.
- When stet is quit, `STET_BYTES` ends with a `total` line: frames, images made, sent, deleted unsent and made again, and each time summed over the run.
- The vendored ratatui-image keeps its kitty transmission's zlib time, base64 time and length, and says them (`SlicedProtocol::kitty_encoding()`). This joins the patches to upstream.
- `verify/verify.sh` counts frames by their lines alone. `verify/check.py` reads the new lines and checks them against the recording and the log. A new `check.py times` prints each step's median, p90 and share, the bytes per scroll step, and the time no step accounts for. `verify/perf.sh` prints it beside its key-to-screen times.
- The numbers are taken on the Mac and on the phone, on the same document; on the phone with a screen recording of the scroll. They go into the roadmap's Performance item, with the next change they point to.

Out of scope: making anything faster. No encoding moves off the UI thread, no bytes are cached, nothing about how images are sent changes; the pixels and the bytes stet writes to the terminal stay as they are. The Rex probes (cropped placements, `t=f`, synchronized output, the phone's store) are the item's next steps. No new environment variable: the numbers go only where `STET_BYTES` asks for them, and cost nothing beyond reading the clock a few times per image and write.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `settings`: the requirement "STET_BYTES names a file that gets one line per frame" becomes "…a line per frame", with the frame line's three new fields. Two requirements are added: the `piece` lines, and the `total` line.

## Impact

- `src/out.rs`: the meter times writes to the terminal and writes the `piece`, `frame` and `total` lines.
- `src/images.rs`:
  - `show` times decoding, padding and encoding, and returns the measurement;
  - `window` hands out those of the pieces it made;
  - pieces made again and deleted unsent are counted.
- `src/app.rs`, `src/app/bar.rs`: pass the measurements to the meter, and write the `total` line at quit.
- `vendor/ratatui-image/src/protocol/kitty.rs`, `sliced.rs`: zlib and base64 times and the transmission's length.
- `verify/verify.sh` (`mark()`), `verify/check.py`, `verify/perf.sh`, `verify/README.md`, `README.md`, `ARCHITECTURE.md`, `docs/roadmap.md`.
- No change to typesetting: `VERSION` stays, and `tests/pixels.rs` is untouched.

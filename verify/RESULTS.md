# Making and sending images: what was measured

How long stet takes to make an image and put it on the screen, on the Mac and on the phone. Measured on 29 November 2026 with `STET_BYTES`, which has a `piece` line per image made (decode, pad, encode with its zlib and base64, the sizes, whether it was made again), each frame's `write`, and a `total` at quit; `check.py times` sums a run. The phone over a real link is in [phone/RESULTS.md](phone/RESULTS.md), and what Rex holds and draws in [probe/RESULTS.md](../probe/RESULTS.md).

- **Making an image is cheap.**
  - Per image, the median and p90 are: on the Mac, decode 1.07 / 3.93 ms, pad 0.42 / 1.95 ms and encode 0.86 / 2.98 ms; on the phone, decode 0.48 / 1.35 ms, pad 0.15 / 0.53 ms and encode 0.44 / 1.04 ms.
  - Encoding is almost all zlib. Base64 takes under 1% of the time, and the rest of the encoder 1–2%.
  - Over the whole run, making and writing images took 190 ms on the Mac and 74 ms on the phone. Of that, decoding is 37% / 29%, zlib 24% / 26%, writing 24% / 34% and padding 14% / 10%.
- **The worst frame is the first screen's.** The worst frame took 36 ms on the Mac, 32 ms of it making images. A scroll step made at most about 16 ms of images.
- **The link to the phone is not slow at these sizes.** Every step that moved the page finished drawing on the phone within one 16 ms video frame, including those of 150–335 KB that sent 2–6 images. No image arrived after the rest of its step. The steps that sent images were no further apart than those that sent nothing. Writing to the pty took ≤ 2.3 ms at p90 on the phone.
- **The time from key to screen is one frame on the Mac.** `verify/perf.sh` gives a median of 17 ms (p90 17 ms) over 18 keys.
- **Images are seldom made again.** On the phone none were (31 made). On the Mac 8 of 40 were, on the way back up, because the page's 112 MB decoded is over the 64 MiB budget. Those 8 cost 37 ms over the run.
- **Many images made are never sent.** In `verify.sh`'s shorter scroll, 11 of 26 images were made within a screen of the view and never drawn. Making ahead already happens, on the UI thread.
- **Little time is unaccounted for on a shown pane.** On the Mac and the phone, the time no step accounts for is under 1 ms a frame. In `verify.sh`'s detached blocks it was 3–13 ms a frame: not explained, and not on a pane anyone sees.

What the numbers point to:
- **Keeping the encoded bytes saves little.** It saves the 8 images made again, 37 ms over a run, and only on a page larger than the budget.
- **Shared memory and `t=f` would save a few ms an image.** Decode, pad and zlib are a few ms each, so neither is worth a change for speed alone. `t=f` would also have to pad the PNG on disk.
- **Off the UI thread matters only for the first screen** (32 ms on the Mac), not for scrolling.
- **The link and Rex are not the bottleneck** for a scroll of `sample.md`.

So the work after this was not about encoding. It went on to the probes ([probe/RESULTS.md](../probe/RESULTS.md)) and then to one piece height (`openspec/changes/one-piece-height`). Not measured: a page of large figures, a slow network, and the time from the key to the phone's screen (the recording has no key in it).

# Proposal

## Why

Reading on the phone away from the Mac is what stet shows first when it goes public, and nobody has measured it. The phone reaches the Mac through Rex over Tailscale. The one measurement so far (`measure-image-pipeline`, 29 Nov) was on the home network and found that the link was not the bottleneck there: every step drew within one video frame. It left three things unmeasured, and says so: a slow network, a page of large figures, and the time from a key to the phone's screen. Since then the phone's body is 26 px, so the same document is about twice as many screens of images.

The numbers of 29 Nov also point at where a slow link would hurt: a step that brings in new images writes 150–335 KB, which is one to three seconds at 1 Mbit/s. That is a guess until it is measured, and the fixes differ by what the measurement finds (fewer bytes an image, sending ahead while the reader reads, sending the screen's pieces first).

This is to be more than one pass: a measurement that can be run again after each change, so each optimisation is judged against the same steps, the same documents and the same links, and so there are targets to say when the phone is good enough to release.

## What Changes

- **stet says when.** `STET_BYTES` gets a line with the wall-clock time of each input stet takes and of each frame it finishes writing, so a run can be laid beside a recording of the phone's screen and beside the network's counters.
- **A marker the recording can see.** With `STET_MARK=1` stet paints one cell at the pane's top left in a colour that steps with every frame that an input caused. In a screen recording, the frame where the cell changes is the frame where stet's answer reached the glass.
- **`verify/phone.sh`**, run on the Mac while the phone shows a tab it opens. It runs a fixed list of steps on a fixed list of documents, waits for stet's `idle` after each, and records per step: stet's own numbers, the bytes Tailscale sent to the phone (`tailscale status --json`, the peer's `TxBytes`), and the link (`tailscale ping`: the round trip, and whether the path is direct or a relay). It then asks for three swipes by hand.
- **`verify/glass.py`** reads an iOS screen recording of that run and gives what the reader saw, per step: when stet's frame arrived, when the page stopped changing, and for how long some part of the screen was not yet its final self; and for the swipes: how often the page moved, and the longest freeze.
- **A baseline**, measured by Tahir on three links (home Wi-Fi, cellular, and a throttled link if the phone offers one) and written to `verify/phone/RESULTS.md`, with the bottlenecks it shows ranked.
- **Targets**, chosen by Tahir from the baseline, written beside it. `public-release` waits for them. The optimisation changes that follow are each measured with the same script and add a dated section to the results.

Out of scope:
- any optimisation. This change only measures; what to change comes from what it finds;
- measuring Rex's insides (how the server queues or re-encodes images). Its effect shows in the bytes Tailscale carries and in the recording; a finding that points at Rex becomes a report for Rex's Discord, drafted for Tahir to post;
- the true time from a finger on the glass to stet: a screen recording does not show touches. The way up is estimated from the round trip;
- the Mac's screen, which `verify/perf.sh` measures;
- running any of this in CI: it needs the phone and a person.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `settings`: `STET_BYTES` gets `input` and `at` lines with wall-clock times; a new variable `STET_MARK=1` paints the marker cell.

## Impact

- `src/out.rs` (the `STET_BYTES` lines), `src/app.rs` and `src/draw.rs` (the marker, the input's time), `README.md` (the two settings), `verify/phone.sh`, `verify/glass.py`, `verify/lib.sh`, `verify/check.py` (it must pass over the new lines), `verify/README.md`, `verify/phone/RESULTS.md` (new), `docs/roadmap.md`.
- Needs `ffmpeg`, `tailscale` and `jq` on the Mac, and Tahir with the phone: to start and stop the screen recording, to swipe, to send the recording to the Mac, and to switch links.
- Order: after `phone-body-size` (the size measured is the size released). Before `one-piece-height` is applied, or with it measured against this baseline: bigger pieces mean bigger single uploads, which a slow link feels. Before `public-release`, which waits for the targets.

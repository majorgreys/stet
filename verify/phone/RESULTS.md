# Reading on the phone: what was measured

Made with `verify/phone.sh` and `verify/glass.py` (see `verify/README.md`). The run's own files are in `verify/out/phone/NAME/` and are not kept in the repository.

**Targets:** none for 0.1.0. They are set from this baseline once the other links are measured.

**To do:** a `cellular` run (Wi-Fi off on the phone) and a `3g` run (Settings › Developer › Network Link Conditioner, if the phone has it). Only Wi-Fi is measured so far.

## Wi-Fi, 15 December 2026

iPhone 15 Pro, Rex iOS 1.0.2, a pane of 53 × 37 cells of 21 × 53 px. Home Wi-Fi, a direct Tailscale path; the round trip was 11 ms (median of ten) before the run and 26 ms after, 125 ms at most. stet as it was that day, before 0.1.0. Nothing but the prompts touched the phone, and all 909 marker steps of the run were found in the recording.

`arrive` is from the input to the first of stet's answer on the glass (an estimate, see the README); `settle` is from then until the page last changed. Median, and the most in brackets, in ms.

| Step | n | plan: arrive | settle | report: arrive | settle | figures: arrive | settle |
|---|---|---|---|---|---|---|---|
| cold open | 1 | | 467 | | 217 | | 200 |
| page (`C-d`) | 9 | 60 (233) | 0 (17) | 174 (187) | 0 | 136 (197) | 0 |
| line (`j`) | 10 | 81 (225) | 0 (2067) | 57 (195) | 0 | 53 (115) | 0 |
| back (`C-u`) | 4 | 60 (113) | 0 | 52 (115) | 0 | 71 (111) | 0 (17) |
| end (`G`) | 1 | 383 | 0 | 170 | 0 | 161 | 0 |
| top (`gg`) | 1 | 95 | 217 | 217 | 17 | 218 | 0 |
| fold (`zM`) | 1 | 214 | 0 | 110 | 0 | 49 | 0 |
| unfold (`zR`) | 1 | 473 | 0 | 129 | 0 | 49 | 0 |
| edit of the file | 1 | 101 | 150 | 45 | 83 | 70 | 50 |
| warm open | 1 | | 0 | | 0 | | 0 |
| key after 30 s away | 1 | 156 | 0 | 110 | 0 | 164 | 0 |

One line step of `plan` went on changing for 2.1 s after it showed; it is the only step of 99 that was not whole within half a second.

**Swipes.** Three slow and three fast a document; the fast ones run together as one. While a swipe moved the page it moved 14 to 38 times a second (25 to 35 for most). The longest the page stood still inside a slow swipe was 50 to 450 ms; inside the fast ones 100 to 517 ms, and the page went on moving for about half a second after the last event.

**Bytes.** stet wrote 4 to 9 MB a document for each half of the run. A new screen of the page is one image of about 1 MB as sent (8.9 MB before it is packed); a step that needs none is 1 to 8 KB. The six swipes cost 3.9 to 7.8 MB a document. What went over the link could not be counted: Rex's built-in Tailscale is a node of its own.

**What the reader waits for, on this link:** nothing much. Every key shows within a quarter of a second, bar the two that send several images at once (`G` and `zR` on `plan`, 0.4 to 0.5 s), and the page is whole as it shows. The megabyte for each new screen is what a slower link will make the reader wait for, and what the cellular and throttled runs are to measure.

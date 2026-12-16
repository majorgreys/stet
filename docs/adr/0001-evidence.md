# ADR 0001, evidence: what was measured in Rex

The measurements behind [ADR 0001](0001-a-page-is-rows-of-images.md). They were taken on 2026-11-26 on a Mac, with previews of the Rex Mac app, server and CLI, against the first working cut of this stet. Later measurements are in [probe/RESULTS.md](../../probe/RESULTS.md) and, for the phone, [verify/phone/RESULTS.md](../../verify/phone/RESULTS.md).

The stet before this one was written in TypeScript and was never public; its code is not in this repository. It is here only as the other side of one comparison.

## Sent once against sent again

The same scroll was run three times against each program: this stet, which sends an image once and then writes placeholder cells, and the TypeScript stet, which placed images at cells and sent them again as they came back into view.

| Median of 3 runs | sent once (this stet) | sent again (the TypeScript stet) |
|---|---|---|
| bytes, first screen | 938,251 | 933,832 |
| bytes, `j` ×10 | 695,093 | 3,483,572 |
| bytes, `C-d` ×3 | 1,335,098 | 1,886,270 |
| bytes, `gg` back to the top | 23,530 | 786,447 |
| bytes, whole run | 2,991,890 | 7,090,121 |
| image uploads, whole run | 9 | 31 |
| image uploads during `gg` | 0 | 6 |

Byte and upload counts matched across runs to within 0.1%. Going back to the top is the plain case: every image is already held, so nothing is sent but text.

The two programs differed in more than this (language, terminal library, a separate render process), so the table shows what sending once saves on this scroll and not what each of those is worth.

**Setup:**
- A tab the Mac app drew, with stet in a 95×62 pane of 16×35 px cells.
- One key every 2 s, and a fresh image cache each run.
- The test document was `sample/plan.md` plus a 90-line code block and `sample/sample.md`.
- This stet sent zlib-compressed RGBA in the stream. The TypeScript stet sent zlib-compressed RGB, plus one image as a file.

In the same run, the recording of everything stet wrote showed 27 frames, 21 of which uploaded nothing; no image was sent twice; and the screen was never cleared whole.

## Rex limits behind the budgets

| | Limit | Source | stet's budget |
|---|---|---|---|
| B1 | one image is capped at 128 MiB decoded, and going over it is reported, no longer silent | [probe/RESULTS.md](../../probe/RESULTS.md); an earlier Rex silently dropped images of 10 MB or more | 9,000,000 bytes per piece (`STET_BUDGET_ONE`) |
| B2 | a pane's image store evicts the oldest image at 128 MiB, on the Mac and on the iPhone alike | [probe/RESULTS.md](../../probe/RESULTS.md); on the iPhone, `probe/phone-store.py` (below) | 64 MiB of live images (`STET_BUDGET_ALL`), half the limit |
| B3 | on iOS, `ESC[2J` frees the uploaded image data | Rex Discord feedback | the screen is never cleared whole; it is wiped row by row |

**The phone's store.** `probe/phone-store.py` keeps image 1 on screen while it adds 2,000,000-byte images, one every 3 s. It ran in a pane the iPhone showed. The Rex server answered `ENOENT` for image 1 from image 68, at 136,000,000 bytes, just past 128 MiB (134,217,728 bytes). On the phone the image went blank at about 68–70, read by eye. So the phone keeps no less than the server: the limit is the server's 128 MiB, and stet's 64 MiB budget leaves half of it free.

## Rex behaviour found while measuring

Neither of these is a stet bug. Both stand in the way of a fully unattended run of `verify/verify.sh`.

- **The Mac app doesn't follow `rex focus` from the CLI.** After `rex focus`, the server's active window changes, but the Mac app keeps showing its tab. The scripts wait `STET_VERIFY_WAIT` seconds for a person to click the tab.
- **An unfocused pane is dimmed** to about 75%. Any pixel check has to focus the pane it measures.

## Open

- [ ] Repeat the phone checks in the iOS Simulator, so they run without a person at the phone. This needs a Simulator build of Rex, which is not offered to users (the iPhone app ships only through the App Store and TestFlight), and an iOS simulator runtime on the Mac. A simulated iPhone's graphics path and memory limits may differ from a real device's, so its results would not replace the real-phone ones.

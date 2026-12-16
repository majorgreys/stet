# Design

## Context

- **The link.** Every Rex client here connects over Tailscale (`rex client list --json`: `principal.transport` is `tailscale`, with a `path`). `tailscale status --json` gives each peer's `TxBytes`, `RxBytes`, `CurAddr` (a direct path) and `Relay` (a DERP region); `tailscale ping` gives the round trip and the path taken.
- **What stet logs.** `STET_BYTES`: per frame its bytes, uploads, build time and write time; per image its decoded and sent sizes and what making it took. `STET_LOG`: events (`show`, `delete`, `retypeset`, `idle`). Neither has a wall-clock time, so a run cannot be laid beside anything measured outside stet.
- **What the scripts do.** `verify/verify.sh` step 7 runs the phone's geometry in a detached block, which no phone shows. `verify/perf.sh` measures key-to-settled on the Mac from a `screencapture` recording, with a `cat` pane beside stet as the clock. The phone shows one pane at a time and its recording is made on the phone, so that method does not carry over.
- **29 Nov on the home network**: a scroll step that brought in images wrote 150–335 KB and drew within one 16 ms video frame. The phone's page was then set at 18 px.
- **What a person does by hand on the phone**: taps the bar's `↓` (a page), swipes (wheel events, one line each at the phone's cell height), taps `outline`, opens a document the agent just wrote, and comes back to a pane after the phone slept.

## Goals / Non-Goals

**Goals:**
- For each step a reader takes, on each link: what the reader saw (when the answer arrived, when the page was whole, how long part of it was unfinished) and where the time went (stet, the bytes, the link).
- For a swipe: how smoothly the page moved and the longest freeze.
- The same run, repeatable after every change, in about ten minutes of Tahir's time a link.
- A ranked list of bottlenecks and a set of targets.

**Non-Goals:**
- Precision under one video frame (16.7 ms).
- An exact finger-to-glass time.
- Automating the phone: starting the recording and swiping stay by hand.

## Decisions

### What is collected

| Data | From | Why |
|---|---|---|
| Per input: its kind and when stet read it | `STET_BYTES` `input` | The start of what stet did for it; the cadence of a swipe's events as they arrive |
| Per frame: when written, bytes, uploads, build ms, write µs, the marker's colour | `STET_BYTES` `frame`, `at` | stet's own share; a `write` that grows means Rex is not taking the bytes |
| Per image: decoded and sent bytes, making times | `STET_BYTES` `piece` | Bytes a screen; whether making is ever the cost |
| Per step: `retypeset`, `show`, `delete`, `idle` | `STET_LOG` | When stet thought it was done; images dropped for the budget |
| Per step: bytes sent to the phone | `tailscale status --json`, the phone's `TxBytes`, before the step and after `idle` plus 2 s | What crossed the network, against what stet wrote: whether Rex shrinks, repeats or holds back images |
| Per run: round trip (10 pings: least, median, most), direct or relay, the phone's Rex version | `tailscale ping`, `rex client list --json` | The link each number belongs to |
| Per step on the glass: `arrive`, `settle`, `unfinished` | the screen recording, by `glass.py` | What the reader saw |
| Per swipe on the glass: moves a second, longest freeze, `unfinished` | the recording, with the `input wheel` lines | Perceived scrolling |

- **`arrive`** is the video frame where the marker cell takes the step's colour: stet's answer has started to reach the glass. stet sends a frame's images before its cells, so the marker is written first of all, ahead of both.
- **`settle`** is the last video frame before the next step in which the page's area changed: every image is in.
- **`unfinished`** is, between the two, how long at least 2% of the page's area differed from the settled frame. It is what a reader calls blank or half-drawn. The area's worst fraction is kept with it.
- **From key to glass** cannot be read straight off the recording: the recording's clock is the phone's, not the Mac's. `glass.py` lines the two clocks up on the step whose marker came soonest after its input, takes that step's delay to be half the round trip, and gives every other step's delay against it. So a step stuck behind the bytes of the one before shows as late, and the figure is said to be an estimate. The recording gives the part after that exactly: `settle − arrive`.

### The marker

One cell, top left, four pure colours in turn, stepped only by the first frame after an input. *Instead of* finding changes in the page alone: a step whose images are already on the phone changes the page in one frame, and one whose images are late changes it in several; without the marker the first of those frames cannot be told from the last of the step before. Pure red, green, blue and yellow do not occur in a typeset page, so `glass.py` finds the cell by its colour and needs no layout of the phone's screen. *Instead of* a number drawn as text: reading digits from a video needs OCR; a colour needs one pixel. It is a setting (`STET_MARK=1`), off by default, drawn as a terminal cell so it travels as text does.

### The steps

`phone.sh` opens a tab `stet-phone`, starts stet there with `STET_MARK`, `STET_BYTES`, `STET_LOG` and a cache folder of its own (`STET_CACHE`, emptied for the cold steps), waits until the phone owns the pane, and runs, waiting for `idle` and then 2 s after each:

1. **open, cold**: stet starts on the document with an empty cache (typeset, then the first screen).
2. **page** ×8: `C-d`, the bar's `↓`.
3. **line** ×10: `j`.
4. **back** ×4: `C-u`, over pages already sent.
5. **jump**: `G`, then `gg`.
6. **fold**: `zM`, then `zR`.
7. **edit**: one sentence of the file changed on disk.
8. **open, warm**: stet quit and started again on the same file (the cache on disk is full; the phone has no images).
9. **after away**: the script asks Tahir to leave Rex for the Home Screen for 30 s and come back, then sends `C-d`. (Locking the phone would end the screen recording.)
10. **swipes**: the script says "swipe up three times, slowly, then three times fast", and waits for a key on the Mac.

Each step's keys are sent with `rex send` to stet's pane; the time each was sent is logged beside stet's `input` line.

### The documents

Three, each run through all the steps: `verify.sh`'s test document (`make_doc`: prose, a 90-line listing, then `sample.md` with its figures); a long plain report (about 3,000 words of prose, lists and inline code, the shape of an agent's plan); and a page heavy in figures (eight mermaid diagrams and four SVG charts). The last two are written by `verify/phone/make_docs.py` from a fixed seed, so every run sets the same pages and no block's images stand in for another's; their words mean nothing. *Instead of* one document: text compresses to little and figures do not, and the three answer different questions.

### The links

- **Home Wi-Fi**, the baseline of 29 Nov's kind.
- **Cellular**, Wi-Fi off, where Tahir usually reads away from home.
- **Throttled**, if the iPhone offers Network Link Conditioner (Settings › Developer, present once the phone has been paired with Xcode): the `3G` and `Very Bad Network` profiles. Optional: if the menu is not there, the run is skipped and the results say so.

A run is named for its link and date (`verify/phone.sh cellular`), and writes to `verify/out/phone/NAME/`.

### The recording

Tahir starts an iOS screen recording before he presses a key to begin and stops it at the end, then sends the file to the Mac (AirDrop) and names it to `glass.py`. `glass.py` uses `ffmpeg` to read frames, finds the marker, matches the marker's steps in order to the `at … mark` lines (the first is the sync: both sides count from it), and writes a table per step and a summary. It refuses a recording whose count of marker steps differs from the log's, and says where they part. The recording stays out of the repository (`verify/out/` is ignored).

### The results and the targets

`verify/phone/RESULTS.md` is committed: per dated run, the link's numbers, a table per document (step, stet ms, bytes written, bytes on the wire, `arrive` estimate, `settle − arrive`, `unfinished`), the swipes, and under them what the numbers point to, ranked by how much of a reader's wait each explains. The first run is the baseline.

Targets are Tahir's, set once the baseline is read, since what is reachable is not known before. A starting proposal, to be replaced: on cellular, a page step is whole within 300 ms of arriving at the median and 800 ms at the worst; no part of the screen is unfinished for more than 1 s; a swipe never freezes for more than 250 ms; a warm open shows its first screen within 1 s. `public-release` names these as its gate.

## Risks / Trade-offs

- **The marker changes what is measured.** One text cell a frame is a few bytes. → Accepted; it is in every run, baseline and after.
- **`TxBytes` counts everything sent to the phone**, other panes and Rex's own chatter too. → The script reads it over 5 idle seconds first and reports that rate beside each step; the phone shows only stet's tab during a run.
- **A relay or a path that changes mid-run** makes a run's steps unequal. → The path is read before and after; a run whose path changed is marked.
- **The recording drops or repeats frames** under load. → `glass.py` uses each frame's timestamp, not its number, and reports the recording's own frame rate.
- **Swipes by hand differ run to run.** → Three slow and three fast, medians reported; they rank changes roughly, and the scripted steps rank them exactly.
- **Ten minutes a link, three links, after every change** is Tahir's time. → A change that claims a gain on one link is measured on that link and on Wi-Fi only; the full set is run for the baseline and before the release.
- **The measurement shows the problem is Rex's.** → Then the finding is a report with a recording and the `.rec` file, and stet's part is what it can do around it.

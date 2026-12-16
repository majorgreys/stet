# Verifying stet in Rex

`verify.sh` shows that `stet` works in real Rex panes, with nobody at the keyboard, and measures what a scroll costs. It can measure another stet beside it as a baseline.

```sh
verify/verify.sh        # every step; exits 1 if a step FAILs
verify/verify.sh show   # opens a stet-verify tab for your own check, and leaves it open
verify/perf.sh          # optional: key-to-settled time from a screen recording
```

Run it from inside a Rex pane on the Mac. It needs `rex`, `jq`, `python3`, `cargo` and `swift`. A baseline needs a second stet, named by `STET_BASELINE_CMD`; see [The baseline](#the-baseline).

Each step prints `PASS`, `FAIL` or `SKIP` with its evidence. A step that can't be done on this machine right now (the display is asleep, say) is a `SKIP` with the reason; it never counts as a pass or a failure. The results go to `verify/out/`, which isn't committed.

## What it touches

The script makes its own blocks and tabs, labelled `stet-verify…`, and closes them when it ends, also when it fails or is interrupted. It never sends keys to, resizes or closes any other pane.

Most steps run in **detached blocks**: terminals in no tab, which no Rex app shows. Rex lets a script give a detached block any size, so the Mac and phone layouts are exact and repeatable, and nothing moves on your screen.

Steps 5 and 9 want a pane the Mac app really draws. For them the script opens a `stet-verify` tab, makes it the session's active tab for about 2 minutes (three paced cost runs; 3 to 4 minutes and six runs with a baseline), and gives the focus back. If the display is asleep or the Mac app is showing another session, it doesn't do that: step 5 is skipped and step 9 runs in detached blocks. The Mac app (preview.35) doesn't follow a `rex focus` from the CLI, so set `STET_VERIFY_WAIT=60` and click the `stet-verify` tab (`stet-perf` for `perf.sh`) when it appears; the script waits that many seconds for it (default 10). `STET_VERIFY_DETACHED=1` forces detached blocks, for a run that must not change the active tab.

## The steps

| Step | What it does | What a pass proves |
|---|---|---|
| 1 build | `cargo build --release` | The binary builds and `stet --version` answers. |
| 2 scroll, recorded | Runs `stet` on the test document in a detached block of 86×62 cells of 16×35 px (the right 45% of a Mac window), with `STET_REC`, `STET_BYTES` and `STET_LOG` set. Sends `j` ×10, `C-d` ×3 and `gg`, waiting for an `idle` line after each. Then kills stet, so the recording doesn't end by leaving the alternate screen. | stet starts, draws, takes keys and settles after each one. The keys really scrolled: the screen after the last `C-d` shows other images than the first screen, and images were uploaded after the first screen. An `idle` line alone wouldn't show that, because stet logs one after a frame that changed nothing. |
| 3 bytes | Cuts `scroll.rec` into frames by the byte counts in `scroll.bytes`, and reads the kitty uploads (`a=T`) in each. | There are frames, as many as the last step saw, and uploads among them. Each frame's logged upload count is what its bytes hold. Every upload is a `show` line of the same kitty id, for an image that wasn't on screen. A frame with no new `show` uploads nothing, so scrolling over pages already sent costs no image bytes. Nothing after the last counted frame holds an upload. |
| 4 replay and capture | Opens a block of the same size running `cat scroll.rec` (in raw mode), and reads it with `rex capture --format=vt`. | Two things. **Replay fidelity:** the recording alone gives the same placeholder cells (`U+10EEEE`), row for row and column for column, as stet's own pane had when it was killed, and after `gg` they are again those of the first screen. **Live ids:** each cell carries, in its colour, the low 24 bits of a kitty id from a `show` line with no later `delete`. It doesn't prove the cells are in the right place for the document: the script has no second source for that. Placement is checked by the screenshot (step 5) and by you. |
| 5 screenshot | `screencapture -l` of the Rex window while it shows stet, with stet's pane focused (Rex dims the others), cropped to the pane, checked by `shotcheck`. | At least 60% of the pane is within ΔE 3 of the page background or the code-block surface (a first screen can be mostly code), and the crop isn't one colour: pages are on the glass. The picture stays in `out/shot.png` for a person to look at. |
| 6 review | Runs stet with `--agent` set to a block running `cat`. Clicks row 3, clicks it again, sends `a`, types `why?`, sends Enter. | A click selects and a second click quotes. The agent pane holds `[review plan.md`, `comment on "` and `": why?`, and `plan.md.review.jsonl` has two lines, of kind `quote` and `comment`. |
| 8 edit timing | Changes one sentence of that copy on disk. | stet follows the file: `STET_LOG` gets a `retypeset MS` line under 500 ms, counted from the file event, and the status names one changed block. |
| open | Runs `stet open plan.md` with `REX_BLOCK` set to a `cat` pane in a tab of its own. | `stet open` splits a pane labelled `stet` beside that pane, running `stet FILE --agent <that pane>`, and it draws. Without `REX_BLOCK` it exits 2. |
| pdf | Runs stet in a detached block of the Mac's geometry with `STET_PAPER=a4` and a `rex` ahead of the real one on its `PATH` that passes everything on but `open`, which it only notes. Sends `p`. | stet says `making pdf…` and then `pdf opened`; `rex open` was given a `plan.pdf` that is a PDF, of A4 pages where `pdfinfo` is installed. The file is kept as `out/plan.pdf`. No viewer opens: that `rex open` shows the file on the Mac and on the phone is your check. |
| 7 phone geometry | Steps 2 and 3 again in a detached block of 45×40 cells of 30×66 px. | The same holds at an iPhone's size. A block taller than one piece was split and its later pieces were sent, and every piece sent is at most `split_h × w × 4` ≤ 9,000,000 decoded bytes, in whole cells. |
| 9 cost and baseline | Runs stet three times through the same scroll, one key every 2 s, and samples CPU and memory with `ps`. Then the same for the baseline, if `STET_BASELINE_CMD` names one. | Nothing by itself: it writes the table in `summary.md`. Without a baseline the step is a `SKIP` that says so, and the table has stet's column alone. |
| never clears | Searches every stet recording of the run for `ESC[2J`. | stet never cleared the whole screen, which on Rex iOS would free the uploaded images. |

**The test document** is `sample/plan.md` with a 90-line code block put in after its summary, and `sample/sample.md` after its end. `sample/plan.md` alone ends within a page or two, so a scroll through it proves little; the code block is taller than one piece at phone size. Every run, the baseline included, shows this document, under the name `plan.md`.

Step 5 crops the window picture to its lower right corner, where the stet pane is, less the bar on the last row. If Rex lays the window out differently, give the crop yourself: `STET_SHOT_CROP="X Y W H"` in pixels.

### The baseline

The baseline was the TypeScript stet, which this stet replaced. Its numbers against the Rust stet for one scroll are in [ADR 0001's evidence](../docs/adr/0001-evidence.md).

By default there is no baseline. Step 9 measures stet alone, reports `SKIP` with the reason, and writes a one-column table. The skip is not a failure.

To measure a baseline again, set `STET_BASELINE_CMD` to the `bin/stet` of a checkout of the TypeScript stet, if you have one (it is not in this repository), set up as its README says:

```sh
STET_BASELINE_CMD=~/src/stet-typescript/bin/stet verify/verify.sh
```

`STET_BASELINE_CMD` must be the path of an executable file. A relative path is taken from the directory `verify.sh` is run from, and `verify.sh` makes it absolute before use, because the panes it runs in start elsewhere. A bare command name is not looked up on `PATH`. If it names no file that can be run (a directory, say), the step is also a `SKIP`.

TypeScript stet has no `STET_REC`, `STET_BYTES` or `idle` line, so it's measured from outside. `script` records what it writes. The script waits after each key until that recording hasn't grown for 1 s. Uploads are counted by scanning the recording for kitty `a=T` and `a=t` commands. It runs on a copy of `plan.md` in a temporary directory outside the repository, with its own cache, so its `.review.jsonl` never lands in the repo.

The baseline doesn't run quite as a user runs TypeScript stet, in two ways, and `summary.md` says so under its table:

- **`STET_VIEW=typeset` is forced.** TypeScript stet opens in its text view, which sends no images.
- **`REX_BLOCK` is unset in a detached block.** TypeScript stet draws pages only when Rex tells it the pane's owner isn't a phone. A detached block has no owner, so there it's run without `REX_BLOCK`, which it reads as "not in Rex, so not a phone". In a pane the Mac app shows, it keeps `REX_BLOCK` and may send images another way (as files), so compare its byte counts with that in mind.

Each program runs three times and the table gives the least, the median and the most of each number. TypeScript stet's first screen has varied several-fold between runs, so one run isn't a baseline.

## Reading the results

- **`out/summary.md`**: every step with its evidence, what was skipped and why, and the cost table (`stet`, and `baseline` when there is one; each cell least / median / most of three runs).
- **`out/*.rec`**: every byte stet wrote to the terminal. `cat out/scroll.rec` in a Rex pane of the same size (86×62) replays the run. These are the attachments for a Rex bug report.
- **`out/*.bytes`**: `STET_BYTES`. Times are in µs, except the frame's `ms`.
  - `frame N bytes B transmits T ms M write W made K again A`: one line per frame. It gives the frame's size, the images it uploaded, and how long stet took to build and write it. Then the time spent writing to the terminal, the images it made, and how many of those were made again.
  - `piece NAME ID bytes D sent S decode … pad … encode … zlib … base64 … again G`: one line per image made, before the line of the frame that made it. An image is made when its piece comes within a screen of the screen. That is usually some frames before the frame that draws and sends it, which uploads it under the same `ID`. So a slow frame has the pieces it paid for above it. `bytes` is the decoded size, `sent` the transmission's length. `zlib` and `base64` are part of `encode`. `again 1`: the piece was made before at the same width and cell size, so a cache of encoded bytes would have saved it.
  - `total frames F made P sent T unsent U again A decode … pad … encode … zlib … base64 … write W`: the last line, only when stet is quit (`verify.sh` kills it, so its runs have none). `unsent` counts the images deleted without ever being sent.

  `check.py times BYTES [STEPS]` summarizes a run.
- **`out/*.log`**: `STET_LOG`, one event per line: `start`, `cell W H`, `show KEY-N KITTYID`, `delete KEY-N KITTYID`, `retypeset MS`, `idle`, `status TEXT`.
- **`out/*.steps`**: after each step of the scroll, the frames and recorded bytes so far. The per-step numbers come from these.
- **`out/*.vt`**: `rex capture --format=vt` of stet's pane (`first`, `mid` after the last `C-d`, `live` after `gg`) and of the replay.
- **`out/cost.rust.N.*`**: run N of the cost step, with its recording and its numbers as JSON. **`out/cost.ts.N.*`** are the baseline's, when there is one.
- **`out/agent.txt`, `out/review.jsonl`**: what the agent pane showed and what the review file holds, from step 6.

In the cost table, bytes are what the program wrote to its terminal. CPU is `ps` cputime: stet with its children; the rex server as a whole process, so its figure includes whatever else the server did in those seconds. Rex.app's CPU is given only when the Mac app drew the pane.

## phone.sh and glass.py: reading on the phone, over its link

`verify.sh` runs the phone's geometry in a block no phone shows. `phone.sh` measures the real thing: stet in a pane the phone shows, over whatever link the phone is on, with the phone's screen recorded. It is a measurement, never a pass or a fail, and it needs a person with the phone for about ten minutes.

```sh
verify/phone.sh wifi                 # NAME names the run, by its link: wifi, cellular, 3g
verify/glass.py ~/Downloads/RPReplay.mp4 verify/out/phone/wifi
python3 -m unittest verify/test_glass.py    # glass.py on a recording made for the test
```

It needs `rex`, `jq`, `python3`, `perl`, `tailscale` and a built stet for `phone.sh`, and `ffmpeg` for `glass.py`.

**A run, start to finish:**

1. Put the phone on the link to measure (home Wi-Fi; Wi-Fi off for cellular; Settings › Developer › Network Link Conditioner for a throttled one, if the phone has that menu). Open Rex on it, on this session.
2. On the Mac, in a Rex pane of the session: `verify/phone.sh NAME`. It opens a tab `stet-phone` and asks you to show that tab on the phone and to start a screen recording (Control Centre). Press Enter on the Mac.
3. It runs the steps on each of three documents, waiting for stet to settle after each. Leave the phone alone, but keep its screen on. Twice per document it asks for something by hand, and waits for Enter on the Mac:
   - leave Rex for the Home Screen for 30 s and come back. Do not lock the phone: that ends the recording;
   - swipe up three times slowly, then three times fast.

   Touch the phone at no other time: a scroll in the middle of the scripted steps is in the numbers. An Enter pressed before a prompt is shown answers nothing.
4. When it says so, stop the recording, send it to the Mac (AirDrop), and run `glass.py` on it.

**The steps**, per document: a cold open (an empty cache), `C-d` ×8, `j` ×10, `C-u` ×4, `G`, `gg`, `zM`, `zR`, an edit of the file on disk, then stet quit and opened again (the cache full, the phone with no images), `C-d`, the 30 s away, `C-d`, and the swipes. **The documents**: `plan` (`verify.sh`'s test document), `report` (3,000 words of prose and lists) and `figures` (eight diagrams and four charts); the last two are written by `verify/phone/make_docs.py` from a fixed seed. Name one or two after NAME to run only those.

**What it writes**, in `verify/out/phone/NAME/`:

- **`steps.tsv`**, a line per step: when it was sent and when stet was idle (ms since the epoch, as the script saw them, to about 0.3 s), stet's frame numbers before and after, the bytes and image uploads stet wrote for it, and Tailscale's count of bytes sent to the phone before it and 2 s after it settled (`tx_before`, `tx_after`). The two byte counts differ by what Rex does between stet and the phone, and by whatever else was sent to the phone meanwhile: `idle-tx-5s` has what Tailscale sent in 5 s of nothing. **With Rex's built-in Tailscale they are empty**: Rex is then a node of its own, this machine's `tailscaled` carries none of its traffic, and Rex reports no count of its own. The script says so when it starts.
- **`link.json`**: before and after the run, ten `tailscale ping`s (least, median, most, in ms), whether they went direct or through a relay, and the phone's Rex version.
- **`DOC.cold.bytes`, `DOC.warm.bytes`, `.log`**: `STET_BYTES` and `STET_LOG` of each stet. The `input KIND T` and `at N T [mark K]` lines give the time of each input and of each frame.
- **`glass.tsv`** and **`swipes.tsv`**, once `glass.py` has read the recording.

**How the recording is read.** stet is run with `STET_MARK=1`: the pane's top left cell is a block of red, green, blue or yellow that steps with the first frame after every input, and is written before anything else of that frame. `glass.py` finds that cell in the recording by its colours, matches each step it takes to the `at … mark` line of the frame that took it, and compares the page's area frame by frame. Per step:

| Column | What it is |
|---|---|
| `arrive` | ms from the input to the marker's step on the glass: when stet's answer began to show. **An estimate**: see below |
| `settle` | ms from the marker's step until the page last changed: every image is in |
| `unfinished` | ms, between the two, during which 2% or more of the page was not yet as it ended up: what reads as blank or half-drawn |
| `changed` | the share of the page the step changed |
| `bytes`, `transmits` | what stet wrote for the step |
| `wire` | what Tailscale sent the phone over the step |

and per swipe: how many scroll events it was, how many times a second the page moved while it moved, the longest freeze in ms, and for how long the page went on moving after the last event.

**`arrive` is an estimate.** The recording's clock is the phone's and stet's is the Mac's. `glass.py` lines them up on the step whose marker came soonest after its input, takes that step to have arrived in half the round trip of `link.json`, and gives every other step against it. A step held up behind the bytes of the one before shows as late, which is what the column is for; the time a finger takes to reach stet is not in it at all, since a recording shows no touches. `settle`, `unfinished` and the swipes' numbers come from the recording alone.

A phone sent several frames at once shows the last, so the marker passes over colours: a swipe's steps arrive several to a change, and so do those made while Rex was off the screen. Each is given the change that first showed it or a later step. With four colours, which step of a swipe a change shows is known only to within four, some tens of ms.

`glass.py` refuses a recording whose marker steps are not the run's, and says at which step they part. A recording cut short, or of another run, is the usual reason.

## perf.sh

`perf.sh` is optional and never passes or fails. It records the Rex window for 20 s with `screencapture -v` while it sends the same key to stet and to a `cat` pane beside it, 20 times. With `ffmpeg` it finds the frame where `cat` echoes each key and the last frame in which stet's pane changes, and prints the median and p90 of the difference, next to stet's own frame times from `STET_BYTES`. Under them, `check.py times` gives what making and sending the images took.

It needs the Mac's display awake with the Rex window visible, Screen Recording permission for the terminal it runs in, and `ffmpeg`. Without any of them it says so and stops. It doesn't ask for the permission.

## Your check

The script can't see the phone, and it can't make a real click. That part is yours, once.

1. Run `verify/verify.sh show`. It opens a `stet-verify` tab: stet on the right, a `cat` pane on the left that stands in for the agent.
2. **On the Mac**, open that tab. Click a paragraph: it's selected. Click it again: it's quoted, and the quote appears in the `cat` pane.
3. **On the phone**, open the `stet-verify` tab and answer:
   1. Are the pages sharp?
   2. How fast does a screen fill?
   3. Does a tap select, and a second tap quote?
4. Close the tab with the `rex window close …` line the script printed.

The image budgets were chosen from what Rex on the Mac holds; the phone's image store was never measured. Past its limit Rex drops an image without telling stet, so stet can't see it happen: a page that goes blank or shows the wrong picture on the phone is what it looks like. Two variables lower the budgets without a rebuild. Set them in the pane, then run `stet FILE` yourself:

- `STET_BUDGET_ONE=BYTES`: the most decoded (RGBA, width × height × 4) bytes of one image. Default 9000000. Pieces are cut shorter to fit, but never shorter than one row of cells.
- `STET_BUDGET_ALL=BYTES`: the most decoded bytes of all the images stet keeps in the terminal at once. Default 67108864 (64 MiB). Images furthest from the screen are deleted first; those within a screen of it are kept even over the budget.

Both are read once, at startup, as whole numbers of bytes. A value that is 0 or not a number keeps the default; the bar and a `status` line in `STET_LOG` say so. `verify.sh` gives its own values of both (or none) to every stet it records, and step 7 checks the piece sizes against them: `STET_BUDGET_ONE=2000000 verify/verify.sh` checks a run with 2 MB pieces.

If one of these fails, it goes to Rex as a bug report with the matching `.rec` attached, naming the open Discord report it belongs to: the display scale (programs can't learn the viewing display's scale) or kitty graphics performance.

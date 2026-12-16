# Design

## Context

- **`probe/probe.sh`** runs a small server in a pane it splits beside `$REX_BLOCK`. The orchestrator writes `cmd.N.json` files, and the server sends kitty sequences to its tty, reads Rex's replies and writes `res.N.json`. Each probe:
  - first waits until the Mac app owns the pane (`guard`), since a phone viewing a pane takes it over;
  - judges "drawn" from `screencapture -x`, by counting magenta and green pixels (`shot`).

  The 25 Nov results (`probe/RESULTS.md`): one image may be 128 MiB decoded on the Mac, the pane's store holds 128 MiB and drops the oldest image silently, `rex capture` keeps placeholders, and the CLI cannot resize a pane the Mac app shows.
- **`probe/phone-store.py`** is the phone's store probe, judged by eye: one magenta image re-placed while green ones pile up, with the count printed large. It has not been run on a phone.
- **How stet places images.** stet places every image by unicode placeholders. A placeholder cell names its image row and column by diacritics, and there are 297 of them, which is why a page is at most 297 columns (`MAX_PAGE_COLS`). A piece is scrolled by drawing only some of its rows (`render_with_skip`). So stet needs no source rectangle to scroll within an image. It needs pieces because:
  - `STET_BUDGET_ONE` is 9,000,000 bytes, a guess for the phone;
  - an image shown by placeholders can be at most 297 rows of cells tall.

  On the Mac, 297 rows of 35 px at the widest page (3072 px) is about 127 MB, just under the 128 MiB cap.
- **Already seen on the phone** (`measure-image-pipeline`'s screen recording, 29 Nov): every scroll step that moved the page changed in one 60 Hz frame. No image row arrived after the others.

## Goals / Non-Goals

**Goals:**
- For each device, a yes or no, with Rex's reply and version, for:
  - a cropped virtual placement;
  - a cropped direct placement;
  - a placement moved by a new rectangle;
  - a PNG by path;
  - DEC 2026.
- The phone's limits: the largest one image it draws, and its store.
- Probes that can be run again after a Rex release, and give the same kind of answer.

**Non-Goals:**
- Timing. The measurement covered it, and a probe image is not a page.
- Automating the phone's judgement. Rex for iOS cannot be screenshotted from here, so a person answers.

## Decisions

**The Mac's probes go into `probe.sh`, and the phone's into a new `probe/phone-probe.py`.** `probe.sh` judges by screenshot and guards on the Mac app's ownership, both of which the phone cannot use. `phone-probe.py` follows `phone-store.py`: one self-contained script, run as the command of a pane the phone shows, that asks and logs. It copies the twenty lines of `transmit` and `cells` rather than sharing a module. That is how the two probe scripts already stand, and it keeps each runnable alone with `python3`.

**The answer to each probe is a colour.** Every image is half magenta, half green, cut across the middle:
- a crop to the bottom half must show green and no magenta;
- moving the same placement (`p=`) to the top half must show magenta and no green, because it replaces the placement rather than adding one;
- a PNG by path is solid green.

On the Mac, `shot()` already counts these colours. On the phone, the script asks "green only?" or "magenta only?" and reads `y` or `n` from the keyboard. Asking for one colour only catches a client that ignores the crop and shows both halves.

**The crop probes:**
- **Virtual:** transmit only (`a=t`), then `a=p,U=1,i,p,x,y,w,h,c,r` and placeholder cells. This is what stet would use: placeholders keep line-by-line scrolling and survive `rex capture`.
- **Direct:** `a=p,i,p,x,y,w,h,c,r,C=1` at a cursor position. This is what `tdf` and `bookokrat` use.
- **Moved:** the same `p=` placed again with the other half.

A client that answers `OK` but draws the whole image fails. The reply and the drawing are recorded apart.

**The file probe.**
- The PNG is written by the probe itself (a minimal encoder from `zlib` and `struct`, solid green, 400×200) into `$PROBE_WORK`. The transmission is `a=T,U=1,t=f,f=100,i,c,r` with the path in base64.
- On the phone the path names a file on the Mac, where the Rex server runs. The probe shows whether the server reads it and forwards the pixels, or passes the path on.
- `t=t` (a temporary file, deleted after reading) is probed beside it with a copy. It is what stet would use if it wrote padded pieces to send.

**The sync probe.** It writes DECRQM, `CSI ? 2026 $ p`, and reads `CSI ? 2026 ; Ps $ y`:
- `Ps` 1 or 2 means recognized (set or reset);
- 0 means not recognized;
- no reply within 2 s means not answered.

The reply comes from whichever side keeps the terminal's state, likely the server. So whether the phone's renderer honours it is judged by eye: a 10-row image is drawn row by row inside one synchronized update, 50 ms apart, and the person says whether it appeared at once or grew. On the Mac a screenshot taken in the middle of the update shows whether it is drawn there, though it takes some luck with timing. The 29 Nov recording is recorded beside it.

**The phone's single-image limit is stepped, not searched.** The sizes are 9, 16, 36, 67, 100 and 134 MB decoded (solid colour, so cheap on the wire), each answered by eye. A bisection needs a dozen answers per edge, and stet's budget needs only the step it falls between. If the phone fails between two steps that matter, a second run bisects there.

**Ownership on the phone.** The phone takes the pane over when it views it, and the Mac must not take it back during the run. `phone-probe.py` prints the pane's cell size in pixels from `CSI 16 t` and logs it, so a run judged at the Mac's cell size is plain to see. The user keeps the Mac app on another tab while it runs.

## Risks / Trade-offs

- [An answer by eye can be wrong] → each probe asks for one colour and names it. A second run of any disputed probe is cheap, and the log keeps Rex's replies beside the answers.
- [`probe.sh`'s pane is split beside `$REX_BLOCK`, and the Mac app must show this session] → `guard` already waits for the Mac app's ownership (`PROBE_OWNER_WAIT`, 120 s); the user switches the Mac app to this session first.
- [A large image hangs the phone's app] → the steps stop at 134 MB, the Mac's cap, and the script deletes each image (`a=d,d=I`) before the next.
- [Rex changes between the Mac and phone runs] → `rex whoami` and the clients' versions are logged with every run.

## Migration Plan

None.

## Open Questions

- Whether a Rex report is needed depends on the results; the draft is written only if something stet would use is missing or wrong.

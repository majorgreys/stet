# Rex probe results

Measured 2026-11-25 with `probe.sh` on the Mac: Rex Mac app 0.1.0-preview.35, Rex Server & CLI 0.1.0-preview.25.
The probe pane was 95×62 cells of 16×35 px, and the Mac app owned it for every result below.

```
BUDGET_ONE=134189056
BUDGET_ALL=134000000
CAPTURE_KEEPS_PLACEHOLDERS=yes
RESIZE_OWNED_PANE=no
```

These are Mac values. The iPhone app's limits were not measured (it can't be screenshotted from here), so a
later task that wants to be safe on the phone should stay well under them; 9,000,000 is the plan's fallback.

## 1. Single cap: `BUDGET_ONE=134189056`

- The largest square image that answered `OK` and drew is 5792×5792, which is 134,189,056 RGBA bytes.
- 5793×5793 (134,235,396 bytes) answered `ENOMEM: out of memory` and did not draw. The edge was tried twice.
- So the cap is 128 MiB (134,217,728) of decoded RGBA per image, and going over it is no longer silent.
- The 10 MB drop in `docs/spike-architecture.md` is gone: nothing changed between 9,998,244 and 10,497,600 bytes.
- The cap is on decoded bytes, not on bytes sent. Noise images that don't compress drew at every size tried,
  sent raw (no `o=z`) up to 4096×4096 (89.7 MB on the wire) and zlib'd up to 5792×5792 (94.2 MB on the wire).

Search steps (side, reply, drawn): 256 OK yes · 2048 OK yes · 4096 OK yes · 8192 ENOMEM no · 6144 ENOMEM no ·
5120 OK yes · 5632 OK yes · 5888 ENOMEM no · 5760 OK yes · 5824 ENOMEM no · 5792 OK yes · 5808 ENOMEM no ·
5800 ENOMEM no · 5796 ENOMEM no · 5794 ENOMEM no · 5793 ENOMEM no · 5792 OK yes · 5793 ENOMEM no.

## 2. Store eviction: `BUDGET_ALL=134000000`

- Images of 500×1000 (2,000,000 RGBA bytes) were uploaded one by one into one pane. After each upload, image 1
  was placed again with `a=p` and its cells were rewritten.
- Through N=67 (134,000,000 bytes) the re-place answered `OK` and image 1 stayed on screen.
- At N=68 (136,000,000 bytes) it answered `ENOENT: image not found` and image 1 was blank. The first N is 68.
- A second run with 8,000,000-byte images agreed: `OK` through 16 images (128,000,000), `ENOENT` at 17.
- So the pane's store holds 128 MiB of decoded RGBA and drops the oldest image first, even while it is on
  screen and has just been placed again. The upload that causes the drop still answers `OK`.

## 3. Capture: `CAPTURE_KEEPS_PLACEHOLDERS=yes`

`rex capture --format=vt` of a row of 20 placeholder cells kept all 20 `U+10EEEE` characters, each with its
row and column diacritics, and the foreground colour that carries the image id:

```
ESC[0m ESC[38;2;0;0;7m U+10EEEE U+0305 U+0305  U+10EEEE U+0305 U+030D  U+10EEEE U+0305 U+030E  …  ESC[0m
```

## 4. Resize: `RESIZE_OWNED_PANE=no`

`rex api call com.superlogical.terminal.resize` from the CLI, checked with `com.superlogical.terminal.size`:

| Block | Owner | Before | Asked | After | Changed |
|---|---|---|---|---|---|
| The pane the Mac app is showing | the Mac app | 95×62 | 88×59 | 95×62 | no |
| A detached block (`session.new_block`) | none | 80×24 | 73×21 | 73×21 | yes |

Both calls returned `{}` with no error. The request on the shown pane wasn't added to its `desired` list.
A detached block reports 8×16 px cells, not 0×0.

## 5. 30 Nov: crops, files, DEC 2026, and the phone

Measured 2026-11-30, Rex Server & CLI 0.1.0-preview.25 on the Mac. On the Mac, `probe.sh crop file sync`
(Rex Mac app 0.1.0-preview.37, a pane of 16×35 px cells, owned by the Mac app throughout) read the screen.
On the iPhone (Rex iOS 0.1.1, cells of 25×55 px as `CSI 16 t` reported them), `probe/phone-probe.py`
asked and the user answered. The same script was first run on the Mac, and all 14 of its answers agreed with
`probe.sh`'s. The logs are in `probe/logs/2026-11-30/`.

```
                    Mac   iPhone
CROP_VIRTUAL        no    no
CROP_MOVE           no    no
CROP_DIRECT         yes   yes
CROP_MOVE_DIRECT    yes   yes
FILE_T_F            yes   yes
FILE_T_T            yes   yes
SYNC_REPLY          yes   yes
SYNC_SHOT           yes   yes
BUDGET_ONE          134189056 (128 MiB)   between 100,000,000 (draws) and 134,235,396 (ENOMEM)
BUDGET_ALL          134000000             134000000
```

**The image is half magenta (top) and half green (bottom), 400×200, shown in 20×8 cells.**

- **Crop, virtual (`a=t`, then `a=p,U=1,i=21,p=5,x=0,y=100,w=400,h=100,c=20,r=8` and placeholder cells
  that name p=5 in their underline colour).** Both replies are `OK`, but the whole image is drawn, fitted into
  the cells: on the Mac 2,733 green and 2,837 magenta pixels against 9,858 green for the direct crop. Placing
  the same `p=5` again with `y=0` changes nothing. The phone shows the same. (The phone's first run answered
  `y` to the green half by mistake, the user said; `PROBE_ONLY=crop` was run again and answered `n`.)
- **Crop, direct (`a=p,i=21,p=5,x=0,y=100,w=400,h=100,c=20,r=8,C=1` at a cursor position).** Green only
  (9,858 green, 49 magenta). Placed again with `y=0` it is magenta only (9,998 magenta, 0 green): the
  placement is replaced, not added. Same on the phone.
- **PNG by path.** `a=T,U=1,t=f,f=100,i=31,c=20,r=8` with the path in base64 answers `OK` and draws, on both.
  On the phone the path names a file on the Mac, so the server reads it and sends the pixels on. `t=t`
  (a copy named `…/T/tty-graphics-protocol-stet-probe.png`) draws too, and the file is deleted after.
- **DEC 2026.** `CSI ? 2026 $ p` is answered `CSI ? 2026 ; 2 $ y` (recognized, reset) on both.
  A 10-row image whose cells were written a row every 100 ms: without the mode, a screenshot 350 ms in had
  4,346 of 11,236 green pixels; inside `CSI ? 2026 h` … `l` it had 0, and all 11,236 at the end. On the
  phone the user saw the first grow row by row and the second appear at once.
- **One image on the phone.** Green squares of 1500, 2000, 3000, 4093 and 5000 px (9 to 100 MB) answered
  `OK` and drew. 5793 px (134,235,396 bytes) answered `ENOMEM: out of memory` and did not, as on the Mac.
- **The phone's store.** `phone-store.py` with 2,000,000-byte images: re-placing image 1 answered `OK`
  through 67 images (134,000,000 bytes) and `ENOENT: image not found` from 68, and the user saw image 1
  on the phone until then. With 8,000,000-byte images: `OK` through 16 (128,000,000), `ENOENT` at 17, where the user saw
  image 1 go blank.
  The phone holds what the server holds: 128 MiB per pane, oldest dropped first.

The `ENOMEM` and `ENOENT` replies come from the server, and the phone drew everything the server kept,
so the limits measured on 25 Nov are the server's and hold for both apps.

## Notes

- **Phone.** An iPhone (Rex iOS 0.1.1-preview.2142) was attached to the session during the work. When it views
  a pane it becomes that pane's owner. A first partial run was discarded for that reason and everything was
  measured again. `probe.sh` now waits for the Mac app to own the pane before each probe, checks the owner at
  each step, and voids a store run in which the owner changes. One 2 MB store run was voided that way and
  run again.
- **Drawn or not** was read from `screencapture -x` by counting the image's colour in the screenshot. The edge
  screenshots (5792, 5793, store 68) were also looked at by eye. Screenshots are not kept in the repo.
- **Store count.** `probe.sh store` uploads up to 80 images by default. `PROBE_STORE_W`, `PROBE_STORE_H` and
  `PROBE_STORE_MAX` change the image size and the count.
- **`probe.sh wire`** is the extra noise-image probe quoted in section 1.
- **`probe.sh crop file sync`** are named probes, not run by default. Run them with the Mac app showing this
  session; each sets its keys in `results.json` (see the header of `probe.sh`). The sync probe's verdict
  needs its unsynced run to catch a partial image in the middle shot; if it does not, `SYNC_SHOT` says so.
- **`probe/phone-probe.py`** asks by eye what `probe.sh` reads from the screen, in a pane the phone shows
  (see its docstring). `probe/logs/` keeps each run's `results.json` and the phone's logs.

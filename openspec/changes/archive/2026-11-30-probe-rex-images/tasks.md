# Tasks

Commits are titled `probe-rex-images X.Y: …` and name only human authors.

## 1. The Mac's probes (`probe/probe.sh`)

- [x] 1.1 The pane server gains the operations the new probes need:
  - `send_only` (`a=t`, a striped image: half magenta, half green);
  - `place_virtual` (`a=p,U=1` with `p,x,y,w,h,c,r`) followed by placeholder cells;
  - `place_direct` (`a=p` with `x,y,w,h,c,r,C=1` at a given cell);
  - `send_file` (`t=f` or `t=t`, `f=100`, the path in base64);
  - `query` (write bytes, return what the tty answers within a timeout).

  A minimal PNG writer (`zlib`, `struct`) makes the file probe's image. Test: `probe.sh capture` still gives `CAPTURE_KEEPS_PLACEHOLDERS=yes` on the Mac, and `python3 -c` on the extracted script writes a PNG that `sips -g pixelWidth` reads as 400. Commit.
- [x] 1.2 Three new probes:
  - `crop`: virtual and direct, each cropped to the green half, then the same placement moved to the magenta half;
  - `file`: `t=f` and `t=t`;
  - `sync`: the DECRQM reply, plus a 10-row image drawn row by row inside `CSI ? 2026 h` … `l`, with a screenshot taken partway.

  Each probe records Rex's replies and the colour counts, and sets keys in `results.json`: `CROP_VIRTUAL`, `CROP_DIRECT`, `CROP_MOVE`, `FILE_T_F`, `FILE_T_T`, `SYNC_REPLY`, `SYNC_SHOT`. Each is `yes` or `no`, with the reason when it is `no`. `probe.sh` with no arguments still runs only the four old probes; the new ones are named. Test: `probe.sh crop file sync` on the Mac, with the Mac app on this session, gives every key and a screenshot per answer in `$PROBE_WORK`. The header comment and `RESULTS.md`'s Notes say how to run them. Commit.

## 2. The phone's probes (`probe/phone-probe.py`)

- [x] 2.1 `phone-probe.py`, run as the command of a pane the phone shows (`rex window new stet-phone-probe --shell=none -- python3 probe/phone-probe.py`). It:
  - prints Rex's version and the pane's cell size from `CSI 16 t`, then waits for a key;
  - runs `single` (decoded sizes of 9, 16, 36, 67, 100 and 134 MB, each image deleted before the next), `crop`, `file` and `sync`, the same sequences as task 1;
  - asks for each, in large text, "GREEN only? y/n" (or the colour that applies), and reads the key;
  - logs every reply and answer to `$PROBE_WORK/phone-probe.json`.

  `PROBE_ONLY=crop,sync` runs a subset. Test: run it once in a pane on the Mac, with the user answering. Its answers for `crop`, `file` and `sync` agree with task 1.2's, and its `single` answers are `y` up to 100 MB (under the Mac's 128 MiB) and `n` at 134 MB. Commit.

## 3. On the phone (with the user)

- [x] 3.1 With the Mac app on another tab and the phone on this session:
  - run `phone-probe.py`;
  - then run `phone-store.py` (2 MB images, then 8 MB images if the store is over 100 MB, as on the Mac).

  Keep both logs, and the phone's Rex version. If an answer is in doubt, run that probe again with `PROBE_ONLY`.

## 4. The results

- [x] 4.1 `probe/RESULTS.md`:
  - a dated section for this run, with Rex's versions on both devices;
  - per probe, the Mac's result and the phone's, with the replies;
  - the phone's `BUDGET_ONE` (the step it falls between) and `BUDGET_ALL`;
  - the 25 Nov sections kept as they are.

  Verify by reading it against `results.json` and `phone-probe.json`. Commit.
- [x] 4.2 The roadmap's Performance item:
  - mark the probe step done with the date;
  - say per device whether one upload per block is possible and up to what size, which of crop, `t=f`, `t=t` and DEC 2026 work, and what the phone's store holds;
  - name what the next change should be (for example, the budgets set per device, or blocks sent whole up to 297 rows), and what the probes ruled out.

  If something stet would use is missing in Rex, draft a short report under `probe/` (what was sent, what came back, on which versions) for the user to post to Rex's Discord. Verify by reading it against 4.1. Commit.

## Workflow follow-up

- Archive the change (`/openspec-archive-change probe-rex-images`); it has no delta specs.
- The next Performance change is named from 4.2.

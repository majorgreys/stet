# Proposal

## Why

`measure-image-pipeline` found that encoding is not what makes scrolling slow (roadmap, milestone 6, Performance, "Measure first"). The item's next step is to probe Rex. Its other options all depend on what Rex does with kitty images, and that is known only for the Mac (`probe/RESULTS.md`, 25 Nov):

- **One upload per block.** stet cuts a block into pieces of at most `STET_BUDGET_ONE` (9,000,000 bytes) because the phone's limit on one image has never been measured. On the Mac it is 128 MiB. A placeholder image can already show any of its rows, so a block sent whole needs no source rectangle while it fits that limit and the 297 rows a placeholder can name. Past them, the viewers' way is a cropped placement.
- **The phone's store.** `STET_BUDGET_ALL` (64 MiB) stands in for a size nobody has measured. `probe/phone-store.py` was written for it and never run on a phone.
- **The PNG by its path (`t=f`).** stet's pieces are PNG files already. Whether Rex reads a file on the server's machine and forwards it to the phone is unknown.
- **Synchronized output (DEC 2026).** Whether Rex honours it is unknown. The backlog asks for it to be reported to Rex if image rows tear while scrolling.

## What Changes

- **On the Mac, judged from screenshots,** `probe/probe.sh` gets three new probes:
  - `crop`: a virtual placement (`U=1`) and a direct placement, each with a source rectangle (`x,y,w,h`), and the same placement moved by a new rectangle;
  - `file`: a PNG sent by its path (`t=f,f=100`);
  - `sync`: the DECRQM query for mode 2026, and its reply.
- **On the phone, judged by eye,** a new `probe/phone-probe.py` runs in a pane the phone shows. It covers:
  - the phone's limit on one image (sizes stepped up to the Mac's 128 MiB);
  - `crop`, `file` and `sync`, as on the Mac.

  The person answers each "is the block green?" with `y` or `n` on the phone's keyboard. The script logs the answers and Rex's replies.
- **`probe/phone-store.py`** is run on the phone, as written.
- **Results:** `probe/RESULTS.md` gets a section per probe for both devices, with Rex's versions. The roadmap's Performance item records what they decide:
  - whether one upload per block is possible, and to what size per device;
  - whether `t=f` and cropped placements work on each device;
  - whether Rex honours DEC 2026.
- If Rex is missing something stet would use, a short report is drafted for Rex's Discord. The user posts it: stet's agent posts nothing.

Out of scope: any change to stet itself. The budgets, the piece height and the way images are sent stay as they are; the next change uses these results. Not in scope either:
- shared memory (`t=s`), which the measurement ruled out;
- the redraw key, which is not a probe.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

None. The probes are tools under `probe/`; stet's behaviour does not change (`skip_specs: true`).

## Impact

- `probe/probe.sh`: the `crop`, `file` and `sync` probes, and the pane server's operations they need.
- `probe/phone-probe.py` (new), `probe/phone-store.py` (run, and changed only if it fails on the phone).
- `probe/RESULTS.md`, `docs/roadmap.md`.
- Needs the user at the Mac (to click the probe pane, since the Mac app does not follow `rex focus`) and at the phone (to answer each probe).

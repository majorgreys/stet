#!/usr/bin/env python3
"""What the reader saw: a screen recording of the phone, read beside a run of verify/phone.sh.

  verify/glass.py RECORDING RUNDIR

RUNDIR is verify/out/phone/NAME. The run was made with STET_MARK=1, so the
pane's top left cell is a marker that steps through red, green, blue and yellow,
once for every input stet answered. This finds the marker in the recording,
matches each step it takes to the `at N T mark K` line of the frame that took
it, and for every step of steps.tsv writes to RUNDIR/glass.tsv:

  arrive      ms from the input to the marker's step on the glass: an estimate
              (see below)
  settle      ms from the marker's step until the page last changed
  unfinished  ms, in between, during which 2% or more of the page was not yet
              as it ended up
  changed     the share of the page the step changed

and for each swipe: how often the page moved a second, and its longest freeze.

The recording's clock is the phone's and stet's is the Mac's. They are lined
up on the step whose marker came soonest after its input: that step is taken
to have arrived in half the link's round trip (link.json), and every other
step is given against it. `settle` and `unfinished` come from the recording
alone and need no such assumption.

It needs ffmpeg and ffprobe. It refuses a recording whose marker steps are not
those of the run, and says where they part.
"""
import json
import statistics
import subprocess
import sys
from pathlib import Path

FPS = 60
MARKS = [(255, 0, 0), (0, 255, 0), (0, 0, 255), (255, 255, 0)]
SETTLED = 0.002  # the share of the page still differing, under which it is settled
UNFINISHED = 0.02
MOVED = 0.003  # the share of the page that differs between two frames when it moved
GONE = 0.5  # s without a marker: stet is not on the screen


class Refused(Exception):
    pass


def run(cmd):
    got = subprocess.run(cmd, stdout=subprocess.PIPE, stderr=subprocess.PIPE)
    if got.returncode != 0:
        raise Refused("%s failed: %s" % (cmd[0], got.stderr.decode(errors="replace")[-400:]))
    return got.stdout


def ffmpeg(args):
    return run(["ffmpeg", "-v", "error", "-nostdin"] + args + ["-f", "rawvideo", "-"])


def probe(recording):
    out = run(["ffprobe", "-v", "error", "-select_streams", "v:0", "-show_entries",
               "stream=width,height:format=duration", "-of", "json", str(recording)])
    info = json.loads(out)
    stream = info["streams"][0]
    return stream["width"], stream["height"], float(info["format"]["duration"])


# ---------------------------------------------------------------- the marker


def find_marker(recording, w, h):
    """The marker's box (x, y, w, h) in the recording's px: the pixels that
    were more than one of the four colours in the course of it. A red
    recording light is one colour all along, and so is not it."""
    k = 4
    sw, sh = w // k, h // k
    lut = "if(gt(val,200),255,if(lt(val,80),0,128))"
    raw = ffmpeg(["-i", str(recording), "-vf",
                  "fps=2,scale=%d:%d:flags=area,lutrgb=r='%s':g='%s':b='%s'" % (sw, sh, lut, lut, lut),
                  "-pix_fmt", "rgb24"])
    size = sw * sh * 3
    seen = {}
    for at in range(0, len(raw) - size + 1, size):
        frame = raw[at:at + size]
        for colour, rgb in enumerate(MARKS):
            pattern, i = bytes(rgb), frame.find(bytes(rgb))
            while i >= 0:
                if i % 3 == 0:
                    seen.setdefault(i // 3, set()).add(colour)
                i = frame.find(pattern, i + 1)
    cells = [p for p, colours in seen.items() if len(colours) > 1]
    if not cells:
        raise Refused("no marker in the recording: was the run made by verify/phone.sh (STET_MARK=1), "
                      "and is this its recording?")
    xs, ys = [p % sw for p in cells], [p // sw for p in cells]
    # inside its edge, where the video's colours are not mixed with the page's
    x, y = min(xs) * k + k, min(ys) * k + k
    return x, y, max((max(xs) - min(xs)) * k - k, 2), max((max(ys) - min(ys)) * k - k, 2), min(ys) * k


def colour_of(rgb):
    for colour, want in enumerate(MARKS):
        if all(abs(a - b) <= 80 for a, b in zip(rgb, want)):
            return colour
    return None


def marker_events(recording, box):
    """[(frame, colour or None)]: each frame the marker became another colour, or went."""
    x, y, w, h = box
    raw = ffmpeg(["-i", str(recording), "-vf",
                  "fps=%d,crop=%d:%d:%d:%d,scale=1:1:flags=area" % (FPS, w, h, x, y), "-pix_fmt", "rgb24"])
    colours = [colour_of(raw[i:i + 3]) for i in range(0, len(raw) - 2, 3)]
    # a frame or two of a mixed colour between two colours is the change, not a gap
    for i in range(1, len(colours) - 1):
        if colours[i] is None and colours[i - 1] is not None:
            after = next((c for c in colours[i:i + 3] if c is not None), None)
            if after is not None:
                colours[i] = colours[i - 1]
    events, last = [], "start"
    for frame, colour in enumerate(colours):
        if colour != last:
            events.append((frame, colour))
            last = colour
    return events, len(colours)


# ---------------------------------------------------------------- the run


def read_run(rundir):
    """The steps of steps.tsv, and for each stet of the run (DOC.RUN) what its
    STET_BYTES says: its frames' times and marks, and its inputs."""
    steps = []
    lines = (rundir / "steps.tsv").read_text().splitlines()
    head = lines[0].split("\t")
    for line in lines[1:]:
        row = dict(zip(head, line.split("\t")))
        for key in ("n", "sent_ms", "idle_ms", "frame_before", "frame_after", "bytes", "transmits"):
            row[key] = int(row[key] or 0)
        steps.append(row)
    stets = {}
    for step in steps:
        name = "%s.%s" % (step["doc"], step["run"])
        if name in stets:
            continue
        frames, inputs, pending = [], [], []
        for line in (rundir / (name + ".bytes")).read_text().splitlines():
            words = line.split(" ")
            if words[0] == "input":
                pending.append((words[1], int(words[2])))
                inputs.append((words[1], int(words[2])))
            elif words[0] == "at":
                mark = int(words[4]) if len(words) > 4 and words[3] == "mark" else None
                frames.append({"n": int(words[1]), "at": int(words[2]), "mark": mark,
                               "input": pending[0][1] if pending and mark is not None else None,
                               "kind": pending[0][0] if pending and mark is not None else None})
                if mark is not None:
                    pending = []
        if not frames:
            raise Refused("%s.bytes has no `at` line: stet is older than the run script" % name)
        stets[name] = {"frames": frames, "inputs": inputs}
    return steps, stets


def expected(steps, stets):
    """The marker's steps the recording must show, in order: for each stet its
    first frame (the marker appears) and then every frame with a mark."""
    out, done = [], set()
    for step in steps:
        name = "%s.%s" % (step["doc"], step["run"])
        if name in done:
            continue
        done.add(name)
        colour = 0
        for i, frame in enumerate(stets[name]["frames"]):
            if frame["mark"] is not None:
                colour = frame["mark"]
            if i == 0 or frame["mark"] is not None:
                out.append({"stet": name, "frame": frame["n"], "at": frame["at"], "input": frame["input"],
                            "kind": frame["kind"],
                            "colour": colour, "start": i == 0})
    return out


LOST = 20  # s after it was due within which a step must show, or it never did
LOST_SWIPE = 2  # the same for a step of a swipe, whose frames the phone may pass over
EARLY = 0.25  # s before it was due that a step may show: the first step's own delay is in the clocks' offset


def match(want, events):
    """Gives each expected step the video frame it was seen at (`video`), and
    returns the Mac's time of video frame 0, roughly. The first step sets the
    two clocks against each other. Each later one is seen at the marker's next
    change, no earlier than EARLY before the step was due, to the step's own
    colour or to that of a step after it already made by then: a phone that
    is sent several frames at once shows the last, so a swipe's steps arrive
    several to a change, and so do the steps made while Rex was off the screen. With four colours, which of them a change shows is
    known only to within four steps, some tens of ms in a swipe.

    A step of a swipe that never shows has no `video`; any other is refused."""
    seen = [(frame, colour) for frame, colour in events if colour is not None]
    first = next((i for i, (f, c) in enumerate(seen) if c == want[0]["colour"]), None)
    if first is None:
        raise Refused("the marker never shows the first colour of the run")
    offset = want[0]["at"] - seen[first][0] * 1000 / FPS
    due = [(step["at"] - offset) / 1000 * FPS for step in want]
    at, k = first, 0
    while k < len(want):
        step, upto = want[k], k
        early = EARLY * FPS
        lost = (LOST_SWIPE if step["kind"] == "wheel" else LOST) * FPS
        while at < len(seen) and seen[at][0] <= due[k] + lost:
            frame, colour = seen[at]
            if frame >= due[k] - early:
                # the first step from this one on, of this stet, of that colour and made by then
                upto = k
                while (upto < len(want) and want[upto]["stet"] == step["stet"] and due[upto] <= frame + early
                       and want[upto]["colour"] != colour):
                    upto += 1
                if upto < len(want) and want[upto]["stet"] == step["stet"] and due[upto] <= frame + early:
                    break
            at += 1
        else:
            if step["kind"] == "wheel":
                step["video"] = None
                k += 1
                continue
            raise Refused(
                "the recording and the run part at marker step %d of %d (%s, stet's frame %d, colour %d, due %.1f s "
                "into the recording): the marker does not take that colour within %d s of then. Is the recording "
                "whole, and of this run?" % (k + 1, len(want), step["stet"], step["frame"], step["colour"],
                                             due[k] / FPS, LOST))
        for s in want[k:upto + 1]:
            s["video"] = seen[at][0]
        at, k = at + 1, upto + 1
    return offset


# ---------------------------------------------------------------- the page


def differences(recording, page, start, frames, against=None):
    """Per frame from `start` (a video frame), the share of the page that
    differs from the frame `against`, or from the frame before it."""
    x, y, w, h = page
    crop = "crop=%d:%d:%d:%d" % (w, h, x, y)
    tail = "format=gray,lutyuv=y='if(gt(val,28),255,0)',scale=16:16:flags=area"
    span = ["-ss", "%.4f" % (start / FPS), "-t", "%.4f" % (frames / FPS), "-i", str(recording)]
    if against is None:
        graph = "[0:v]fps=%d,%s,tblend=all_mode=difference,%s" % (FPS, crop, tail)
        raw = ffmpeg(span + ["-filter_complex", graph, "-pix_fmt", "gray"])
    else:
        still = ["-ss", "%.4f" % (against / FPS), "-i", str(recording)]
        graph = ("[1:v]fps=%d,%s,trim=end_frame=1,loop=loop=-1:size=1:start=0[s];"
                 "[0:v]fps=%d,%s[v];[v][s]blend=all_mode=difference:shortest=1,%s" % (FPS, crop, FPS, crop, tail))
        raw = ffmpeg(span + still + ["-filter_complex", graph, "-pix_fmt", "gray"])
    return [sum(raw[i:i + 256]) / (256 * 255) for i in range(0, len(raw) - 255, 256)]


def measure_step(recording, page, arrive, end):
    """settle, unfinished (ms) and changed, for a step whose marker stepped at
    video frame `arrive` and whose page is as it ends up at frame `end`."""
    diffs = differences(recording, page, arrive, max(end - arrive, 1), against=end)
    late = [i for i, d in enumerate(diffs) if d > SETTLED]
    settle = (late[-1] + 1) if late else 0
    unfinished = sum(1 for d in diffs if d > UNFINISHED)
    return settle * 1000 / FPS, unfinished * 1000 / FPS, diffs[0] if diffs else 0.0


def gestures(inputs, gap=400):
    """The wheel inputs as swipes: [(first ms, last ms, count)], parted by `gap` ms."""
    out = []
    for kind, at in inputs:
        if kind != "wheel":
            continue
        if out and at - out[-1][1] <= gap:
            out[-1] = (out[-1][0], at, out[-1][2] + 1)
        else:
            out.append((at, at, 1))
    return out


def measure_swipe(recording, page, first, last, until=None):
    """Between video frames `first` and `last` (+1.5 s, but not past `until`,
    where the next swipe begins): moves a second while it moved, the longest
    freeze (ms) and how long it moved on after `last` (ms; under 0 when the
    page stopped first, at the document's end)."""
    after = int(1.5 * FPS) if until is None else max(min(int(1.5 * FPS), until - last - 2), 1)
    diffs = differences(recording, page, first, last - first + after)
    moved = [i for i, d in enumerate(diffs) if d > MOVED]
    if len(moved) < 2:
        return None
    span = (moved[-1] - moved[0]) / FPS
    freeze = max(b - a for a, b in zip(moved, moved[1:])) * 1000 / FPS
    return len(moved) / span if span else 0.0, freeze, (first + moved[-1] - last) * 1000 / FPS


# ---------------------------------------------------------------- the report


def read(recording, rundir):
    w, h, _ = probe(recording)
    bx, by, bw, bh, top = find_marker(recording, w, h)
    events, total = marker_events(recording, (bx, by, bw, bh))
    steps, stets = read_run(rundir)
    want = expected(steps, stets)
    offset = match(want, events)
    page = (0, top, w, h - top)

    link = [json.loads(line) for line in (rundir / "link.json").read_text().splitlines() if line.strip()]
    trips = [entry["ms"]["median"] for entry in link if entry.get("ms")]
    half = statistics.median(trips) / 2 if trips else 0.0
    lost = sum(1 for s in want if s["video"] is None)
    want = [s for s in want if s["video"] is not None]
    delays = [s["video"] * 1000 / FPS + offset - s["input"] for s in want if s["input"] is not None]
    base = min(delays) if delays else 0.0
    # the video frame at which the phone shows what the Mac's clock calls `ms`
    on_glass = lambda ms: (ms - offset + base - half) / 1000 * FPS

    by_stet = {}
    for s in want:
        by_stet.setdefault(s["stet"], []).append(s)
    gone = [f for f, c in events if c is None]
    rows, swipes = [], []
    for i, step in enumerate(steps):
        name = "%s.%s" % (step["doc"], step["run"])
        mine = [s for s in by_stet[name] if step["frame_before"] < s["frame"] <= step["frame_after"]]
        row = dict(step, arrive="", settle="", unfinished="", changed="", wire="")
        if step.get("tx_before") and int(step.get("tx_after") or 0):  # 0 after: not counted
            row["wire"] = int(step["tx_after"]) - int(step["tx_before"])
        if mine and step["step"] not in ("swipes", "away"):
            first = mine[0]
            later = [s["video"] for s in want if s["video"] > mine[-1]["video"]]
            ends = [f for f in gone if f > mine[-1]["video"]] + later + [total]
            # the page as it ended up: just before the next step, or 2 s after stet said idle
            end = min(min(ends) - 2, int(on_glass(step["idle_ms"])) + 2 * FPS)
            end = max(end, mine[-1]["video"] + 1)
            settle, unfinished, changed = measure_step(recording, page, first["video"], end)
            row.update(settle=round(settle), unfinished=round(unfinished), changed=round(changed, 3))
            if first["input"] is not None:
                row["arrive"] = round(first["video"] * 1000 / FPS + offset - first["input"] - base + half)
        if step["step"] == "swipes":
            inputs = [(k, t) for k, t in stets[name]["inputs"] if step["sent_ms"] <= t <= step["idle_ms"] + 2000]
            found = [g for g in gestures(inputs) if g[2] >= 3]  # one event or two is a touch, not a swipe
            for n, (a, b, count) in enumerate(found, 1):
                until = int(on_glass(found[n][0])) if n < len(found) else None
                got = measure_swipe(recording, page, int(on_glass(a)), int(on_glass(b)), until)
                if got:
                    swipes.append({"doc": step["doc"], "swipe": n, "events": count, "ms": b - a,
                                   "moves_per_s": round(got[0], 1), "freeze": round(got[1]), "tail": round(got[2])})
        rows.append(row)
    return rows, swipes, {"marker": (bx, by, bw, bh), "half_trip": half, "steps_seen": len(want), "lost": lost}


COLUMNS = ["doc", "run", "n", "step", "arrive", "settle", "unfinished", "changed", "bytes", "wire", "transmits"]


def write(rundir, rows, swipes):
    with open(rundir / "glass.tsv", "w") as f:
        f.write("\t".join(COLUMNS) + "\n")
        for row in rows:
            f.write("\t".join(str(row.get(c, "")) for c in COLUMNS) + "\n")
    with open(rundir / "swipes.tsv", "w") as f:
        head = ["doc", "swipe", "events", "ms", "moves_per_s", "freeze", "tail"]
        f.write("\t".join(head) + "\n")
        for s in swipes:
            f.write("\t".join(str(s[c]) for c in head) + "\n")


def summary(rows, swipes, info):
    print("marker at %d,%d (%d x %d px); %d marker steps matched, %d of swipes not told apart; half the round trip %.0f ms"
          % (info["marker"] + (info["steps_seen"], info["lost"], info["half_trip"])))
    print("%-8s %-11s %3s  %-17s %-17s %-17s %9s" % ("doc", "step", "n", "arrive ms", "settle ms", "unfinished ms", "bytes"))
    kinds = []
    for row in rows:
        key = (row["doc"], row["step"])
        if key not in kinds:
            kinds.append(key)
    for doc, kind in kinds:
        mine = [r for r in rows if (r["doc"], r["step"]) == (doc, kind)]
        cell = lambda c: (lambda v: "%d (most %d)" % (statistics.median(v), max(v)) if v else "-")(
            [r[c] for r in mine if r[c] != ""])
        print("%-8s %-11s %3d  %-17s %-17s %-17s %9d" % (doc, kind, len(mine), cell("arrive"), cell("settle"),
                                                       cell("unfinished"), statistics.median(r["bytes"] for r in mine)))
    for s in swipes:
        print("%-8s swipe %d: %d events in %d ms, the page moved %.1f times a second, longest freeze %d ms, "
              "still moving %d ms after the last" % (s["doc"], s["swipe"], s["events"], s["ms"], s["moves_per_s"],
                                                      s["freeze"], s["tail"]))


def main():
    if len(sys.argv) != 3:
        sys.exit(__doc__)
    recording, rundir = Path(sys.argv[1]), Path(sys.argv[2])
    try:
        rows, swipes, info = read(recording, rundir)
    except Refused as why:
        sys.exit("glass.py: %s" % why)
    write(rundir, rows, swipes)
    summary(rows, swipes, info)
    print("written: %s, %s" % (rundir / "glass.tsv", rundir / "swipes.tsv"))


if __name__ == "__main__":
    main()

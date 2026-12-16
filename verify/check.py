#!/usr/bin/env python3
"""The checks of verify.sh that read files: each prints one line of evidence
and exits 0 (holds), 1 (does not hold) or 2 (could not be checked).

  check.py moved FIRST.vt MID.vt BYTES STEPS
                                           the keys scrolled the screen
  check.py bytes LOG BYTES REC STEPS       every image upload is a new `show`
  check.py capture LOG LIVE.vt REPLAY.vt [FIRST.vt]
                                           the replayed recording draws what stet drew
  check.py budget REC COLS ROWS CELL_W CELL_H [LOG]
                                           no piece is over the image budget
                                           (STET_BUDGET_ONE and STET_BUDGET_ALL, as stet reads them)
  check.py noclear REC...                  no recording clears the whole screen
  check.py cost REC STEPS                  bytes and uploads of a run, as JSON
  check.py summary OUT                     writes OUT/summary.md
  check.py perf MOV FPS CAT_CROP STET_CROP [BYTES]
                                           key-to-settled times from a screen recording (perf.sh)
  check.py times BYTES [STEPS]             what making and sending the images took, per step
"""
import json
import os
import re
import statistics
import sys
import unicodedata

GUTTERS = 3
# the most columns of a page (`MAX_PAGE_COLS` in `src/page.rs`)
MAX_PAGE_COLS = 297


def budget(name, default):
    """The budget stet takes from the environment variable `name`, by stet's
    own rule (`Budgets::from_vars` in `src/page.rs`): whole bytes above 0,
    or else the default. verify.sh gives stet the values it runs with itself."""
    v = os.environ.get(name, "").strip()
    return int(v) if re.fullmatch(r"\+?[0-9]+", v) and 0 < int(v) < 1 << 64 else default


# the most RGBA bytes of one image, and of all the live ones
BUDGET_ONE = budget("STET_BUDGET_ONE", 9_000_000)
BUDGET_ALL = budget("STET_BUDGET_ALL", 64 << 20)
PLACEHOLDER = "\U0010EEEE"
KITTY = re.compile(rb"\x1b_G([^;\x1b]*)[;\x1b]")


def die(code, text):
    print(text)
    sys.exit(code)


def read(path, mode="rb"):
    try:
        with open(path, mode) as f:
            return f.read()
    except OSError as e:
        die(2, "cannot read %s: %s" % (path, e))


def keys(header):
    """A kitty graphics header, `a=T,i=7,…`, as a dict."""
    return dict(p.split(b"=", 1) for p in header.split(b",") if b"=" in p)


def transmits(data):
    """The headers of the image uploads in `data`: a=T (send and show) or a=t (send)."""
    found = []
    for m in KITTY.finditer(data):
        k = keys(m.group(1))
        if k.get(b"a") in (b"T", b"t"):
            found.append(k)
    return found


def log_events(path):
    return [line.split(" ", 1) + [""] for line in read(path, "r").splitlines() if line]


FRAME = re.compile(r"frame (\d+) bytes (\d+) transmits (\d+) ms (\d+)(?: write (\d+) made (\d+) again (\d+))?")
PIECE = re.compile(r"piece (\S+) (\d+) bytes (\d+) sent (\d+) decode (\d+) pad (\d+) encode (\d+) "
                   r"zlib (\d+) base64 (\d+) again ([01])")
TOTAL = re.compile(r"total frames (\d+) made (\d+) sent (\d+) unsent (\d+) again (\d+) decode (\d+) "
                   r"pad (\d+) encode (\d+) zlib (\d+) base64 (\d+) write (\d+)")
# a piece's steps, in µs
STEPS = ("decode", "pad", "encode", "zlib", "base64")


def read_bytes(path):
    """STET_BYTES as (frames, pieces, total).

    A frame is a dict: n, bytes, transmits, ms, and write, made and again
    (None in a file from before stet measured its images). A piece is a dict:
    name, id, bytes, sent, the STEPS in µs, again, and frame, the number of the
    frame whose line comes after it (None for pieces after the last frame, as a
    killed stet leaves them). total is a dict, or None when stet was killed."""
    frs, pieces, total, waiting = [], [], None, []
    for line in read(path, "r").splitlines():
        if total is not None:
            die(1, "a line after the total in %s: %r" % (path, line))
        m = FRAME.fullmatch(line)
        if m:
            g = [None if x is None else int(x) for x in m.groups()]
            f = dict(zip(("n", "bytes", "transmits", "ms", "write", "made", "again"), g))
            frs.append(f)
            for p in waiting:
                p["frame"] = f["n"]
            waiting = []
            continue
        m = PIECE.fullmatch(line)
        if m:
            g = m.groups()
            p = {"name": g[0], "id": int(g[1]), "bytes": int(g[2]), "sent": int(g[3]), "frame": None}
            p.update(zip(STEPS, (int(x) for x in g[4:9])))
            p["again"] = int(g[9])
            pieces.append(p)
            waiting.append(p)
            continue
        m = TOTAL.fullmatch(line)
        if m:
            total = dict(zip(("frames", "made", "sent", "unsent", "again") + STEPS + ("write",),
                             (int(x) for x in m.groups())))
            continue
        # when an input was taken and when a frame was written: verify/phone.sh reads these
        if line.startswith(("input ", "at ")):
            continue
        die(1, "not a frame, piece or total line in %s: %r" % (path, line))
    return frs, pieces, total


def frames(path):
    """STET_BYTES: (n, bytes, transmits, ms) per frame."""
    return [(f["n"], f["bytes"], f["transmits"], f["ms"]) for f in read_bytes(path)[0]]


def check_pieces(frs, pieces, total):
    """The piece lines agree with the frame lines and the total. Returns a
    dict from (name, id) to the piece, for the log's `show` lines."""
    by_frame = {}
    for p in pieces:
        by_frame.setdefault(p["frame"], []).append(p)
    seen = set()
    for p in pieces:
        if p["again"] and p["name"] not in seen:
            die(1, "piece %s says again 1, and no piece line before it names it" % p["name"])
        seen.add(p["name"])
    for f in frs:
        if f["made"] is None:
            continue
        mine = by_frame.get(f["n"], [])
        if (f["made"], f["again"]) != (len(mine), sum(p["again"] for p in mine)):
            die(1, "frame %d says made %d again %d, the piece lines before it say %d and %d"
                % (f["n"], f["made"], f["again"], len(mine), sum(p["again"] for p in mine)))
    if total is not None:
        sums = {"frames": len(frs), "made": len(pieces), "sent": sum(f["transmits"] for f in frs),
                "again": sum(p["again"] for p in pieces), "write": sum(f["write"] or 0 for f in frs)}
        sums.update((k, sum(p[k] for p in pieces)) for k in STEPS)
        wrong = ["%s %d, the lines %d" % (k, total[k], v) for k, v in sums.items() if total[k] != v]
        if wrong:
            die(1, "the total does not add up: " + ", ".join(wrong))
    return {(p["name"], p["id"]): p for p in pieces}


def steps(path):
    """The steps file of a run: (name, frames so far, recorded bytes so far) after each step."""
    out = []
    for line in read(path, "r").splitlines():
        name, n, size = line.split()
        out.append((name, int(n), int(size)))
    return out


# ------------------------------------------------------------------ bytes

def check_bytes(log, bytes_file, rec, steps_file):
    frs, pieces, total = read_bytes(bytes_file)
    fr = [(f["n"], f["bytes"], f["transmits"], f["ms"]) for f in frs]
    made = check_pieces(frs, pieces, total)
    # since the last cell size: a new cell makes every piece anew, not again
    ever_here = set()
    data = read(rec)
    st = steps(steps_file)
    if not fr:
        die(1, "%s has no frame line" % bytes_file)
    # stet may draw a frame more between the last step's note and its death,
     # so the frames must reach the last step, not end there
    if not st or not 0 < st[-1][1] <= len(fr):
        die(1, "%s has %d frames, the last step saw %s"
            % (bytes_file, len(fr), st[-1][1] if st else "none (no step was noted)"))
    total = sum(f[1] for f in fr)
    if len(data) < total:
        die(1, "the recording has %d bytes, the frames count %d" % (len(data), total))
    # Past the last counted frame there may be a frame cut off when stet was
    # killed. An upload there was checked against nothing.
    if transmits(data[total:]):
        die(1, "the %d bytes after the last counted frame hold an image upload" % (len(data) - total))
    events = log_events(log)
    if any(e[0] == "panic" for e in events):
        die(1, "stet panicked: %s" % " ".join(next(e for e in events if e[0] == "panic")[:2]))
    live, ever, at, off = {}, set(), 0, 0
    uploads = upload_frames = again = deletes = 0
    for n, size, count, _ms in fr:
        sent = [int(k.get(b"i", b"0")) for k in transmits(data[off:off + size]) if k.get(b"a") == b"T"]
        off += size
        if len(sent) != count:
            die(1, "frame %d logs %d transmits, its bytes hold %d" % (n, count, len(sent)))
        if not count:
            continue
        upload_frames += 1
        shown = []
        while len(shown) < count:
            if at == len(events):
                die(1, "frame %d sends %d images, the log has only %d more `show` lines"
                    % (n, count, len(shown)))
            kind, rest = events[at][0], events[at][1]
            at += 1
            if kind == "delete":
                deletes += 1
                live.pop(rest.split()[0], None)
            elif kind == "cell":
                ever_here = set()
            elif kind == "show":
                name, kitty = rest.split()
                if name in live:
                    die(1, "frame %d sends %s again while it is still shown" % (n, name))
                if pieces:
                    p = made.get((name, int(kitty)))
                    if p is None or p["frame"] is None or p["frame"] > n:
                        die(1, "frame %d sends %s %s, and no piece line at or before it made it"
                            % (n, name, kitty))
                    if name in ever_here and not p["again"]:
                        die(1, "frame %d sends %s again, and its piece line says again 0" % (n, name))
                again += name in ever
                ever.add(name)
                ever_here.add(name)
                live[name] = int(kitty)
                shown.append(int(kitty))
        if sorted(shown) != sorted(sent):
            die(1, "frame %d sends images %s, the log shows %s" % (n, sent, shown))
        uploads += count
    late = [e for e in events[at:] if e[0] == "show"]
    if late:
        die(1, "%d `show` lines belong to no frame" % len(late))
    if not uploads:
        die(1, "%d frames and not one image upload" % len(fr))
    text = "%d frames, %d uploads in %d frames, each a `show` of an image not on screen; " \
           "%d frames upload nothing; %d deletes, %d sent again after one" \
           % (len(fr), uploads, upload_frames, len(fr) - upload_frames, deletes, again)
    if pieces:
        text += "; %d piece lines, %d made again, each upload made by one" \
                % (len(pieces), sum(p["again"] for p in pieces))
    print(text + "; " + step_text(fr, st))


def step_text(fr, st):
    parts, before = [], 0
    by = {}
    for name, n, _size in st:
        mine = fr[before:n]
        before = n
        by.setdefault(name, []).append((sum(f[1] for f in mine), sum(f[2] for f in mine)))
    for name, runs in by.items():
        parts.append("%s×%d: %d bytes in all, largest %d, %d uploads"
                     % (name, len(runs), sum(r[0] for r in runs), max(r[0] for r in runs), sum(r[1] for r in runs)))
    return "; ".join(parts)


# ------------------------------------------------------------------ capture

def placeholder_rows(vt):
    """`rex capture --format=vt` as, per row, the placeholder cells: (column, colour as a number)."""
    text = vt.decode("utf-8", "replace")
    rows = []
    fg = None
    for line in re.split(r"\r?\n", text):
        cells, col, i = [], 0, 0
        while i < len(line):
            ch = line[i]
            if ch == "\x1b" and i + 1 < len(line) and line[i + 1] == "[":
                m = re.compile(r"\x1b\[([0-9;:?]*)([@-~])").match(line, i)
                if not m:
                    i += 1
                    continue
                i = m.end()
                if m.group(2) == "C":
                    col += int(m.group(1) or 1)
                elif m.group(2) == "m":
                    p = [int(x) if x else 0 for x in re.split("[;:]", m.group(1))] if m.group(1) else [0]
                    j = 0
                    while j < len(p):
                        if p[j] == 0 or p[j] == 39:
                            fg = None
                        elif p[j] == 38 and j + 4 < len(p) and p[j + 1] == 2:
                            fg = p[j + 2] << 16 | p[j + 3] << 8 | p[j + 4]
                            j += 4
                        elif p[j] in (38, 48, 58) and j + 2 < len(p) and p[j + 1] == 5:
                            fg = None if p[j] == 38 else fg
                            j += 2
                        elif p[j] in (48, 58) and j + 4 < len(p) and p[j + 1] == 2:
                            j += 4
                        elif 30 <= p[j] <= 37 or 90 <= p[j] <= 97:
                            fg = None
                        j += 1
                continue
            i += 1
            if ch == "\r" or unicodedata.combining(ch) or unicodedata.category(ch) in ("Mn", "Me", "Cf"):
                continue
            if ch == PLACEHOLDER:
                cells.append((col, fg))
            col += 1
        rows.append(tuple(cells))
    while rows and not rows[-1]:
        rows.pop()
    return rows


def image_rows(rows):
    return [n for n, cells in enumerate(rows) if cells]


def check_capture(log, live_vt, replay_vt, first_vt=None):
    live, replay = placeholder_rows(read(live_vt)), placeholder_rows(read(replay_vt))
    if not image_rows(live):
        die(1, "stet's own screen has no placeholder cells")
    if replay != live:
        for n in range(max(len(live), len(replay))):
            a = live[n] if n < len(live) else ()
            b = replay[n] if n < len(replay) else ()
            if a != b:
                die(1, "row %d differs: stet drew %d placeholder cells (%s), the replay has %d (%s)"
                    % (n + 1, len(a), sorted({"%06x" % (c or 0) for _, c in a}),
                       len(b), sorted({"%06x" % (c or 0) for _, c in b})))
    shown = {}
    for e in log_events(log):
        if e[0] == "show":
            shown[e[1].split()[0]] = int(e[1].split()[1])
        elif e[0] == "delete":
            shown.pop(e[1].split()[0], None)
    ids = {kitty & 0xFFFFFF: name for name, kitty in shown.items()}
    seen = {c for cells in replay for _, c in cells}
    strangers = sorted("%06x" % (c or 0) for c in seen if c not in ids)
    if strangers:
        die(1, "placeholder cells carry ids no live `show` line has: %s" % strangers)
    rows_with = image_rows(replay)
    text = "replay fidelity: `cat scroll.rec` in a fresh block gives the placeholder cells of stet's own pane, " \
           "cell for cell: %d rows of them (rows %d-%d), %d images; live ids: each id (low 24 bits, in the cell " \
           "colour) is from a `show` line with no later `delete`; %d rows have none. Not checked here: that the " \
           "cells are where the document says they belong" \
           % (len(rows_with), rows_with[0] + 1, rows_with[-1] + 1, len(seen),
              max(len(replay), rows_with[-1] + 1) - len(rows_with))
    if first_vt:
        first = placeholder_rows(read(first_vt))
        if first != live:
            die(1, "after gg the placeholder cells are not those of the first screen (%d rows then, %d now)"
                % (len(image_rows(first)), len(image_rows(live))))
        text += "; after gg the cells are again those of the first screen"
    print(text)


def check_moved(first_vt, mid_vt, bytes_file, steps_file):
    first, mid = placeholder_rows(read(first_vt)), placeholder_rows(read(mid_vt))
    if not image_rows(first):
        die(1, "the first screen has no placeholder cells")
    if first == mid:
        die(1, "after j×10 and C-d×3 the placeholder cells are those of the first screen")
    fr, st = frames(bytes_file), steps(steps_file)
    after = sum(f[2] for f in fr[st[0][1]:])
    if not after:
        die(1, "no image was uploaded after the first screen")
    ids = lambda rows: {c for cells in rows for _, c in cells}
    print("the screen moved: after j×10 and C-d×3 it shows %d images, %d of them not on the first screen, "
          "and %d images were uploaded after the first screen"
          % (len(ids(mid)), len(ids(mid) - ids(first)), after))


def check_noclear(recs):
    if not recs:
        die(2, "no recording to read")
    for rec in recs:
        data = read(rec)
        if not data:
            die(1, "%s is empty" % rec)
        at = data.find(b"\x1b[2J")
        if at >= 0:
            die(1, "%s clears the whole screen (ESC[2J) at byte %d of %d" % (os.path.basename(rec), at, len(data)))
    print("no ESC[2J in %d stet recordings (%s), %s bytes in all"
          % (len(recs), ", ".join(os.path.basename(r) for r in recs),
             "{:,}".format(sum(os.path.getsize(r) for r in recs))))


# ------------------------------------------------------------------ budget

def check_budget(rec, cols, rows, cell_w, cell_h, log=None):
    sent = [k for k in transmits(read(rec)) if k.get(b"a") == b"T"]
    later, peak = set(), 0
    if log:
        events = log_events(log)
        # a block taller than one piece shows as KEY-0, KEY-1, …
        later = {e[1].split()[0] for e in events if e[0] == "show" and not e[1].split()[0].endswith("-0")}
        if not later:
            die(1, "no block was split into pieces, so the budget was not put to the test")
        # the decoded bytes of the images the terminal holds, show by show
        size = {k.get(b"i", b"0").decode(): int(k.get(b"s", b"0")) * int(k.get(b"v", b"0")) * 4 for k in sent}
        live = {}
        for kind, rest in (e[:2] for e in events):
            if kind == "show":
                live[rest.split()[1]] = size.get(rest.split()[1], 0)
                peak = max(peak, sum(live.values()))
            elif kind == "delete":
                live.pop(rest.split()[1], None)
    if not sent:
        die(1, "the recording holds no image")
    w = min(cols - GUTTERS, MAX_PAGE_COLS) * cell_w
    split_h = min(rows * cell_h, BUDGET_ONE // (4 * w))
    split_h -= split_h % cell_h
    worst = (0, 0)
    for k in sent:
        s, v = int(k.get(b"s", b"0")), int(k.get(b"v", b"0"))
        if k.get(b"f") != b"32" or k.get(b"o") != b"z":
            die(1, "an image is not sent as zlib RGBA: %r" % k)
        if s * v * 4 > BUDGET_ONE:
            die(1, "a piece of %d×%d px is %d decoded bytes, over %d" % (s, v, s * v * 4, BUDGET_ONE))
        if s != w or v > split_h or v % cell_h:
            die(1, "a piece is %d×%d px; the page is %d px wide and a piece at most %d px tall, in whole cells of %d"
                % (s, v, w, split_h, cell_h))
        worst = max(worst, (s * v * 4, v))
    print("%d pieces, all %d px wide; split_h %d px (%d cells), so at most %d×%d×4 = %d bytes ≤ %d; "
          "the largest sent is %d px tall, %d bytes%s"
          % (len(sent), w, split_h, split_h // cell_h, split_h, w, split_h * w * 4, BUDGET_ONE,
             worst[1], worst[0],
             "; %d of the pieces are second or later pieces of a split block; "
             "at most %d bytes were live at once, the budget for all being %d (images within a screen "
             "of the pane are kept even over it)" % (len(later), peak, BUDGET_ALL) if log else ""))


# ------------------------------------------------------------------ cost

def cost(rec, steps_file):
    data = read(rec)
    st = steps(steps_file)
    sent = transmits(data)
    sizes, before = {}, 0
    for name, _n, size in st:
        sizes.setdefault(name, []).append(size - before)
        before = size
    uploads_by, before = {}, 0
    for name, _n, size in st:
        uploads_by[name] = uploads_by.get(name, 0) + len(transmits(data[before:size]))
        before = size
    how = {}
    for k in sent:
        name = (k.get(b"t", b"d") + b"/" + k.get(b"f", b"32") + (b"/z" if k.get(b"o") == b"z" else b"")).decode()
        how[name] = how.get(name, 0) + 1
    print(json.dumps({
        "bytes": len(data),
        "uploads": len(sent),
        "transport": how,
        "steps": {name: {"n": len(v), "total": sum(v), "largest": max(v), "each": v,
                         "uploads": uploads_by[name]} for name, v in sizes.items()},
    }))


# ------------------------------------------------------------------ summary

def summary(out):
    import glob
    runs = {who: [json.loads(read(p, "r")) for p in sorted(glob.glob(os.path.join(out, "cost.%s.*.json" % who)))]
            for who in ("rust", "ts")}
    results = [line.split("\t") for line in read(os.path.join(out, "results.tsv"), "r").splitlines() if line]
    lines = ["# stet verification", ""]
    lines += ["| | Step | Evidence |", "|---|---|---|"]
    lines += ["| %s | %s | %s |" % (s, n, t.replace("|", "\\|")) for s, n, t in results]
    skips = [(n, t) for s, n, t in results if s == "SKIP"]
    lines += ["", "## Skipped", ""]
    lines += ["- **%s**: %s" % (n, t) for n, t in skips] or ["Nothing was skipped."]
    # The baseline (cost.ts.*) is there only when STET_BASELINE_CMD named one:
    # without it the table has stet's one column.
    whos = [("rust", "stet")] + ([("ts", "the baseline")] if runs["ts"] else [])
    lines += ["", "## Cost: stet and the baseline (`STET_BASELINE_CMD`)" if runs["ts"] else "## Cost: stet", ""]
    meta_path = os.path.join(out, "cost.meta.json")
    if not runs["rust"] or not os.path.exists(meta_path):
        lines += ["Not measured in this run: see the steps above."]
    else:
        meta = json.loads(read(meta_path, "r"))
        cells = lambda texts: "".join(" %s |" % t for t in texts)

        def spread(values, form):
            values = sorted(values)
            return " / ".join(form(v) for v in (values[0], statistics.median(values), values[-1]))

        def row(name, f, form):
            def one(who):
                try:
                    return spread([f(x) for x in runs[who]], form)
                except (KeyError, TypeError):
                    return "not measured"
            return "| %s |" % name + cells(one(who) for who, _ in whos)

        whole = lambda v: "{:,}".format(int(round(v)))
        hundredths = lambda v: "%.2f" % v
        step = lambda name, key: (lambda x: x["rec"]["steps"][name][key])
        shown = all(x["shown"] for who in runs for x in runs[who])
        lines += [meta["where"], "",
                  "Each cell is least / median / most of the runs (%s)."
                  % ", ".join("%d of %s" % (len(runs[who]), name) for who, name in whos), "",
                  "| |" + cells("stet" if who == "rust" else "baseline" for who, _ in whos),
                  "|---|" + "---|" * len(whos),
                  row("bytes for the first screen", step("first", "total"), whole),
                  row("bytes for `j` ×10, all ten together", step("j", "total"), whole),
                  row("largest single `j` step", step("j", "largest"), whole),
                  row("bytes for `C-d` ×3, all three together", step("C-d", "total"), whole),
                  row("largest single `C-d` step", step("C-d", "largest"), whole),
                  row("bytes during `gg`", step("gg", "total"), whole),
                  row("bytes, whole run", lambda x: x["rec"]["bytes"], whole),
                  row("uploads, whole run", lambda x: x["rec"]["uploads"], whole),
                  row("uploads during `gg`", step("gg", "uploads"), whole),
                  row("stet CPU s, start to end", lambda x: x["stet_cpu"], hundredths),
                  row("stet CPU s, the scroll alone", lambda x: x["stet_cpu_scroll"], hundredths),
                  row("Rex.app CPU s", lambda x: x["app_cpu"], hundredths) if shown
                  else "| Rex.app CPU s |" + cells("not measured: no client drew the pane" for _ in whos),
                  row("rex server CPU s", lambda x: x["server_cpu"], hundredths),
                  row("peak RSS MB (stet and its children)", lambda x: x["peak_rss_kb"] / 1024, whole),
                  ""]
        for who, name in whos:
            lines.append("How %s sent its images, run by run (`d` in the stream, `f` as a file the server reads; "
                         "pixel format; `z` zlib): %s." % (name, "; ".join(
                             ", ".join("%d %s" % (n, how) for how, n in sorted(x["rec"]["transport"].items())) or "none"
                             for x in runs[who])))
        lines += ["", meta["notes"]]
    with open(os.path.join(out, "summary.md"), "w") as f:
        f.write("\n".join(lines) + "\n")
    print("wrote %s" % os.path.join(out, "summary.md"))


# ------------------------------------------------------------------ perf

def changes(mov, crop, fps):
    """Per frame of the crop (w:h:x:y) of the recording: did it differ from the frame before?"""
    import subprocess
    w, h = 160, 90
    raw = subprocess.run(["ffmpeg", "-v", "error", "-i", mov, "-vf",
                          "fps=%s,crop=%s,scale=%d:%d,format=gray" % (fps, crop, w, h),
                          "-f", "rawvideo", "-"], stdout=subprocess.PIPE).stdout
    n = len(raw) // (w * h)
    out, before = [], None
    for i in range(n):
        frame = raw[i * w * h:(i + 1) * w * h]
        # a changed pixel differs by more than the codec's noise
        out.append(before is not None and sum(1 for a, b in zip(frame, before) if abs(a - b) > 24) >= 2)
        before = frame
    return out


def perf(mov, fps, cat_crop, stet_crop, bytes_file=None):
    fps = float(fps)
    cat, stet = changes(mov, cat_crop, fps), changes(mov, stet_crop, fps)
    if not cat:
        die(2, "ffmpeg read no frames from %s" % mov)
    # a key lands where the cat pane changes after at least 0.3 s of stillness
    quiet, lands, last = int(0.3 * fps), [], -10 ** 9
    for i, c in enumerate(cat):
        if c:
            if i - last > quiet:
                lands.append(i)
            last = i
    times = []
    for n, at in enumerate(lands):
        end = lands[n + 1] if n + 1 < len(lands) else len(stet)
        moved = [i for i in range(max(0, at - 2), end) if stet[i]]
        if moved:
            times.append((moved[-1] - at + 1) * 1000.0 / fps)
    if not times:
        die(2, "%d keys seen in the cat pane, none moved the stet pane" % len(lands))
    times.sort()
    text = "key to settled, from the frame the cat pane echoes the key to the last frame the stet pane " \
           "changes: median %.0f ms, p90 %.0f ms over %d keys (one frame is %.1f ms)" \
           % (statistics.median(times), times[min(len(times) - 1, int(0.9 * len(times)))], len(times), 1000 / fps)
    if bytes_file:
        ms = [f[3] for f in frames(bytes_file)]
        if ms:
            text += "; stet's own frame time (STET_BYTES ms): median %d ms, max %d ms over %d frames" \
                    % (statistics.median(ms), max(ms), len(ms))
    print(text)


# ------------------------------------------------------------------ times

def spread(values):
    """median and p90 of µs values, in ms."""
    v = sorted(values)
    return "median %.2f p90 %.2f" % (statistics.median(v) / 1000, v[min(len(v) - 1, int(0.9 * len(v)))] / 1000)


def times(bytes_file, steps_file=None):
    frs, pieces, total = read_bytes(bytes_file)
    if not pieces:
        die(2, "%s has no piece lines: written by a stet that did not measure its images, "
               "or one that made none" % bytes_file)
    rest = [p["encode"] - p["zlib"] - p["base64"] for p in pieces]
    write = [f["write"] for f in frs if f["write"] is not None]
    parts = [("decode", [p["decode"] for p in pieces]), ("pad", [p["pad"] for p in pieces]),
             ("zlib", [p["zlib"] for p in pieces]), ("base64", [p["base64"] for p in pieces]),
             ("rest of encode", rest)]
    whole = sum(sum(v) for _, v in parts) + sum(write)
    lines = ["%d images made, %d sent, %s unsent, %d made again"
             % (len(pieces), sum(f["transmits"] for f in frs),
                total["unsent"] if total else "? (no total: stet was not quit)",
                sum(p["again"] for p in pieces))]
    lines.append("per image, ms: " + "; ".join("%s %s" % (k, spread(v)) for k, v in parts)
                 + "; encode in all %s" % spread([p["encode"] for p in pieces]))
    lines.append("decoded %s MB, sent %s MB"
                 % (round(sum(p["bytes"] for p in pieces) / 1e6, 1), round(sum(p["sent"] for p in pieces) / 1e6, 1)))
    shares = parts + [("writing", write)]
    lines.append("share of %.0f ms: " % (whole / 1000)
                 + ", ".join("%s %.0f%%" % (k, 100 * sum(v) / whole if whole else 0) for k, v in shares))
    if write:
        lines.append("per frame, writing: %s over %d frames" % (spread(write), len(write)))
        steps_of = {}
        for p in pieces:
            steps_of[p["frame"]] = steps_of.get(p["frame"], 0) + p["decode"] + p["pad"] + p["encode"]
        # ms is whole milliseconds, so this is good to about 1 ms
        loose = [f["ms"] * 1000 - steps_of.get(f["n"], 0) - f["write"] for f in frs if f["write"] is not None]
        lines.append("per frame, time no step accounts for (±1 ms): %s, most %.1f"
                     % (spread(loose), max(loose) / 1000))
    if steps_file:
        st = steps(steps_file)
        before = 0
        for name, n, _size in st:
            mine = frs[before:n]
            nums = {f["n"] for f in mine}
            before = n
            sent = sum(p["sent"] for p in pieces if p["frame"] in nums)
            lines.append("step %s: %d frames, %d bytes written, %d uploads, %d bytes of images made"
                         % (name, len(mine), sum(f["bytes"] for f in mine), sum(f["transmits"] for f in mine), sent))
    print("\n".join(lines))


def main(argv):
    if len(argv) < 2:
        die(2, __doc__)
    cmd, a = argv[1], argv[2:]
    if cmd == "bytes" and len(a) == 4:
        check_bytes(*a)
    elif cmd == "moved" and len(a) == 4:
        check_moved(*a)
    elif cmd == "noclear":
        check_noclear(a)
    elif cmd == "capture" and len(a) in (3, 4):
        check_capture(*a)
    elif cmd == "budget" and len(a) in (5, 6):
        check_budget(a[0], *(int(x) for x in a[1:5]), *a[5:])
    elif cmd == "cost" and len(a) == 2:
        cost(*a)
    elif cmd == "summary" and len(a) == 1:
        summary(a[0])
    elif cmd == "perf" and len(a) in (4, 5):
        perf(*a)
    elif cmd == "times" and len(a) in (1, 2):
        times(*a)
    else:
        die(2, __doc__)


if __name__ == "__main__":
    main(sys.argv)

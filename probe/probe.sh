#!/usr/bin/env bash
# Probe Rex's kitty-graphics limits. Run from inside a Rex pane on the Mac, with
# the Rex window visible (drawn / not drawn is read from `screencapture -x`).
#
#   probe.sh [single] [store] [capture] [resize]      (default: all four)
#   probe.sh wire     extra: noise images, to tell a cap on bytes sent from one on decoded bytes
#   probe.sh crop file sync   cropped placements, a PNG by path (t=f, t=t), DEC 2026 (named only)
#
# It opens its own pane beside $REX_BLOCK, runs a small server in it that sends
# the images and reads the kitty replies from the pane's tty, and closes the
# pane (and the detached block of the resize probe) when done.
# Results: $PROBE_WORK/results.json and a log on stdout. Screenshots stay in
# $PROBE_WORK (default: $TMPDIR/stet-probe).
#
# Every image is solid-colour RGBA sent a=T,U=1,f=32,o=z,t=d in 4096-byte
# chunks, followed by U+10EEEE placeholder cells.
#
# The named probes, judged by colour (an image half magenta, half green):
#   crop  sends with a=t, then places it cropped to the green half, virtually (a=p,U=1 with
#         x,y,w,h and placeholder cells) and directly (a=p,...,C=1 at the cursor); then the
#         same p= is placed again on the magenta half. CROP_VIRTUAL, CROP_DIRECT, CROP_MOVE
#         (virtual) and CROP_MOVE_DIRECT.
#   file  a solid green PNG written here, sent by its path: t=f (FILE_T_F) and a copy as a
#         temporary file, t=t (FILE_T_T).
#   sync  DECRQM for mode 2026 (SYNC_REPLY), and an image whose cells are drawn row by row,
#         screenshotted partway, without and then inside CSI ? 2026 h ... l (SYNC_SHOT).
# Each key is yes, or no with the reason. probe.py png OUT writes the file probe's PNG.
set -euo pipefail
: "${REX_BLOCK:?run this inside a Rex pane}"
WORK="${PROBE_WORK:-${TMPDIR:-/tmp}/stet-probe}"
mkdir -p "$WORK"
PY="$WORK/probe.py"
cat > "$PY" <<'PYEOF'
import base64, json, os, re, select, struct, subprocess, sys, termios, time, tty, zlib

WORK = sys.argv[2]
DIACRITICS = [chr(c) for c in (
    0x305, 0x30D, 0x30E, 0x310, 0x312, 0x33D, 0x33E, 0x33F, 0x346, 0x34A, 0x34B,
    0x34C, 0x350, 0x351, 0x352, 0x357, 0x35B, 0x363, 0x364, 0x365, 0x366, 0x367,
    0x368, 0x369, 0x36A, 0x36B, 0x36C, 0x36D, 0x36E, 0x36F, 0x483, 0x484, 0x485,
    0x486, 0x487, 0x592, 0x593, 0x594, 0x595, 0x597)]
PLACEHOLDER = chr(0x10EEEE)
REPLY = re.compile(rb"\x1b_G([^;\x1b]*);([^\x1b]*)\x1b\\")
GREEN_RGB = [0, 220, 0]

# ---------------------------------------------------------------- pane side
OR_C0 = bytes(x | 0xC0 for x in range(256))

def halves(w, h):
    """RGBA, the top half magenta and the bottom half green: a crop is judged by its colour."""
    top = h // 2
    return bytes([255, 0, 255, 255]) * (w * top) + bytes([0, 220, 0, 255]) * (w * (h - top))

def png(w, h, rgb):
    """A minimal solid-colour RGB PNG, for the file probe."""
    def chunk(t, d):
        return struct.pack(">I", len(d)) + t + d + struct.pack(">I", zlib.crc32(t + d) & 0xffffffff)
    raw = (b"\x00" + bytes(rgb) * w) * h
    return (b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", w, h, 8, 2, 0, 0, 0))
            + chunk(b"IDAT", zlib.compress(raw)) + chunk(b"IEND", b""))

def transmit(i, w, h, rgb, cols, rows, noise=False, z=True, action="a=T,U=1", raw=None):
    if raw is not None:
        pass
    elif noise:                 # magenta noise that does not compress away: r,b random in 192..255
        raw = bytearray(os.urandom(w * h * 4))
        raw[0::4] = raw[0::4].translate(OR_C0)
        raw[1::4] = bytes(w * h)
        raw[2::4] = raw[2::4].translate(OR_C0)
        raw[3::4] = b"\xff" * (w * h)
        raw = bytes(raw)
    else:
        raw = bytes(rgb + [255]) * (w * h)
    b64 = base64.b64encode(zlib.compress(raw, 1) if z else raw)
    del raw
    chunks = [b64[k:k + 4096] for k in range(0, len(b64), 4096)]
    out = []
    for n, ch in enumerate(chunks):
        more = 0 if n == len(chunks) - 1 else 1
        if n == 0:
            head = "%s,f=32,%st=d,i=%d,s=%d,v=%d,c=%d,r=%d,m=%d" % (action, "o=z," if z else "", i, w, h, cols, rows, more)
        else:
            head = "m=%d" % more
        out.append(b"\x1b_G" + head.encode() + b";" + ch + b"\x1b\\")
    return b"".join(out)

def cells(i, col, row, cols, rows, p=0, only=None):
    """Placeholder cells; p names the placement by the underline colour, only draws one row."""
    out = []
    under = "\x1b[58;2;%d;%d;%dm" % ((p >> 16) & 255, (p >> 8) & 255, p & 255) if p else ""
    for r in (range(rows) if only is None else [only]):
        line = "".join(PLACEHOLDER + DIACRITICS[r] + DIACRITICS[c] for c in range(cols))
        out.append("\x1b[%d;%dH\x1b[38;2;%d;%d;%dm%s%s\x1b[39;59m" % (
            row + r + 1, col + 1, (i >> 16) & 255, (i >> 8) & 255, i & 255, under, line))
    return "".join(out).encode()

def rect(c):
    return ",".join("%s=%d" % (k, c[k]) for k in ("x", "y", "w", "h") if k in c)

def server():
    fd = os.open("/dev/tty", os.O_RDWR)
    old = termios.tcgetattr(fd)
    tty.setraw(fd)
    def w(b):
        while b:
            b = b[os.write(fd, b):]
    def replies(want, timeout):
        buf, got, end = b"", [], time.time() + timeout
        while time.time() < end:
            if select.select([fd], [], [], 0.05)[0]:
                buf += os.read(fd, 65536)
                got = [(a.decode(), b.decode()) for a, b in REPLY.findall(buf)]
                if want and any(("i=%d" % want) in a.split(",") for a, _ in got):
                    break
            elif not want and got:
                break
        return got, buf
    try:
        w(b"\x1b[?25l\x1b[H")
        open(WORK + "/ready", "w").write("1")
        seq = 0
        while True:
            p = WORK + "/cmd.%d.json" % (seq + 1)
            if not os.path.exists(p):
                time.sleep(0.03)
                continue
            seq += 1
            c = json.load(open(p))
            res = {}
            t0 = time.time()
            op = c["op"]
            if op == "send":
                data = transmit(c["id"], c["w"], c["h"], c["rgb"], c["cols"], c["rows"], c.get("noise", False), c.get("z", True))
                res["wire_bytes"] = len(data)
                w(data)
                w(cells(c["id"], c["col"], c["row"], c["cols"], c["rows"]))
                got, buf = replies(c["id"], c.get("timeout", 8))
                res["replies"] = got
                res["raw"] = repr(buf)
            elif op == "place":
                w(("\x1b_Ga=p,U=1,i=%d,c=%d,r=%d\x1b\\" % (c["id"], c["cols"], c["rows"])).encode())
                got, buf = replies(c["id"], c.get("timeout", 3))
                res["replies"] = got
                res["raw"] = repr(buf)
            elif op == "cells":
                w(cells(c["id"], c["col"], c["row"], c["cols"], c["rows"], c.get("p", 0)))
            elif op == "send_only":   # a=t: the image is kept, nothing is placed
                data = transmit(c["id"], c["w"], c["h"], None, c["cols"], c["rows"], action="a=t", raw=halves(c["w"], c["h"]))
                w(data)
                got, buf = replies(c["id"], c.get("timeout", 4))
                res["replies"], res["raw"] = got, repr(buf)
            elif op == "place_virtual":   # a virtual placement with a source rectangle, then its cells
                w(("\x1b_Ga=p,U=1,i=%d,p=%d,%s,c=%d,r=%d\x1b\\" % (c["id"], c["p"], rect(c), c["cols"], c["rows"])).encode())
                w(cells(c["id"], c["col"], c["row"], c["cols"], c["rows"], c["p"]))
                got, buf = replies(c["id"], c.get("timeout", 3))
                res["replies"], res["raw"] = got, repr(buf)
            elif op == "place_direct":    # a placement at the cursor with a source rectangle; the cursor stays
                w(("\x1b[%d;%dH\x1b_Ga=p,i=%d,p=%d,%s,c=%d,r=%d,C=1\x1b\\" % (
                    c["row"] + 1, c["col"] + 1, c["id"], c["p"], rect(c), c["cols"], c["rows"])).encode())
                got, buf = replies(c["id"], c.get("timeout", 3))
                res["replies"], res["raw"] = got, repr(buf)
            elif op == "send_file":       # t=f or t=t: the payload is the path of a PNG
                path = base64.b64encode(c["path"].encode()).decode()
                w(("\x1b_Ga=T,U=1,t=%s,f=100,i=%d,c=%d,r=%d;%s\x1b\\" % (c["t"], c["id"], c["cols"], c["rows"], path)).encode())
                w(cells(c["id"], c["col"], c["row"], c["cols"], c["rows"]))
                got, buf = replies(c["id"], c.get("timeout", 4))
                res["replies"], res["raw"] = got, repr(buf)
            elif op == "query":           # write bytes, return everything the tty answers within the timeout
                w(c["bytes"].encode("latin-1"))
                buf, end = b"", time.time() + c.get("timeout", 2)
                while time.time() < end:
                    if select.select([fd], [], [], 0.05)[0]:
                        buf += os.read(fd, 65536)
                        if c.get("until") and c["until"].encode("latin-1") in buf:
                            break
                res["raw"] = buf.decode("latin-1")
            elif op == "rows":            # an image sent, then its cells row by row, inside a synchronized update or not
                if c.get("sync"):
                    w(b"\x1b[?2026h")
                w(transmit(c["id"], c["w"], c["h"], GREEN_RGB, c["cols"], c["rows"]))
                for r in range(c["rows"]):
                    w(cells(c["id"], c["col"], c["row"], c["cols"], c["rows"], only=r))
                    time.sleep(c.get("gap", 0.1))
                if c.get("sync"):
                    w(b"\x1b[?2026l")
            elif op == "delall":      # free every image, then blank the rows
                w(b"\x1b_Ga=d,d=A,q=2\x1b\\")
                w(b"".join(b"\x1b[%d;1H\x1b[2K" % (r + 1) for r in range(c.get("rows", 30))))
            elif op == "text":
                w(("\x1b[%d;%dH\x1b[2K%s" % (c["row"] + 1, c["col"] + 1, c["text"])).encode())
            elif op == "quit":
                json.dump(res, open(WORK + "/res.%d.json" % seq, "w"))
                break
            res["secs"] = round(time.time() - t0, 3)
            json.dump(res, open(WORK + "/res.%d.tmp" % seq, "w"))
            os.rename(WORK + "/res.%d.tmp" % seq, WORK + "/res.%d.json" % seq)
    finally:
        termios.tcsetattr(fd, termios.TCSADRAIN, old)
        os.write(fd, b"\x1b[?25h")

# ---------------------------------------------------------- orchestrator side
SEQ = [0]
def post(**c):
    SEQ[0] += 1
    n = SEQ[0]
    json.dump(c, open(WORK + "/cmd.%d.tmp" % n, "w"))
    os.rename(WORK + "/cmd.%d.tmp" % n, WORK + "/cmd.%d.json" % n)
    return n

def cmd(**c):
    return result(post(**c), c.get("timeout", 8) + 60, c)

def result(n, wait=70, c=None):
    p = WORK + "/res.%d.json" % n
    end = time.time() + wait
    while not os.path.exists(p):
        if time.time() > end:
            raise SystemExit("pane server did not answer %r" % (c,))
        time.sleep(0.03)
    return json.load(open(p))

def sh(*a, check=True):
    r = subprocess.run(a, stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True)
    if check and r.returncode:
        raise SystemExit("%r failed: %s" % (a, r.stderr))
    return r.stdout

def log(*a):
    print(*a, flush=True)

def shot(name):
    """Screenshot the Mac, return counts of magenta and green pixels (of a 1200px-wide copy)."""
    png = "%s/%s.png" % (WORK, name)
    bmp = WORK + "/shot.bmp"
    sh("screencapture", "-x", png)
    sh("sips", "-Z", "1200", "-s", "format", "bmp", png, "--out", bmp)
    d = open(bmp, "rb").read()
    off, = struct.unpack_from("<I", d, 10)
    wd, ht = struct.unpack_from("<ii", d, 18)
    bpp, = struct.unpack_from("<H", d, 28)
    step = bpp // 8
    stride = (wd * step + 3) & ~3
    mag = grn = 0
    for y in range(abs(ht)):
        row = d[off + y * stride: off + y * stride + wd * step]
        b, g, r = row[0::step], row[1::step], row[2::step]
        for k in range(wd):
            if r[k] > 110 and b[k] > 110 and g[k] < 100:
                mag += 1
            elif g[k] > 120 and r[k] < 100 and b[k] < 100:
                grn += 1
    return {"magenta": mag, "green": grn, "png": png}

G = {}                        # session, block, mac (the Mac app's client id), out

def size(session, block):
    return json.loads(sh("rex", "block", "call", "-s", session, "-b", block, "size"))

def mac_owned():
    """True when the Mac app owns the probe pane and its cells have a size in pixels."""
    z = size(G["session"], G["block"])
    return z.get("owner") == G["mac"] and z.get("cell_width_px", 0) > 0 and z.get("cell_height_px", 0) > 0

def guard(name):
    """Before a probe: wait until the Mac app owns the pane (a phone that views it takes it over)."""
    end = time.time() + float(os.environ.get("PROBE_OWNER_WAIT", 120))
    while True:
        z = size(G["session"], G["block"])
        mine = [d for d in z.get("desired", []) if d.get("client_id") == G["mac"]]
        ok = (z.get("owner") == G["mac"] and z.get("cell_width_px", 0) > 0 and z.get("cell_height_px", 0) > 0
              and mine and (mine[0]["columns"], mine[0]["rows"]) == (z["columns"], z["rows"]))
        if ok or time.time() > end:
            break
        time.sleep(0.5)
    G["out"].setdefault("geometry", {})[name + "_before"] = z
    log("geometry", name, "before", json.dumps(z))
    if not ok:
        raise SystemExit("%s: the Mac app (%s) does not own the probe pane; owner is %s" % (name, G["mac"], z.get("owner")))

def after(name):
    z = size(G["session"], G["block"])
    G["out"]["geometry"][name + "_after"] = z
    G["out"]["geometry"][name + "_mac_owned_throughout"] = (z.get("owner") == G["mac"]) and not G.pop("lost", False)
    log("geometry", name, "after", json.dumps(z), "mac owned throughout:", G["out"]["geometry"][name + "_mac_owned_throughout"])

def owned():
    ok = mac_owned()
    if not ok:
        G["lost"] = True
    return ok

MAGENTA, GREEN = [255, 0, 255], [0, 220, 0]
COLS, ROWS = 20, 8            # cells each image is shown in
DRAWN = 2000                  # pixels of the 1200px copy; a 20x8 block is far more

def drawn(name, key):
    time.sleep(1.2)
    s = shot(name)
    if s[key] < DRAWN:        # give a slow client a second chance
        time.sleep(3)
        s = shot(name)
    return s

def probe_single(out):
    tried = []
    def attempt(side):
        cmd(op="delall")
        cmd(op="text", row=10, col=0, text="single cap: %d x %d = %d RGBA bytes" % (side, side, side * side * 4))
        time.sleep(0.6)
        base = shot("single-%d-before" % side)
        r = cmd(op="send", id=1, w=side, h=side, rgb=MAGENTA, col=1, row=1, cols=COLS, rows=ROWS)
        s = drawn("single-%d" % side, "magenta")
        ok = s["magenta"] - base["magenta"] >= DRAWN
        t = {"side": side, "bytes": side * side * 4, "replies": r.get("replies"), "wire_bytes": r.get("wire_bytes"),
             "magenta_before": base["magenta"], "magenta_after": s["magenta"], "drawn": ok, "mac_owned": owned()}
        tried.append(t)
        log("single", json.dumps(t))
        return ok
    lo, hi = 256, 2048
    if not attempt(lo):
        out["BUDGET_ONE"] = "not found: a 256x256 image did not draw"
        out["single"] = tried
        return
    while attempt(hi):
        lo, hi = hi, hi * 2
        if hi > 8192:
            out["BUDGET_ONE"] = "not found: no cap up to %d bytes (8192x8192 drew)" % (lo * lo * 4)
            out["single"] = tried
            return
    while hi - lo > 1:
        mid = (lo + hi) // 2
        if attempt(mid):
            lo = mid
        else:
            hi = mid
    again = attempt(lo), attempt(hi)      # confirm the edge once more
    out["single"] = tried
    out["single_edge_confirmed"] = (again == (True, False))
    out["single_largest_drawn"] = [lo, lo, lo * lo * 4]
    out["single_smallest_not_drawn"] = [hi, hi, hi * hi * 4]
    out["BUDGET_ONE"] = lo * lo * 4

def probe_wire(out):
    """Extra: is there a cap on the bytes sent, not the decoded size? Noise images, sent raw and zlib'd."""
    tried = []
    for side, z in ((1024, False), (1581, False), (1582, False), (1620, False), (2048, False), (2896, False),
                    (4096, False), (4096, True), (5792, True)):
        cmd(op="delall")
        cmd(op="text", row=10, col=0, text="wire: noise %d x %d = %d RGBA bytes, %s" % (side, side, side * side * 4, "o=z" if z else "raw"))
        time.sleep(0.6)
        base = shot("wire-%d-%s-before" % (side, "z" if z else "raw"))
        r = cmd(op="send", id=1, w=side, h=side, rgb=MAGENTA, col=1, row=1, cols=COLS, rows=ROWS, noise=True, z=z, timeout=30)
        s = drawn("wire-%d-%s" % (side, "z" if z else "raw"), "magenta")
        t = {"side": side, "bytes": side * side * 4, "compressed": z, "wire_bytes": r.get("wire_bytes"), "replies": r.get("replies"),
             "send_secs": r.get("secs"), "drawn": s["magenta"] - base["magenta"] >= DRAWN, "mac_owned": owned()}
        tried.append(t)
        log("wire", json.dumps(t))
    out["wire"] = tried

def probe_store(out):
    # 2,000,000 RGBA bytes each by default; PROBE_STORE_W/H/MAX change the step and the count
    W, H = int(os.environ.get("PROBE_STORE_W", 500)), int(os.environ.get("PROBE_STORE_H", 1000))
    n_max = int(os.environ.get("PROBE_STORE_MAX", 80))
    out["store_image"] = [W, H, W * H * 4]
    cmd(op="delall")
    time.sleep(0.6)
    base = shot("store-before")
    steps = []
    r = cmd(op="send", id=1, w=W, h=H, rgb=MAGENTA, col=1, row=1, cols=COLS, rows=ROWS)
    s = drawn("store-1", "magenta")
    steps.append({"n": 1, "send": r.get("replies"), "image1_drawn": s["magenta"] - base["magenta"] >= DRAWN})
    log("store", json.dumps(steps[-1]))
    first_enoent = first_gone = None
    for n in range(2, n_max + 1):
        cmd(op="text", row=10, col=0, text="store: %d images x %d bytes" % (n, W * H * 4))
        r = cmd(op="send", id=n, w=W, h=H, rgb=GREEN, col=COLS + 3, row=1, cols=COLS, rows=ROWS)
        p = cmd(op="place", id=1, cols=COLS, rows=ROWS)
        cmd(op="cells", id=1, col=1, row=1, cols=COLS, rows=ROWS)
        s = drawn("store-%d" % n, "magenta")
        st = {"n": n, "total_bytes": n * W * H * 4, "send": r.get("replies"), "place1": p.get("replies"),
              "image1_drawn": s["magenta"] - base["magenta"] >= DRAWN,
              "imageN_drawn": s["green"] - base["green"] >= DRAWN, "mac_owned": owned()}
        steps.append(st)
        log("store", json.dumps(st))
        if not st["mac_owned"]:           # another client (the phone) took the pane: the run is void
            out["store"] = steps
            out["BUDGET_ALL"] = "void: the Mac app lost the pane at image %d; run the store probe again" % n
            return
        if first_enoent is None and any("ENOENT" in b for _, b in (p.get("replies") or [])):
            first_enoent = n
        if first_gone is None and not st["image1_drawn"]:
            first_gone = n
        if first_enoent and n >= first_enoent + 1:
            break
    out["store"] = steps
    out["store_first_enoent_n"] = first_enoent
    out["store_first_not_drawn_n"] = first_gone
    first = min([x for x in (first_enoent, first_gone) if x] or [0])
    if first:
        out["BUDGET_ALL"] = (first - 1) * W * H * 4
    else:
        out["BUDGET_ALL"] = "not found: image 1 still placed and drawn after %d images (%d bytes)" % (n_max, n_max * W * H * 4)

def probe_capture(out, block):
    cmd(op="delall")
    cmd(op="send", id=7, w=64, h=64, rgb=MAGENTA, col=0, row=1, cols=COLS, rows=1)
    time.sleep(0.5)
    vt = subprocess.run(["rex", "capture", "-b", block, "--format=vt"], stdout=subprocess.PIPE).stdout
    open(WORK + "/capture.vt", "wb").write(vt)
    text = vt.decode("utf-8", "replace")
    n_ph = text.count(PLACEHOLDER)
    n_row = text.count(PLACEHOLDER + DIACRITICS[0])
    cols_ok = all((PLACEHOLDER + DIACRITICS[0] + DIACRITICS[c]) in text for c in range(COLS))
    colour = ("38;2;0;0;7" in text) or ("38:2::0:0:7" in text) or ("38:2:0:0:7" in text)
    line = [l for l in text.split("\n") if PLACEHOLDER in l]
    out["capture"] = {"placeholders": n_ph, "with_row_diacritic": n_row, "all_column_diacritics": cols_ok,
                      "id_colour_kept": colour, "line": repr(line[0]) if line else None}
    out["CAPTURE_KEEPS_PLACEHOLDERS"] = "yes" if (n_ph >= COLS and cols_ok) else "no"
    log("capture", json.dumps(out["capture"]))

def probe_resize(out, session, block):
    res = {}
    def one(name, b):
        before = size(session, b)
        want = {"columns": before["columns"] - 7, "rows": before["rows"] - 3} if before["columns"] > 20 else {"columns": 91, "rows": 27}
        r = subprocess.run(["rex", "api", "call", "-s", session, "com.superlogical.terminal.resize",
                            json.dumps({"block_id": b, "args": want})], stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True)
        time.sleep(1.0)
        after = size(session, b)
        changed = (after["columns"], after["rows"]) == (want["columns"], want["rows"])
        res[name] = {"block": b, "before": before, "asked": want, "call": (r.stdout + r.stderr).strip(),
                     "after": after, "changed": changed}
        log("resize", name, json.dumps(res[name]))
        return before
    one("shown_pane", block)
    nb = json.loads(sh("rex", "api", "call", "-s", session, "session.new_block",
                       json.dumps({"flavor": "com.superlogical.terminal.shell", "label": "stet-probe-detached"})))
    log("resize new_block", json.dumps(nb))
    det = nb.get("block_id") or nb.get("block", {}).get("block_id")
    try:
        time.sleep(1.0)
        one("detached_block", det)
    finally:
        sh("rex", "block", "close", "-s", session, det, check=False)
    out["resize"] = res
    out["RESIZE_OWNED_PANE"] = "yes" if res["shown_pane"]["changed"] else "no"
    out["RESIZE_DETACHED_BLOCK"] = "yes" if res["detached_block"]["changed"] else "no"

CROP_W, CROP_H = 400, 200     # halves(): rows 0-99 magenta, 100-199 green

def judge(name, want, base):
    """Screenshot; ok when the wanted colour drew and the other did not (against base)."""
    other = "green" if want == "magenta" else "magenta"
    def score(s):
        return s[want] - base[want] >= DRAWN and s[other] - base[other] < DRAWN // 4
    time.sleep(1.2)
    s = shot(name)
    if not score(s):
        time.sleep(3)
        s = shot(name)
    return {"want": want, want: s[want] - base[want], other: s[other] - base[other], "ok": score(s), "png": s["png"]}

def yes_no(ok, why):
    return "yes" if ok else "no: " + why

def errors(r):
    return [b for _, b in (r.get("replies") or []) if b != "OK"]

def probe_crop(out):
    res = {}
    for kind in ("virtual", "direct"):
        cmd(op="delall")
        cmd(op="text", row=10, col=0, text="crop %s: GREEN only, then MAGENTA only" % kind)
        time.sleep(0.6)
        base = shot("crop-%s-before" % kind)
        t = cmd(op="send_only", id=21, w=CROP_W, h=CROP_H, cols=COLS, rows=ROWS)
        op = "place_" + kind
        g = cmd(op=op, id=21, p=5, x=0, y=CROP_H // 2, w=CROP_W, h=CROP_H // 2, col=1, row=1, cols=COLS, rows=ROWS)
        jg = judge("crop-%s-green" % kind, "green", base)
        m = cmd(op=op, id=21, p=5, x=0, y=0, w=CROP_W, h=CROP_H // 2, col=1, row=1, cols=COLS, rows=ROWS)
        jm = judge("crop-%s-moved" % kind, "magenta", base)
        res[kind] = {"send": t.get("replies"), "place": g.get("replies"), "green": jg,
                     "move": m.get("replies"), "moved": jm, "mac_owned": owned()}
        log("crop", kind, json.dumps(res[kind]))
    out["crop"] = res
    def verdict(r, key, reply):
        why = []
        if errors({"replies": r[reply]}) or errors({"replies": r["send"]}):
            why.append("replies %r" % (r["send"] + r[reply],))
        if not r[key]["ok"]:
            why.append("drew %s %d, other %d" % (r[key]["want"], r[key][r[key]["want"]],
                                                r[key]["magenta" if r[key]["want"] == "green" else "green"]))
        return yes_no(not why, "; ".join(why))
    out["CROP_VIRTUAL"] = verdict(res["virtual"], "green", "place")
    out["CROP_DIRECT"] = verdict(res["direct"], "green", "place")
    out["CROP_MOVE"] = verdict(res["virtual"], "moved", "move")
    out["CROP_MOVE_DIRECT"] = verdict(res["direct"], "moved", "move")

def probe_file(out):
    src = WORK + "/green.png"
    open(src, "wb").write(png(CROP_W, CROP_H, GREEN_RGB))
    res = {}
    for t in ("f", "t"):
        path = src
        if t == "t":              # kitty reads and deletes a temporary file only from a temp dir with this in its name
            path = os.path.join(os.environ.get("TMPDIR", "/tmp"), "tty-graphics-protocol-stet-probe.png")
            open(path, "wb").write(open(src, "rb").read())
        cmd(op="delall")
        cmd(op="text", row=10, col=0, text="file t=%s: GREEN" % t)
        time.sleep(0.6)
        base = shot("file-%s-before" % t)
        r = cmd(op="send_file", id=31, t=t, path=path, col=1, row=1, cols=COLS, rows=ROWS)
        j = judge("file-%s" % t, "green", base)
        res[t] = {"path": path, "replies": r.get("replies"), "drawn": j, "mac_owned": owned()}
        if t == "t":
            res[t]["deleted_after"] = not os.path.exists(path)
        log("file", t, json.dumps(res[t]))
        why = []
        if errors(r) or not r.get("replies"):
            why.append("replies %r" % (r.get("replies"),))
        if not j["ok"]:
            why.append("green %d" % j["green"])
        out["FILE_T_" + t.upper()] = yes_no(not why, "; ".join(why))
    out["file"] = res

SYNC_ROWS, SYNC_GAP = 10, 0.1

def probe_sync(out):
    cmd(op="delall")
    q = cmd(op="query", bytes="\x1b[?2026$p", until="$y", timeout=2)
    m = re.search(r"\x1b\[\?2026;(\d+)\$y", q.get("raw", ""))
    ps = int(m.group(1)) if m else None
    out["sync_reply"] = {"raw": repr(q.get("raw", "")), "Ps": ps}
    out["SYNC_REPLY"] = ("yes" if ps in (1, 2, 3, 4) else
                         "no: Ps=0, not recognized" if ps == 0 else "no: no DECRPM reply in 2 s")
    log("sync reply", json.dumps(out["sync_reply"]))
    runs = {}
    for synced in (False, True):  # the unsynced run proves the mid-draw shot catches a partial image
        name = "sync-%s" % ("on" if synced else "off")
        cmd(op="delall")
        cmd(op="text", row=13, col=0, text="sync %s: green rows drawn one by one" % ("on" if synced else "off"))
        time.sleep(0.6)
        base = shot(name + "-before")
        full_n = post(op="rows", id=41 + synced, w=200, h=200, col=1, row=1, cols=COLS, rows=SYNC_ROWS, sync=synced, gap=SYNC_GAP)
        time.sleep(SYNC_ROWS * SYNC_GAP * 0.35)
        mid = shot(name + "-mid")
        result(full_n)
        time.sleep(1.0)
        end = shot(name + "-end")
        runs[name] = {"mid_green": mid["green"] - base["green"], "end_green": end["green"] - base["green"], "mac_owned": owned()}
        log("sync", name, json.dumps(runs[name]))
    out["sync"] = runs
    off, on = runs["sync-off"], runs["sync-on"]
    full = max(off["end_green"], on["end_green"], 1)
    partial = DRAWN // 4 < off["mid_green"] < 0.9 * full
    if not partial:
        out["SYNC_SHOT"] = "no: unclear, the unsynced mid shot caught %d of %d green, not a partial draw" % (off["mid_green"], full)
    elif on["end_green"] < DRAWN:
        out["SYNC_SHOT"] = "no: the synced image never drew (%d green)" % on["end_green"]
    elif on["mid_green"] < DRAWN // 4:
        out["SYNC_SHOT"] = "yes"
    else:
        out["SYNC_SHOT"] = "no: %d of %d green showed in the middle of the synchronized update" % (on["mid_green"], full)

def main():
    probes = sys.argv[3:] or ["single", "store", "capture", "resize"]
    me = os.environ["REX_BLOCK"]
    session = json.loads(sh("rex", "block", "inspect", me, "--json"))["session_id"]
    for f in os.listdir(WORK):
        if f.startswith(("cmd.", "res.", "ready")):
            os.remove(WORK + "/" + f)
    made = json.loads(sh("rex", "split", "-b", me, "--split=right", "--ratio", "45", "--focus=false", "--label", "stet-probe",
                         "--json", "--", "python3", sys.argv[0], "server", WORK))
    block = made["block_ids"][0]
    log("probe pane", block, "session", session)
    clients = json.loads(sh("rex", "client", "ls", "-s", session, "--json"))["clients"]
    apps = [c for c in clients if (c.get("info") or {}).get("kind") == "app"]
    mac = [c["client_id"] for c in apps if c["info"].get("platform") == "macos"]
    if len(mac) != 1:
        raise SystemExit("need exactly one Mac app on the session, found %d" % len(mac))
    out = {"rex": json.loads(sh("rex", "whoami", "--json"))["rex_version"], "pane": block, "mac_client": mac[0],
           "apps": [dict(c["info"], client_id=c["client_id"]) for c in apps]}
    G.update(session=session, block=block, mac=mac[0], out=out)
    log("apps", json.dumps(out["apps"]))
    try:
        end = time.time() + 20
        while not os.path.exists(WORK + "/ready"):
            if time.time() > end:
                raise SystemExit("pane server did not start")
            time.sleep(0.1)
        for name, fn in (("single", lambda: probe_single(out)), ("wire", lambda: probe_wire(out)),
                         ("store", lambda: probe_store(out)), ("capture", lambda: probe_capture(out, block)),
                         ("resize", lambda: probe_resize(out, session, block)), ("crop", lambda: probe_crop(out)),
                         ("file", lambda: probe_file(out)), ("sync", lambda: probe_sync(out))):
            if name in probes:
                guard(name)               # also waits out the 0x0 px of a new pane
                fn()
                after(name)
    finally:
        json.dump(out, open(WORK + "/results.json", "w"), indent=1)
        try:
            cmd(op="quit")
        except SystemExit:
            pass
        sh("rex", "block", "close", "-s", session, block, check=False)
    for k in ("BUDGET_ONE", "BUDGET_ALL", "CAPTURE_KEEPS_PLACEHOLDERS", "RESIZE_OWNED_PANE", "RESIZE_DETACHED_BLOCK",
              "CROP_VIRTUAL", "CROP_DIRECT", "CROP_MOVE", "CROP_MOVE_DIRECT", "FILE_T_F", "FILE_T_T", "SYNC_REPLY", "SYNC_SHOT"):
        if k in out:
            log("%s=%s" % (k, out[k]))

if sys.argv[1] == "server":
    server()
elif sys.argv[1] == "png":        # probe.py png OUT: the file probe's image, to check the PNG writer
    open(sys.argv[2], "wb").write(png(CROP_W, CROP_H, GREEN_RGB))
else:
    main()
PYEOF
exec python3 "$PY" run "$WORK" "$@"

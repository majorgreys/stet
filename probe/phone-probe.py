#!/usr/bin/env python3
"""phone-probe.py: Rex's kitty-image behaviour on a client that can't be screenshotted, judged by eye.

`probe.sh` reads the Mac's screen; the phone's can't be read from here. Run this as the command of
a pane the phone shows, with the Mac app on another tab so the phone keeps the pane:

    rex window new stet-phone-probe --shell=none -- python3 probe/phone-probe.py

It prints the Rex server's version and the pane's cell size in pixels (CSI 16 t), waits for a key,
reads the cell size again (the device showing the pane sets it), then runs:

  single  green squares of 9, 16, 36, 67, 100 and 134 MB of RGBA, one at a time (the Mac's cap
          is 128 MiB, so 5792x5792 draws there and 5793x5793 does not)
  crop    an image half magenta (top), half green (bottom), placed cropped to the green half,
          virtually (a=p,U=1 with x,y,w,h and placeholder cells) and directly (a=p,...,C=1),
          then the same placement moved to the magenta half
  file    a solid green PNG sent by its path, t=f and t=t (the path is on the Mac, where the
          Rex server runs)
  sync    DECRQM for mode 2026, then a green image whose rows are drawn one by one, first
          plainly, then inside CSI ? 2026 h ... l

After each step it asks a question in bold capitals ("GREEN only?") and reads y or n from the
keyboard (q stops). Every reply from Rex and every answer go to $PROBE_WORK/phone-probe.json.
PROBE_ONLY=crop,sync runs a subset.

Images are sent as in probe.sh: RGBA a=T,U=1,f=32,o=z,t=d in 4096-byte chunks, then U+10EEEE
placeholder cells.
"""
import base64, json, os, re, select, struct, subprocess, sys, termios, time, tty, zlib

WORK = os.environ.get("PROBE_WORK") or os.path.join(os.environ.get("TMPDIR", "/tmp"), "stet-probe")
ONLY = [p for p in os.environ.get("PROBE_ONLY", "single,crop,file,sync").split(",") if p]
MAGENTA, GREEN = [255, 0, 255], [0, 220, 0]
COLS, ROWS = 20, 8            # cells each image is shown in, from row 2
SIDES = [1500, 2000, 3000, 4093, 5000, 5793]   # 9, 16, 36, 67, 100, 134 MB of RGBA
CROP_W, CROP_H = 400, 200
SYNC_ROWS, SYNC_GAP = 10, 0.1

DIACRITICS = [chr(c) for c in (
    0x305, 0x30D, 0x30E, 0x310, 0x312, 0x33D, 0x33E, 0x33F, 0x346, 0x34A, 0x34B,
    0x34C, 0x350, 0x351, 0x352, 0x357, 0x35B, 0x363, 0x364, 0x365, 0x366, 0x367)]
PLACEHOLDER = chr(0x10EEEE)
REPLY = re.compile(rb"\x1b_G([^;\x1b]*);([^\x1b]*)\x1b\\")


def halves(w, h):
    top = h // 2
    return bytes(MAGENTA + [255]) * (w * top) + bytes(GREEN + [255]) * (w * (h - top))


def png(w, h, rgb):
    def chunk(t, d):
        return struct.pack(">I", len(d)) + t + d + struct.pack(">I", zlib.crc32(t + d) & 0xffffffff)
    raw = (b"\x00" + bytes(rgb) * w) * h
    return (b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", w, h, 8, 2, 0, 0, 0))
            + chunk(b"IDAT", zlib.compress(raw)) + chunk(b"IEND", b""))


def transmit(i, w, h, raw, action="a=T,U=1"):
    b64 = base64.b64encode(zlib.compress(raw, 1))
    chunks = [b64[k:k + 4096] for k in range(0, len(b64), 4096)]
    out = []
    for n, ch in enumerate(chunks):
        more = 0 if n == len(chunks) - 1 else 1
        head = ("%s,f=32,o=z,t=d,i=%d,s=%d,v=%d,c=%d,r=%d,m=%d" % (action, i, w, h, COLS, ROWS, more)
                if n == 0 else "m=%d" % more)
        out.append(b"\x1b_G" + head.encode() + b";" + ch + b"\x1b\\")
    return b"".join(out)


def solid(i, side, rgb):
    return transmit(i, side, side, bytes(rgb + [255]) * (side * side))


def cells(i, rows=ROWS, p=0, only=None):
    out = []
    under = "\x1b[58;2;%d;%d;%dm" % ((p >> 16) & 255, (p >> 8) & 255, p & 255) if p else ""
    for r in (range(rows) if only is None else [only]):
        line = "".join(PLACEHOLDER + DIACRITICS[r] + DIACRITICS[c] for c in range(COLS))
        out.append("\x1b[%d;1H\x1b[38;2;%d;%d;%dm%s%s\x1b[39;59m" % (
            r + 3, (i >> 16) & 255, (i >> 8) & 255, i & 255, under, line))
    return "".join(out).encode()


def sh(*a):
    try:
        return subprocess.run(a, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, text=True, timeout=10).stdout
    except Exception as e:  # a log line, never a failed probe
        return "error: %s" % e


def main():
    os.makedirs(WORK, exist_ok=True)
    path = os.path.join(WORK, "phone-probe.json")
    log = {"started": time.strftime("%Y-%m-%d %H:%M:%S"), "only": ONLY, "steps": []}
    try:
        log["rex"] = json.loads(sh("rex", "whoami", "--json")).get("rex_version")
    except ValueError:
        log["rex"] = None
    try:
        log["apps"] = [dict(c.get("info") or {}, client_id=c.get("client_id"))
                       for c in json.loads(sh("rex", "client", "ls", "--json")).get("clients", [])
                       if (c.get("info") or {}).get("kind") == "app"]
    except ValueError:
        log["apps"] = None
    log["block"] = os.environ.get("REX_BLOCK")

    def save():
        json.dump(log, open(path + ".tmp", "w"), indent=1)
        os.rename(path + ".tmp", path)

    fd = os.open("/dev/tty", os.O_RDWR)
    old = termios.tcgetattr(fd)
    tty.setraw(fd)

    def w(b):
        while b:
            b = b[os.write(fd, b):]

    def text(row, s):
        w(("\x1b[%d;1H\x1b[2K%s\x1b[0m" % (row + 1, s)).encode())

    def read(timeout, until=None):
        buf, end = b"", time.time() + timeout
        while time.time() < end:
            if select.select([fd], [], [], 0.05)[0]:
                buf += os.read(fd, 65536)
                if until and until in buf:
                    break
        return buf

    def replies(timeout=1.5):
        return [(a.decode(), b.decode()) for a, b in REPLY.findall(read(timeout))]

    def clear():
        w(b"\x1b_Ga=d,d=A,q=2\x1b\\\x1b[2J\x1b[H")

    def ask(probe, step, question, got):
        text(12, "\x1b[1m" + question.upper() + "  y/n")
        text(13, "(q stops)")
        while True:
            k = os.read(fd, 1).lower()
            if k in (b"y", b"n", b"q"):
                break
        if k == b"q":
            raise KeyboardInterrupt
        log["steps"].append({"probe": probe, "step": step, "question": question, "answer": k.decode(),
                             "replies": got, "at": time.strftime("%H:%M:%S")})
        save()
        text(13, "")
        return k == b"y"

    try:
        w(b"\x1b[?25l")
        clear()
        def cell_px():
            """The pane's cell size in pixels (CSI 16 t), as the device showing it reports it."""
            w(b"\x1b[16t")
            raw = read(2, b"t").decode("latin-1")
            m = re.search(r"\x1b\[6;(\d+);(\d+)t", raw)
            log["cell_px"] = [int(m.group(2)), int(m.group(1))] if m else None
            log["cell_reply"] = repr(raw)
            save()
            return "x".join(map(str, log["cell_px"] or ["?"]))
        text(0, "\x1b[1mphone probe: %s" % ", ".join(ONLY))
        text(1, "Rex server %s, cells %s px (w x h)" % (log["rex"], cell_px()))
        text(12, "\x1b[1mPRESS ANY KEY TO START")
        os.read(fd, 1)
        size = cell_px()          # again: the pane had no device's size until one showed it
        clear()
        text(12, "cells %s px" % size)
        time.sleep(1)

        if "single" in ONLY:
            for side in SIDES:
                clear()
                mb = side * side * 4
                text(0, "\x1b[1msingle: %d x %d = %.0f MB" % (side, side, mb / 1e6))
                w(solid(51, side, GREEN) + cells(51))
                got = replies(3)
                text(1, "reply %s" % (got,))
                ask("single", "%dx%d (%d bytes)" % (side, side, mb), "green block?", got)
                w(b"\x1b_Ga=d,d=I,i=51,q=2\x1b\\")

        if "crop" in ONLY:
            for kind in ("virtual", "direct"):
                clear()
                text(0, "\x1b[1mcrop %s" % kind)
                w(transmit(21, CROP_W, CROP_H, halves(CROP_W, CROP_H), action="a=t"))
                got = replies()
                for half, y, want in (("green", CROP_H // 2, "green only?"), ("moved", 0, "magenta only?")):
                    rect = "x=0,y=%d,w=%d,h=%d" % (y, CROP_W, CROP_H // 2)
                    if kind == "virtual":
                        w(("\x1b_Ga=p,U=1,i=21,p=5,%s,c=%d,r=%d\x1b\\" % (rect, COLS, ROWS)).encode() + cells(21, p=5))
                    else:
                        w(("\x1b[3;1H\x1b_Ga=p,i=21,p=5,%s,c=%d,r=%d,C=1\x1b\\" % (rect, COLS, ROWS)).encode())
                    got += replies()
                    text(1, "replies %s" % (got,))
                    ask("crop", "%s %s" % (kind, half), want, got)
                    got = []

        if "file" in ONLY:
            src = os.path.join(WORK, "green.png")
            open(src, "wb").write(png(CROP_W, CROP_H, GREEN))
            for t in ("f", "t"):
                clear()
                p = src
                if t == "t":
                    p = os.path.join(os.environ.get("TMPDIR", "/tmp"), "tty-graphics-protocol-stet-probe.png")
                    open(p, "wb").write(open(src, "rb").read())
                text(0, "\x1b[1mfile t=%s" % t)
                w(("\x1b_Ga=T,U=1,t=%s,f=100,i=31,c=%d,r=%d;%s\x1b\\" % (
                    t, COLS, ROWS, base64.b64encode(p.encode()).decode())).encode() + cells(31))
                got = replies(3)
                text(1, "replies %s" % (got,))
                ask("file", "t=%s %s%s" % (t, p, " (deleted)" if t == "t" and not os.path.exists(p) else ""),
                    "green block?", got)

        if "sync" in ONLY:
            clear()
            w(b"\x1b[?2026$p")
            raw = read(2, b"$y")
            m = re.search(rb"\x1b\[\?2026;(\d+)\$y", raw)
            log["sync_reply"] = {"raw": repr(raw), "Ps": int(m.group(1)) if m else None}
            save()
            for synced in (False, True):
                clear()
                text(0, "\x1b[1msync %s: WATCH THE GREEN BLOCK" % ("on" if synced else "off"))
                text(1, "DECRQM 2026 reply: %s" % log["sync_reply"]["raw"])
                text(12, "\x1b[1mKEY TO DRAW")
                os.read(fd, 1)
                text(12, "")
                time.sleep(0.5)
                if synced:
                    w(b"\x1b[?2026h")
                w(solid(41 + synced, 200, GREEN))
                for r in range(SYNC_ROWS):
                    w(cells(41 + synced, SYNC_ROWS, only=r))
                    time.sleep(SYNC_GAP)
                if synced:
                    w(b"\x1b[?2026l")
                ask("sync", "on" if synced else "off",
                    "appeared all at once?" if synced else "grew row by row?", replies(0.5))
        clear()
        text(0, "\x1b[1mdone. Any key quits.")
        log["finished"] = time.strftime("%H:%M:%S")
        save()
        os.read(fd, 1)
    except KeyboardInterrupt:
        log["stopped"] = time.strftime("%H:%M:%S")
        save()
    finally:
        w(b"\x1b_Ga=d,d=A,q=2\x1b\\\x1b[?25h")
        termios.tcsetattr(fd, termios.TCSADRAIN, old)


if __name__ == "__main__":
    main()

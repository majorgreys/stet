#!/usr/bin/env python3
"""phone-store.py: how many bytes of kitty images a Rex client keeps, read by eye.

`probe.sh store` judges "drawn" from Mac screenshots, so it cannot measure the
phone. Run this as the command of a pane the phone shows:

    rex window new stet-phone-probe --shell=none -- python3 probe/phone-store.py

It waits for a key (any key), then keeps one magenta image (image 1) on screen
while it adds green images of PROBE_STORE_W x PROBE_STORE_H RGBA (2,000,000
bytes by default), one every PROBE_STEP seconds, up to PROBE_STORE_MAX images.
After each one it re-places image 1 and prints the running total in big
letters. The person watching says at which count the magenta block went blank:
the client's store holds about (count - 1) x 2 MB. Each step is also logged,
with the kitty replies, to $PROBE_WORK/phone-store.log.

Every image is solid-colour RGBA sent a=T,U=1,f=32,o=z,t=d in 4096-byte
chunks, followed by U+10EEEE placeholder cells, as in probe.sh.
"""
import base64, os, re, select, sys, termios, time, tty, zlib

W = int(os.environ.get("PROBE_STORE_W", 500))
H = int(os.environ.get("PROBE_STORE_H", 1000))
N_MAX = int(os.environ.get("PROBE_STORE_MAX", 90))
STEP = float(os.environ.get("PROBE_STEP", 3))
WORK = os.environ.get("PROBE_WORK") or os.path.join(os.environ.get("TMPDIR", "/tmp"), "stet-probe")
MAGENTA, GREEN = [230, 0, 230], [0, 200, 0]
# image 1 on the left, the newest green image on the right; each 20 x 8 cells
COLS, ROWS = 20, 8

DIACRITICS = [chr(c) for c in (
    0x305, 0x30D, 0x30E, 0x310, 0x312, 0x33D, 0x33E, 0x33F, 0x346, 0x34A, 0x34B,
    0x34C, 0x350, 0x351, 0x352, 0x357, 0x35B, 0x363, 0x364, 0x365, 0x366, 0x367,
    0x368, 0x369, 0x36A, 0x36B, 0x36C, 0x36D, 0x36E, 0x36F, 0x483, 0x484, 0x485)]
PLACEHOLDER = chr(0x10EEEE)
REPLY = re.compile(rb"\x1b_G([^;\x1b]*);([^\x1b]*)\x1b\\")


def transmit(i, rgb):
    b64 = base64.b64encode(zlib.compress(bytes(rgb + [255]) * (W * H), 1))
    chunks = [b64[k:k + 4096] for k in range(0, len(b64), 4096)]
    out = []
    for n, ch in enumerate(chunks):
        more = 0 if n == len(chunks) - 1 else 1
        head = ("a=T,U=1,f=32,o=z,t=d,i=%d,s=%d,v=%d,c=%d,r=%d,m=%d" % (i, W, H, COLS, ROWS, more)
                if n == 0 else "m=%d" % more)
        out.append(b"\x1b_G" + head.encode() + b";" + ch + b"\x1b\\")
    return b"".join(out)


def cells(i, col, row):
    out = []
    for r in range(ROWS):
        line = "".join(PLACEHOLDER + DIACRITICS[r] + DIACRITICS[c] for c in range(COLS))
        out.append("\x1b[%d;%dH\x1b[38;2;%d;%d;%dm%s\x1b[39m" % (
            row + r + 1, col + 1, (i >> 16) & 255, (i >> 8) & 255, i & 255, line))
    return "".join(out).encode()


def main():
    os.makedirs(WORK, exist_ok=True)
    log = open(os.path.join(WORK, "phone-store.log"), "a")
    fd = os.open("/dev/tty", os.O_RDWR)
    old = termios.tcgetattr(fd)
    tty.setraw(fd)

    def w(b):
        while b:
            b = b[os.write(fd, b):]

    def text(row, s):
        w(("\x1b[%d;1H\x1b[2K%s" % (row + 1, s)).encode())

    def drain(timeout):
        buf, end = b"", time.time() + timeout
        while time.time() < end:
            if select.select([fd], [], [], 0.05)[0]:
                buf += os.read(fd, 65536)
        return [(a.decode(), b.decode()) for a, b in REPLY.findall(buf)]

    try:
        w(b"\x1b[?25l\x1b[2J\x1b[H\x1b_Ga=d,d=A,q=2\x1b\\")
        text(0, "phone store probe: %d x %d RGBA = %d bytes per image" % (W, H, W * H * 4))
        text(12, "press any key to start")
        os.read(fd, 1)
        text(12, "")
        w(transmit(1, MAGENTA) + cells(1, 0, 2))
        r = drain(1.0)
        log.write("%s n=1 total=%d replies=%r\n" % (time.strftime("%H:%M:%S"), W * H * 4, r))
        text(11, "\x1b[1mLEFT magenta = image 1, kept on screen")
        text(12, "\x1b[1mSay the count when it goes BLANK")
        for n in range(2, N_MAX + 1):
            time.sleep(STEP)
            total = n * W * H * 4
            w(transmit(n, GREEN) + cells(n, COLS + 2, 2))
            # re-place image 1 and re-write its cells, so a client that kept it draws it again
            w(("\x1b_Ga=p,U=1,i=1,c=%d,r=%d\x1b\\" % (COLS, ROWS)).encode() + cells(1, 0, 2))
            text(14, "\x1b[1mcount %d" % n)
            text(15, "\x1b[1m%d images, %.0f MB (%.1f MiB)" % (n, total / 1e6, total / 2**20))
            r = drain(0.3)
            log.write("%s n=%d total=%d replies=%r\n" % (time.strftime("%H:%M:%S"), n, total, r))
            log.flush()
        text(17, "done: %d images. Any key quits." % N_MAX)
        os.read(fd, 1)
    finally:
        w(b"\x1b_Ga=d,d=A,q=2\x1b\\\x1b[?25h")
        termios.tcsetattr(fd, termios.TCSADRAIN, old)


if __name__ == "__main__":
    main()

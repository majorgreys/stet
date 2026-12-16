#!/usr/bin/env python3
"""Tests of glass.py on a recording made here, whose times are known.

  python3 -m unittest verify/test_glass.py     (needs ffmpeg; skipped without it)

The recording is 10 s of a 240 x 480 screen at 60 frames a second. A status bar
with a red recording light is at the top; stet's pane starts at y = 60 with the
marker, 12 x 26 px. stet is on the screen from 1 s. Its marker steps to green
at 3 s, when the top half of the page changes at once and the bottom half
0.5 s later, and to blue at 6 s, when the whole page changes at once.
"""
import json
import shutil
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).parent))
import glass  # noqa: E402

W, H, TOP, FPS = 240, 480, 60, 60
RED, GREEN, BLUE = (255, 0, 0), (0, 255, 0), (0, 0, 255)
T0 = 1_797_000_000_000  # the Mac's clock at the recording's first frame, ms


def picture(marker, top, bottom):
    """One frame: the marker's colour (None: stet is not there), and the shade
    of the page's two halves. The page is striped, as text is."""
    rows = []
    for y in range(H):
        if y < TOP:
            row = bytearray((40, 40, 40) * W)
            if 20 <= y < 30:
                row[3 * 200:3 * 210] = bytes((255, 40, 40)) * 10  # the recording light
        elif marker is None:
            row = bytearray((20, 20, 20) * W)
        else:
            shade = top if y < TOP + (H - TOP) // 2 else bottom
            v = shade if (y // 6) % 2 else 245
            row = bytearray((v, v, v) * W)
            if y < TOP + 26:
                row[0:3 * 12] = bytes(marker) * 12
        rows.append(bytes(row))
    return b"".join(rows)


def record(path, spans):
    """spans: [(frames, picture)] written one after the other."""
    cmd = ["ffmpeg", "-v", "error", "-y", "-f", "rawvideo", "-pix_fmt", "rgb24", "-s", "%dx%d" % (W, H),
           "-r", str(FPS), "-i", "-", "-c:v", "libx264", "-crf", "10", "-pix_fmt", "yuv420p", str(path)]
    with subprocess.Popen(cmd, stdin=subprocess.PIPE) as ffmpeg:
        for frames, pic in spans:
            for _ in range(frames):
                ffmpeg.stdin.write(pic)  # type: ignore[union-attr]
        ffmpeg.stdin.close()  # type: ignore[union-attr]
    if ffmpeg.returncode != 0:
        raise RuntimeError("ffmpeg could not make the recording")


def the_run(rundir, marks=3):
    """The run the recording is of: a cold open and two pages. The first page's
    marker reaches the glass 40 ms after its input and the second's 140 ms after,
    on a link whose round trip is 20 ms."""
    rundir.mkdir(parents=True, exist_ok=True)
    lines = ["frame 1 bytes 100 transmits 1 ms 5 write 10 made 1 again 0", "at 1 %d" % (T0 + 1000),
             "input key %d" % (T0 + 3000 - 40), "frame 2 bytes 9000 transmits 2 ms 3 write 10 made 0 again 0",
             "at 2 %d mark 1" % (T0 + 3000 - 37),
             "frame 3 bytes 50 transmits 0 ms 1 write 5 made 0 again 0", "at 3 %d" % (T0 + 3400)]
    steps = [("open-cold", T0 + 900, T0 + 1100, 0, 1), ("page", T0 + 2950, T0 + 3600, 1, 3)]
    if marks == 3:
        lines += ["input key %d" % (T0 + 6000 - 140), "frame 4 bytes 7000 transmits 1 ms 2 write 5 made 0 again 0",
                  "at 4 %d mark 2" % (T0 + 6000 - 138)]
        steps.append(("page", T0 + 5850, T0 + 6100, 3, 4))
    else:  # a run with a step the recording does not have
        lines += ["input key %d" % (T0 + 6000 - 140), "frame 4 bytes 7000 transmits 1 ms 2 write 5 made 0 again 0",
                  "at 4 %d mark 2" % (T0 + 6000 - 138), "input key %d" % (T0 + 8000),
                  "frame 5 bytes 7000 transmits 1 ms 2 write 5 made 0 again 0", "at 5 %d mark 3" % (T0 + 8002)]
        steps += [("page", T0 + 5850, T0 + 6100, 3, 4), ("page", T0 + 7990, T0 + 8100, 4, 5)]
    (rundir / "doc.cold.bytes").write_text("\n".join(lines) + "\n")
    head = "doc\trun\tn\tstep\tsent_ms\tidle_ms\tframe_before\tframe_after\tbytes\ttransmits\ttx_before\ttx_after\tsettled"
    rows = ["doc\tcold\t%d\t%s\t%d\t%d\t%d\t%d\t%d\t1\t%d\t%d\tyes" % (n + 1, name, sent, idle, before, after,
                                                                    1000 * (n + 1), 5000 * n, 5000 * n + 4000)
            for n, (name, sent, idle, before, after) in enumerate(steps)]
    (rundir / "steps.tsv").write_text("\n".join([head] + rows) + "\n")
    (rundir / "link.json").write_text(json.dumps({"when": "before", "ms": {"least": 18, "median": 20, "most": 30}}) + "\n")


@unittest.skipUnless(shutil.which("ffmpeg") and shutil.which("ffprobe"), "needs ffmpeg and ffprobe")
class Glass(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.dir = Path(tempfile.mkdtemp(prefix="stet-glass-"))
        cls.recording = cls.dir / "phone.mp4"
        waiting = picture(None, 0, 0)
        a, b, c = 60, 120, 180
        record(cls.recording, [
            (60, waiting),                 # 0 s: no stet
            (120, picture(RED, a, a)),     # 1 s: its first screen
            (30, picture(GREEN, b, a)),    # 3 s: the marker steps; the top half is there
            (150, picture(GREEN, b, b)),   # 3.5 s: the bottom half too
            (240, picture(BLUE, c, c)),    # 6 s: the marker steps and the whole page with it
        ])

    @classmethod
    def tearDownClass(cls):
        shutil.rmtree(cls.dir)

    def test_the_times_of_a_known_recording(self):
        rundir = self.dir / "run"
        the_run(rundir)
        rows, swipes, info = glass.read(self.recording, rundir)
        frame = 1000 / FPS
        x, y, w, h = info["marker"]
        self.assertTrue(0 <= x < 12 and TOP <= y < TOP + 26 and w <= 12 and h <= 26, info)
        self.assertEqual(info["steps_seen"], 3)
        opened, slow, fast = rows
        # the open has no input to be late against
        self.assertEqual(opened["arrive"], "")
        # the soonest step arrived in half the round trip; the other 100 ms later
        self.assertAlmostEqual(slow["arrive"], 10, delta=frame)
        self.assertAlmostEqual(fast["arrive"], 110, delta=frame)
        # the first page was whole 0.5 s after its marker, and half of it was unfinished till then
        self.assertAlmostEqual(slow["settle"], 500, delta=2 * frame)
        self.assertAlmostEqual(slow["unfinished"], 500, delta=2 * frame)
        # the second came whole with its marker
        self.assertLessEqual(fast["settle"], 2 * frame)
        self.assertLessEqual(fast["unfinished"], 2 * frame)
        # the bytes on the wire are Tailscale's count over the step
        self.assertEqual([r["wire"] for r in rows], [4000, 4000, 4000])
        self.assertEqual(swipes, [])
        glass.write(rundir, rows, swipes)
        self.assertEqual(len((rundir / "glass.tsv").read_text().splitlines()), 4)

    def test_a_recording_with_a_step_missing_is_refused(self):
        rundir = self.dir / "longer"
        the_run(rundir, marks=4)
        with self.assertRaises(glass.Refused) as refused:
            glass.read(self.recording, rundir)
        self.assertIn("part at marker step 4 of 4", str(refused.exception))

    def test_a_recording_with_no_marker_is_refused(self):
        plain = self.dir / "plain.mp4"
        record(plain, [(60, picture(None, 0, 0))])
        rundir = self.dir / "run2"
        the_run(rundir)
        with self.assertRaises(glass.Refused):
            glass.read(plain, rundir)

    def test_a_swipe_with_a_freeze_in_it(self):
        # from 1 s the page moves every other frame for 1 s, stands still for
        # 0.3 s, and moves every other frame for 0.5 s more; then it rests
        moving = self.dir / "swipe.mp4"
        shades = [60, 100, 140, 180]
        spans, n = [(60, picture(RED, 60, 60))], 0
        for frames in (60, None, 30):
            if frames is None:
                spans.append((18, picture(RED, shades[n % 4], shades[n % 4])))
                continue
            for _ in range(frames // 2):
                n += 1
                spans.append((2, picture(RED, shades[n % 4], shades[n % 4])))
        spans.append((120, picture(RED, shades[n % 4], shades[n % 4])))
        record(moving, spans)
        page = (0, TOP, W, H - TOP)
        # the last input came at 2.5 s; the page moved on until 2.8 s
        per_s, freeze, tail = glass.measure_swipe(moving, page, 60, 150)
        self.assertAlmostEqual(per_s, 25, delta=3)
        self.assertAlmostEqual(freeze, 300, delta=50)
        self.assertAlmostEqual(tail, 300, delta=50)
        # a page that never moves is no swipe
        self.assertIsNone(glass.measure_swipe(self.recording, page, 420, 480))

    def test_steps_the_phone_passed_over_arrive_with_a_later_one(self):
        # what an iPhone showed of a real run: a swipe's steps come faster than
        # its frames, and a key made while Rex was off the screen shows with the next
        def step(at, colour, kind):
            return {"stet": "doc.cold", "frame": 0, "at": T0 + at, "input": T0 + at, "colour": colour, "kind": kind,
                    "start": False}
        want = [step(1000, 0, None)]
        want += [step(2000 + 10 * i, (1 + i) % 4, "wheel") for i in range(8)]  # 2.00 to 2.07 s, ending on 0
        want += [step(5000, 1, "key"), step(8000, 2, "key"), step(11000, 3, "key")]
        events = [(60, 0), (121, 2), (123, 1), (125, 0),  # of the swipe, three changes
                  (301, 1),                               # the first key
                  (420, None), (600, 2), (661, 3)]        # away from 7 s to 10 s: the second key shows on return
        glass.match(want, events)
        self.assertEqual([s["video"] for s in want[1:9]], [121, 121, 123, 123, 123, 125, 125, 125])
        self.assertEqual([s["video"] for s in want[9:]], [301, 600, 661])
        # a key that never shows is refused; a swipe's step that never does is only not seen
        with self.assertRaises(glass.Refused):
            glass.match(want + [step(14000, 0, "key")], events)
        late = want + [step(14000, 0, "wheel")]
        glass.match(late, events)
        self.assertIsNone(late[-1]["video"])

    def test_wheel_inputs_are_parted_into_swipes(self):
        inputs = [("wheel", 1000), ("wheel", 1050), ("key", 1060), ("wheel", 1300), ("wheel", 2000), ("wheel", 2100)]
        self.assertEqual(glass.gestures(inputs), [(1000, 1300, 3), (2000, 2100, 2)])


if __name__ == "__main__":
    unittest.main()

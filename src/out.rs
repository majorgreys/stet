//! Everything stet writes to the terminal goes through [`Out`], which counts
//! it: the bytes, the kitty image transmissions (`a=T`) and the time spent
//! writing, per frame. `STET_REC` gets a copy of every byte. `STET_BYTES` gets
//! a line per frame, a line per image made before the line of the frame that
//! made it, a line with the time of each input taken and of each frame written,
//! and a total when stet is quit.
use std::cell::RefCell;
use std::collections::VecDeque;
use std::fs::File;
use std::io::{self, BufWriter, Write};
use std::rc::Rc;
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use crate::images::Made;

/// What starts a kitty image transmission (ratatui-image's `transmit_virtual`).
const TRANSMIT: &[u8] = b"a=T,";

/// The times the input thread read its events at, oldest first, for the UI
/// thread to take as it handles them: an input that waited behind a slow
/// frame is logged with the time it arrived. Empty without `STET_BYTES`.
static READ_AT: Mutex<VecDeque<u128>> = Mutex::new(VecDeque::new());

/// Is `STET_BYTES` set? Without it no clock is read for an input.
fn timing() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("STET_BYTES").is_some_and(|v| !v.is_empty()))
}

/// Now, in whole ms since the Unix epoch.
fn now_ms() -> u128 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_millis())
}

/// The input thread read an event: its time is kept for `take_input_time`.
pub fn stamp_input() {
    if timing() {
        READ_AT
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .push_back(now_ms());
    }
}

/// The time the event now being handled was read at, if the input thread
/// stamped it. Called once per event, in the order they were read.
pub fn take_input_time() -> Option<u128> {
    if !timing() {
        return None;
    }
    READ_AT
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .pop_front()
}

struct Count {
    /// The marker's colour, when this frame stepped it (`STET_MARK`).
    mark: Option<u8>,
    frame: u64,
    bytes: usize,
    transmits: usize,
    /// Time in the inner writer's write and flush.
    write: Duration,
    /// Images made in this frame, and those of them made again.
    made: usize,
    again: usize,
    since: Instant,
    run: Run,
    log: Option<File>,
}

/// The whole run, for the `total` line: sums of what the lines say, so the
/// total is what adding up the lines gives (times in whole µs).
#[derive(Default)]
struct Run {
    transmits: usize,
    made: usize,
    again: usize,
    decode: u128,
    pad: u128,
    encode: u128,
    zlib: u128,
    base64: u128,
    /// The frames' write times.
    write: u128,
}

/// The writer the terminal backend is given.
pub struct Out {
    inner: Box<dyn Write>,
    rec: Option<File>,
    /// The end of the last write, so a transmit cut in two is still counted.
    tail: Vec<u8>,
    count: Rc<RefCell<Count>>,
}

/// Reads the counts of an [`Out`] that a backend owns.
#[derive(Clone)]
pub struct Meter(Rc<RefCell<Count>>);

/// The cost of one frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Frame {
    /// Frames are numbered from 1.
    pub n: u64,
    pub bytes: usize,
    pub transmits: usize,
    pub ms: u128,
    /// Time writing to the terminal, in µs.
    pub write_us: u128,
    /// Images made in the frame, and those of them made again.
    pub made: usize,
    pub again: usize,
}

impl Out {
    /// Writes to `inner`, with a copy to `rec` and a line per frame to `bytes`.
    pub fn new(inner: Box<dyn Write>, rec: Option<File>, bytes: Option<File>) -> (Out, Meter) {
        let count = Rc::new(RefCell::new(Count {
            mark: None,
            frame: 0,
            bytes: 0,
            transmits: 0,
            write: Duration::ZERO,
            made: 0,
            again: 0,
            since: Instant::now(),
            run: Run::default(),
            log: bytes,
        }));
        let out = Out {
            inner,
            rec,
            tail: Vec::new(),
            count: count.clone(),
        };
        (out, Meter(count))
    }

    /// Standard output, with the files `STET_REC` and `STET_BYTES` name.
    pub fn stdout() -> (Out, Meter) {
        let file = |var: &str| {
            std::env::var_os(var)
                .filter(|path| !path.is_empty())
                .and_then(|path| File::create(path).ok())
        };
        Out::new(
            Box::new(BufWriter::with_capacity(1 << 16, io::stdout())),
            file("STET_REC"),
            file("STET_BYTES"),
        )
    }
}

impl Write for Out {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        let start = Instant::now();
        let n = self.inner.write(buf);
        self.count.borrow_mut().write += start.elapsed();
        let n = n?;
        let written = &buf[..n];
        if let Some(rec) = self.rec.as_mut() {
            let _ = rec.write_all(written);
        }
        // The tail is shorter than a transmit, so nothing is counted twice.
        self.tail.extend_from_slice(written);
        let found = self
            .tail
            .windows(TRANSMIT.len())
            .filter(|w| *w == TRANSMIT)
            .count();
        let keep = self.tail.len().min(TRANSMIT.len() - 1);
        self.tail.drain(..self.tail.len() - keep);
        let mut count = self.count.borrow_mut();
        count.bytes += n;
        count.transmits += found;
        Ok(n)
    }

    fn flush(&mut self) -> io::Result<()> {
        let start = Instant::now();
        let flushed = self.inner.flush();
        self.count.borrow_mut().write += start.elapsed();
        flushed
    }
}

impl Meter {
    /// A frame starts: its time is counted from here.
    pub fn begin_frame(&self) {
        self.0.borrow_mut().since = Instant::now();
    }

    /// An input was taken: the `STET_BYTES` line `input KIND T`, T the ms
    /// since the Unix epoch at which it was read (`read_at`, or now).
    pub fn input(&self, kind: &str, read_at: Option<u128>) {
        if let Some(log) = self.0.borrow_mut().log.as_mut() {
            let _ = writeln!(log, "input {kind} {}", read_at.unwrap_or_else(now_ms));
        }
    }

    /// This frame steps the marker to `colour`: its `at` line says so.
    pub fn mark(&self, colour: u8) {
        self.0.borrow_mut().mark = Some(colour);
    }

    /// An image was made in this frame: the `STET_BYTES` line
    /// `piece NAME ID bytes D sent S decode … pad … encode … zlib … base64 … again G`,
    /// times in µs.
    pub fn piece(&self, m: &Made) {
        let mut count = self.0.borrow_mut();
        count.made += 1;
        count.again += usize::from(m.again);
        let run = &mut count.run;
        run.made += 1;
        run.again += usize::from(m.again);
        run.decode += m.decode.as_micros();
        run.pad += m.pad.as_micros();
        run.encode += m.encode.as_micros();
        run.zlib += m.zlib.as_micros();
        run.base64 += m.base64.as_micros();
        if let Some(log) = count.log.as_mut() {
            let _ = writeln!(
                log,
                "piece {} {} bytes {} sent {} decode {} pad {} encode {} zlib {} base64 {} again {}",
                m.name,
                m.kitty,
                m.bytes,
                m.sent,
                m.decode.as_micros(),
                m.pad.as_micros(),
                m.encode.as_micros(),
                m.zlib.as_micros(),
                m.base64.as_micros(),
                u8::from(m.again)
            );
        }
    }

    /// The frame is written: what it cost, which is also the `STET_BYTES`
    /// line `frame N bytes B transmits T ms M write W made K again A`. What
    /// is written between frames counts to the next one. After it comes
    /// `at N T`, T the ms since the Unix epoch now that the frame is written,
    /// with ` mark K` when the frame stepped the marker.
    pub fn end_frame(&self) -> Frame {
        let mut count = self.0.borrow_mut();
        count.frame += 1;
        let write = std::mem::take(&mut count.write);
        let frame = Frame {
            n: count.frame,
            bytes: std::mem::take(&mut count.bytes),
            transmits: std::mem::take(&mut count.transmits),
            ms: count.since.elapsed().as_millis(),
            write_us: write.as_micros(),
            made: std::mem::take(&mut count.made),
            again: std::mem::take(&mut count.again),
        };
        count.run.transmits += frame.transmits;
        count.run.write += frame.write_us;
        let mark = count.mark.take();
        if let Some(log) = count.log.as_mut() {
            let _ = writeln!(
                log,
                "frame {} bytes {} transmits {} ms {} write {} made {} again {}",
                frame.n,
                frame.bytes,
                frame.transmits,
                frame.ms,
                frame.write_us,
                frame.made,
                frame.again
            );
            let mark = mark.map_or(String::new(), |k| format!(" mark {k}"));
            let _ = writeln!(log, "at {} {}{mark}", frame.n, now_ms());
        }
        frame
    }

    /// stet is quit: the `STET_BYTES` line `total frames F made P sent T
    /// unsent U again A decode … pad … encode … zlib … base64 … write W`,
    /// times in µs. `unsent` is the images deleted without being sent, which
    /// only the images know. `write` sums the frames' lines.
    pub fn total(&self, unsent: usize) {
        let mut count = self.0.borrow_mut();
        let frames = count.frame;
        let Count { run, log, .. } = &mut *count;
        if let Some(log) = log.as_mut() {
            let _ = writeln!(
                log,
                "total frames {} made {} sent {} unsent {} again {} decode {} pad {} encode {} zlib {} base64 {} write {}",
                frames,
                run.made,
                run.transmits,
                unsent,
                run.again,
                run.decode,
                run.pad,
                run.encode,
                run.zlib,
                run.base64,
                run.write
            );
        }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::io::{self, Write};
    use std::rc::Rc;

    /// A writer whose bytes the test can read back.
    #[derive(Clone, Default)]
    pub(crate) struct Shared(pub Rc<RefCell<Vec<u8>>>);

    impl Write for Shared {
        fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
            self.0.borrow_mut().extend_from_slice(buf);
            Ok(buf.len())
        }
        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    #[test]
    fn out_counts_transmits() {
        let sink = Shared::default();
        let (mut out, meter) = Out::new(Box::new(sink.clone()), None, None);
        meter.begin_frame();
        out.write_all(b"\x1b_Ga=T,U=1,f=32;AAAA\x1b\\").unwrap();
        out.write_all(b"text \x1b_Gq=2,i=7,a=T,U=1;AAAA\x1b\\")
            .unwrap();
        let frame = meter.end_frame();
        assert_eq!((frame.n, frame.transmits), (1, 2));
        assert_eq!(frame.bytes, sink.0.borrow().len());
        // the next frame starts from nothing
        meter.begin_frame();
        out.write_all(b"plain").unwrap();
        let frame = meter.end_frame();
        assert_eq!((frame.n, frame.bytes, frame.transmits), (2, 5, 0));
    }

    #[test]
    fn a_transmit_split_over_two_writes_counts_once() {
        let (mut out, meter) = Out::new(Box::new(Shared::default()), None, None);
        meter.begin_frame();
        out.write_all(b"\x1b_Ga=").unwrap();
        out.write_all(b"T,U=1;AAAA\x1b\\").unwrap();
        assert_eq!(meter.end_frame().transmits, 1);
    }

    /// A writer that takes its time, as a terminal slow to read does.
    struct Slow;

    impl Write for Slow {
        fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
            std::thread::sleep(std::time::Duration::from_millis(5));
            Ok(buf.len())
        }
        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    fn made(name: &str, again: bool) -> Made {
        let us = std::time::Duration::from_micros;
        Made {
            name: name.into(),
            kitty: 7,
            bytes: 44_800,
            sent: 1234,
            decode: us(10),
            pad: us(20),
            encode: us(300),
            zlib: us(200),
            base64: us(50),
            again,
        }
    }

    fn bytes_file(name: &str) -> (std::path::PathBuf, std::fs::File) {
        let dir = std::env::temp_dir().join(format!("stet-rs-out-{}-{name}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("bytes");
        let file = std::fs::File::create(&path).unwrap();
        (path, file)
    }

    #[test]
    fn time_writing_is_counted() {
        let (mut out, meter) = Out::new(Box::new(Slow), None, None);
        meter.begin_frame();
        out.write_all(b"slow").unwrap();
        let frame = meter.end_frame();
        assert!(frame.write_us >= 5000, "{frame:?}");
        // nothing written, nothing timed
        meter.begin_frame();
        assert_eq!(meter.end_frame().write_us, 0);
    }

    #[test]
    fn pieces_come_before_their_frame_and_the_total_sums_the_lines() {
        let (path, file) = bytes_file("pieces");
        let (mut out, meter) = Out::new(Box::new(Shared::default()), None, Some(file));
        meter.begin_frame();
        meter.piece(&made("t1-0", false));
        meter.piece(&made("t1-1", true));
        out.write_all(b"\x1b_Ga=T,;\x1b\\").unwrap();
        let frame = meter.end_frame();
        assert_eq!((frame.made, frame.again, frame.transmits), (2, 1, 1));
        meter.begin_frame();
        meter.end_frame();
        meter.begin_frame();
        meter.piece(&made("t2-0", true));
        meter.end_frame();
        meter.total(3);
        let text = std::fs::read_to_string(&path).unwrap();
        let lines: Vec<&str> = text.lines().collect();
        assert_eq!(
            lines[0],
            "piece t1-0 7 bytes 44800 sent 1234 decode 10 pad 20 encode 300 zlib 200 base64 50 again 0"
        );
        // (the `at` lines have a test of their own)
        let lines: Vec<&str> = lines
            .into_iter()
            .filter(|l| !l.starts_with("at "))
            .collect();
        assert!(lines[1].starts_with("piece t1-1 7 ") && lines[1].ends_with(" again 1"));
        assert!(
            lines[2].starts_with("frame 1 bytes 10 transmits 1 ms "),
            "{}",
            lines[2]
        );
        assert!(lines[2].contains(" write ") && lines[2].ends_with(" made 2 again 1"));
        assert!(lines[3].starts_with("frame 2 ") && lines[3].ends_with(" made 0 again 0"));
        assert!(lines[4].starts_with("piece t2-0 "));
        assert!(lines[5].starts_with("frame 3 ") && lines[5].ends_with(" made 1 again 1"));
        let write: u128 = [2, 3, 5]
            .iter()
            .map(|&i| lines[i].split(' ').nth(9).unwrap().parse::<u128>().unwrap())
            .sum();
        assert_eq!(
            lines[6],
            format!(
                "total frames 3 made 3 sent 1 unsent 3 again 2 decode 30 pad 60 encode 900 zlib 600 base64 150 write {write}"
            )
        );
        assert_eq!(lines.len(), 7, "the total is the last line");
        std::fs::remove_dir_all(path.parent().unwrap()).unwrap();
    }

    #[test]
    fn an_input_and_its_frame_say_when() {
        let (path, file) = bytes_file("when");
        let (_out, meter) = Out::new(Box::new(Shared::default()), None, Some(file));
        let before = now_ms();
        meter.input("key", None);
        meter.input("wheel", Some(1234));
        meter.begin_frame();
        meter.mark(2);
        meter.end_frame();
        meter.begin_frame();
        meter.end_frame();
        meter.total(0);
        let text = std::fs::read_to_string(&path).unwrap();
        let lines: Vec<Vec<&str>> = text.lines().map(|l| l.split(' ').collect()).collect();
        let ms = |i: usize, word: usize| lines[i][word].parse::<u128>().unwrap();
        // an input with no time of its own is taken now
        assert_eq!(lines[0][..2], ["input", "key"]);
        assert!(ms(0, 2) >= before);
        assert_eq!(lines[1], ["input", "wheel", "1234"]);
        // the frame's line, then when it was written, and the mark it stepped to
        assert_eq!(lines[2][..2], ["frame", "1"]);
        assert_eq!(
            (lines[3][0], lines[3][1], &lines[3][3..]),
            ("at", "1", &["mark", "2"][..])
        );
        assert!(ms(3, 2) >= ms(0, 2));
        // a frame that stepped nothing has no mark
        assert_eq!(lines[5].len(), 3, "{:?}", lines[5]);
        assert_eq!(lines[5][..2], ["at", "2"]);
        // the total counts frames, not these lines
        assert!(lines[6].join(" ").starts_with("total frames 2 made 0 "));
        std::fs::remove_dir_all(path.parent().unwrap()).unwrap();
    }

    #[test]
    fn without_a_bytes_file_the_counts_still_work() {
        let (_, meter) = Out::new(Box::new(Shared::default()), None, None);
        meter.begin_frame();
        meter.piece(&made("t-0", true));
        let frame = meter.end_frame();
        assert_eq!((frame.n, frame.made, frame.again), (1, 1, 1));
        meter.total(0);
    }

    #[test]
    fn bytes_file_gets_a_line_per_frame_and_rec_every_byte() {
        let dir = std::env::temp_dir().join(format!("stet-rs-out-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let (rec, bytes) = (dir.join("rec"), dir.join("bytes"));
        let (mut out, meter) = Out::new(
            Box::new(Shared::default()),
            Some(std::fs::File::create(&rec).unwrap()),
            Some(std::fs::File::create(&bytes).unwrap()),
        );
        meter.begin_frame();
        out.write_all(b"\x1b_Ga=T,;\x1b\\").unwrap();
        out.flush().unwrap();
        meter.end_frame();
        assert_eq!(std::fs::read(&rec).unwrap(), b"\x1b_Ga=T,;\x1b\\");
        let line = std::fs::read_to_string(&bytes).unwrap();
        assert!(
            line.starts_with("frame 1 bytes 10 transmits 1 ms "),
            "{line}"
        );
        assert!(line.ends_with('\n'));
        assert_eq!(line.lines().count(), 2, "{line}");
        std::fs::remove_dir_all(&dir).unwrap();
    }
}

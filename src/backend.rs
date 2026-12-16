//! A terminal backend that never clears the whole screen. Rex on iOS frees the
//! image data it was sent when it sees `ESC[2J`, and ratatui clears the screen
//! on every resize; here that becomes a wipe of each row instead.
use std::io::{self, Write};

use ratatui::backend::{Backend, ClearType, WindowSize};
use ratatui::buffer::Cell;
use ratatui::layout::{Position, Size};

/// Wraps a backend: everything is the backend's own, except `clear` and
/// `clear_region(ClearType::All)`.
pub struct NoClear<B> {
    inner: B,
    /// A size to report in place of the backend's, where there is no terminal
    /// to ask (tests).
    size: Option<Size>,
}

impl<B> NoClear<B> {
    pub fn new(inner: B) -> NoClear<B> {
        NoClear { inner, size: None }
    }

    /// A backend that reports `size`, whatever the terminal says.
    pub fn sized(inner: B, size: Size) -> NoClear<B> {
        NoClear {
            inner,
            size: Some(size),
        }
    }

    /// Changes the size a [`NoClear::sized`] backend reports.
    pub fn set_size(&mut self, size: Size) {
        self.size = Some(size);
    }
}

impl<B: Backend + Write> NoClear<B>
where
    B::Error: From<io::Error>,
{
    /// Empties every row, from the top: home, then erase the line and step
    /// down. There is no step after the last row, which would scroll.
    fn wipe(&mut self) -> Result<(), B::Error> {
        let rows = self.size()?.height;
        let mut seq = String::from("\x1b[0m\x1b[H");
        for row in 0..rows {
            seq.push_str("\x1b[2K");
            if row + 1 < rows {
                seq.push_str("\r\n");
            }
        }
        seq.push_str("\x1b[H");
        self.inner.write_all(seq.as_bytes())?;
        Write::flush(&mut self.inner)?;
        Ok(())
    }
}

/// For what stet writes itself, between frames: the escapes that delete images.
impl<B: Write> Write for NoClear<B> {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.inner.write(buf)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.inner.flush()
    }
}

impl<B: Backend + Write> Backend for NoClear<B>
where
    B::Error: From<io::Error>,
{
    type Error = B::Error;

    fn draw<'a, I>(&mut self, content: I) -> Result<(), Self::Error>
    where
        I: Iterator<Item = (u16, u16, &'a Cell)>,
    {
        self.inner.draw(content)
    }

    fn append_lines(&mut self, n: u16) -> Result<(), Self::Error> {
        self.inner.append_lines(n)
    }

    fn hide_cursor(&mut self) -> Result<(), Self::Error> {
        self.inner.hide_cursor()
    }

    fn show_cursor(&mut self) -> Result<(), Self::Error> {
        self.inner.show_cursor()
    }

    fn get_cursor_position(&mut self) -> Result<Position, Self::Error> {
        self.inner.get_cursor_position()
    }

    fn set_cursor_position<P: Into<Position>>(&mut self, position: P) -> Result<(), Self::Error> {
        self.inner.set_cursor_position(position)
    }

    fn clear(&mut self) -> Result<(), Self::Error> {
        self.wipe()
    }

    fn clear_region(&mut self, clear_type: ClearType) -> Result<(), Self::Error> {
        match clear_type {
            ClearType::All => self.wipe(),
            other => self.inner.clear_region(other),
        }
    }

    fn size(&self) -> Result<Size, Self::Error> {
        match self.size {
            Some(size) => Ok(size),
            None => self.inner.size(),
        }
    }

    fn window_size(&mut self) -> Result<WindowSize, Self::Error> {
        self.inner.window_size()
    }

    fn flush(&mut self) -> Result<(), Self::Error> {
        Backend::flush(&mut self.inner)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::out::Out;
    use crate::out::tests::Shared;
    use ratatui::Terminal;
    use ratatui::backend::{Backend, ClearType, CrosstermBackend};
    use ratatui::layout::Size;
    use ratatui::widgets::Paragraph;

    fn terminal(sink: &Shared, size: Size) -> Terminal<NoClear<CrosstermBackend<Out>>> {
        let (out, _) = Out::new(Box::new(sink.clone()), None, None);
        Terminal::new(NoClear::sized(CrosstermBackend::new(out), size)).unwrap()
    }

    fn count(hay: &[u8], needle: &[u8]) -> usize {
        hay.windows(needle.len()).filter(|w| w == &needle).count()
    }

    #[test]
    fn no_clear_on_resize() {
        let sink = Shared::default();
        let mut t = terminal(&sink, Size::new(80, 24));
        t.draw(|f| f.render_widget(Paragraph::new("first"), f.area()))
            .unwrap();
        assert_eq!(count(&sink.0.borrow(), b"\x1b[2K"), 0);
        t.backend_mut().set_size(Size::new(60, 20));
        t.draw(|f| f.render_widget(Paragraph::new("second"), f.area()))
            .unwrap();
        let bytes = sink.0.borrow().clone();
        assert_eq!(count(&bytes, b"\x1b[2J"), 0, "the screen was cleared");
        // the resize did wipe the rows, one by one: a shrink clears twice in ratatui
        assert_eq!(count(&bytes, b"\x1b[2K"), 40);
        assert!(count(&bytes, b"second") == 1);
    }

    #[test]
    fn clear_wipes_each_row_and_never_scrolls() {
        let sink = Shared::default();
        let (out, _) = Out::new(Box::new(sink.clone()), None, None);
        let mut b = NoClear::sized(CrosstermBackend::new(out), Size::new(10, 3));
        b.clear().unwrap();
        assert_eq!(
            &*sink.0.borrow(),
            b"\x1b[0m\x1b[H\x1b[2K\r\n\x1b[2K\r\n\x1b[2K\x1b[H"
        );
        sink.0.borrow_mut().clear();
        b.clear_region(ClearType::All).unwrap();
        assert_eq!(count(&sink.0.borrow(), b"\x1b[2K"), 3);
        assert_eq!(count(&sink.0.borrow(), b"\x1b[2J"), 0);
    }

    #[test]
    fn other_regions_are_the_backend_s() {
        let sink = Shared::default();
        let (out, _) = Out::new(Box::new(sink.clone()), None, None);
        let mut b = NoClear::sized(CrosstermBackend::new(out), Size::new(10, 3));
        b.clear_region(ClearType::CurrentLine).unwrap();
        assert_eq!(&*sink.0.borrow(), b"\x1b[2K");
    }
}

//! What the other threads tell the UI thread, on one channel.
use crate::render::Rendered;

#[derive(Debug)]
pub enum Msg {
    /// A key, a mouse event, a resize.
    Term(crossterm::event::Event),
    /// A page, an error or the end of a job, from the render thread.
    Rendered(Rendered),
    /// The document changed on disk, as the watch saw at this time.
    FileChanged(std::time::Instant),
    /// A style, a font or the config file changed on disk, as the watch of
    /// the config folder saw at this time.
    StyleChanged(std::time::Instant),
    /// The PDF asked for is open on the reader's device, or why it is not.
    Pdf(Result<(), String>),
}

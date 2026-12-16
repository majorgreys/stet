//! The UI thread: startup, the event loop, and what the keys and the mouse
//! do. The document's rows are shown top-down, each as its typeset images once
//! they exist, and as its text, dimmed, until then (`draw.rs`).
use std::collections::{HashMap, HashSet, VecDeque};
use std::io::{self, Write};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::time::{Duration, Instant};
use std::{panic, thread};

use crossterm::event::{
    self, DisableBracketedPaste, DisableMouseCapture, EnableBracketedPaste, EnableMouseCapture,
    Event,
};
use crossterm::terminal::{
    self, BeginSynchronizedUpdate, EndSynchronizedUpdate, EnterAlternateScreen,
    LeaveAlternateScreen, disable_raw_mode, enable_raw_mode,
};
use crossterm::{cursor, execute, queue};
use ratatui::Terminal;
use ratatui::backend::CrosstermBackend;
use ratatui_image::picker::{Picker, ProtocolType};

use crate::backend::NoClear;
use crate::cache::tiles_dir;
use crate::cli::Args;
use crate::diagram;
use crate::doc::Block;
use crate::draw::{self, BAR, Ink};
use crate::images::Images;
use crate::input::{self, Clicks, Mode};
use crate::log::log;
use crate::msg::Msg;
use crate::out::{self, Meter, Out};
use crate::page::{Budgets, Device, page_size};
use crate::render::Renderer;
use crate::review::Review;
use crate::rex::Cli;
use crate::style::{self, Dirs, Resolved, Style};
use crate::typeset::{Row, Settings, Typesetter};
use crate::view::View;
use crate::watch::{watch, watch_config};

mod bar;
mod keys;
mod pdf;
mod rows;
#[cfg(test)]
mod testing;

pub use rows::{load, unique_ids};

/// How long a status line stays in the bar.
const STATUS: Duration = Duration::from_secs(3);

type Term = Terminal<NoClear<CrosstermBackend<Out>>>;

struct App {
    /// To the UI thread, for the thread that makes a PDF.
    tx: Option<std::sync::mpsc::Sender<Msg>>,
    /// A PDF is being made.
    pdf_making: bool,
    /// Sends quotes and notes to the agent's pane.
    review: Review,
    /// The ids of the blocks that have a quote or a note.
    noted: HashSet<String>,
    /// The document, read again when it changes.
    file: PathBuf,
    /// The ids of the blocks that were new when the file was last read.
    changed: HashSet<String>,
    /// The ids of the last whole document, while the one shown is shorter
    /// and so may be half of one: the next reading is marked against these.
    whole: Option<Vec<String>>,
    blocks: Vec<Block>,
    dir: PathBuf,
    renderer: Renderer,
    picker: Picker,
    meter: Meter,
    budgets: Budgets,
    images: Images,
    /// The pane in cells.
    size: (u16, u16),
    /// A cell in pixels, once the terminal says.
    cell: Option<(u16, u16)>,
    /// The cell size is to be asked for (again).
    want_cell: bool,
    /// Ask Rex which device shows the pane, before the page is next sized:
    /// at start, and after a resize that changes the pane's columns or its
    /// cells, as a move to another device does. The phone's keyboard changes
    /// only the lines, and is not asked about.
    want_device: bool,
    /// The phone's client, while the phone shows the pane: whose keyboard
    /// is hidden after a tap and shown for a line to type.
    client: Option<String>,
    typesetter: Option<Typesetter>,
    /// The style the pages are drawn in.
    style: Arc<Style>,
    /// `--style`, and `STET_STYLE` as it was at startup: with the config
    /// file, what the style is chosen by.
    style_flag: Option<String>,
    env_style: Option<String>,
    /// What is wrong with the style asked for, while it is broken: the bar
    /// says it whenever it has no status to say.
    style_error: Option<String>,
    /// Where the user's styles, fonts and config file are.
    dirs: Dirs,
    /// The rows' pictures (diagrams and image files), by the paths their pages
    /// name: every job carries them.
    files: HashMap<String, Vec<u8>>,
    /// The page's rows as they are typeset, and as they are shown: row for
    /// row the same.
    rows: Vec<Row>,
    view: View,
    /// The current render: answers of older ones are dropped.
    generation: u64,
    /// Jobs of this generation still out, the bar's not counted.
    pending: usize,
    /// Every job sent and not yet done, oldest first, as the render thread
    /// runs them: `true` for a bar's, whose end is not the rows'.
    in_flight: VecDeque<bool>,
    /// Keys typeset again as an error row.
    retried: HashSet<String>,
    /// The time this generation's jobs took.
    ms: f64,
    /// When the change of the file this generation typesets was seen, and
    /// when its last page came: `retypeset MS` is the time between them.
    since: Option<Instant>,
    last_page: Option<Instant>,
    /// What the keys go to: the page, a note or a search being typed.
    mode: Mode,
    clicks: Clicks,
    /// The last search and whether it ran backwards, for `n` and `N`.
    search: Option<(String, bool)>,
    /// The phone's bar: the image of each look made, by key; the looks asked
    /// of the render thread; and the bar's images in the terminal.
    bars: HashMap<String, PathBuf>,
    bar_asked: HashSet<String>,
    bar_images: Images,
    /// The style's colours for the terminal's cells: the selection bar's,
    /// and the phone's paper.
    ink: Ink,
    status: String,
    /// When the status leaves the bar.
    status_until: Option<Instant>,
    /// What the images last had to complain of: said once, not every frame.
    trouble: Option<&'static str>,
    dirty: bool,
    /// The marker's colour, 0 to 3, with `STET_MARK=1`: a cell at the pane's
    /// top left that a screen recording can see step.
    mark: Option<u8>,
    /// An input was taken since the last frame: the next frame steps the marker.
    mark_due: bool,
}

/// The marker's four colours, in the order it steps through them: none of
/// them is a colour of a typeset page.
pub(crate) const MARKS: [(u8, u8, u8); 4] = [(255, 0, 0), (0, 255, 0), (0, 0, 255), (255, 255, 0)];

/// The marker cell as bytes for the terminal: the pane's top left cell a
/// solid block of `rgb`, the cursor and the colours left as they were.
fn mark_bytes((r, g, b): (u8, u8, u8)) -> String {
    format!("\x1b7\x1b[1;1H\x1b[38;2;{r};{g};{b};48;2;{r};{g};{b}m█\x1b[0m\x1b8")
}

/// The kind of an input, as `STET_BYTES` names it; `None` for the mouse
/// only moving, which is no input.
fn input_kind(ev: &Event) -> Option<&'static str> {
    use crossterm::event::MouseEventKind as M;
    Some(match ev {
        Event::Key(_) => "key",
        Event::Resize(..) => "resize",
        Event::Mouse(m) => match m.kind {
            M::ScrollUp | M::ScrollDown | M::ScrollLeft | M::ScrollRight => "wheel",
            M::Moved => return None,
            _ => "mouse",
        },
        _ => "other",
    })
}

/// Is a line being typed: a note or a search?
fn typing(mode: &Mode) -> bool {
    !matches!(mode, Mode::Normal { .. })
}

/// Shows `args.file` until `q`.
pub fn run(args: Args) -> io::Result<()> {
    let (tx, rx) = mpsc::channel();
    // Before the file is read: a change between the two is not missed.
    watch(&args.file, tx.clone());
    // Before the terminal is taken: a file that cannot be read is said plainly.
    let blocks = load(&args.file).map_err(io::Error::other)?;
    log("start");
    let (budgets, bad_budgets) = Budgets::from_env();
    hook_panics();
    enable_raw_mode()?;
    let result = (|| {
        execute!(
            io::stdout(),
            EnterAlternateScreen,
            EnableMouseCapture,
            // a paste comes as one event, not as keys: its newlines must
            // not send a note and run the rest as keys of the page
            EnableBracketedPaste
        )?;
        // Asks the terminal on stdin, so before anything else reads it.
        let mut picker = Picker::from_query_stdio().unwrap_or_else(|_| Picker::halfblocks());
        picker.set_protocol_type(ProtocolType::Kitty);
        // Rex inflates them, and the link to a phone is what there is least of.
        picker.set_kitty_compression(true);
        let (out, meter) = Out::stdout();
        let mut terminal = Terminal::new(NoClear::new(CrosstermBackend::new(out)))?;
        read_events(tx.clone());
        let review = Review::new(&args.file, args.agent, Arc::new(Cli));
        let styles = tx.clone();
        let renderer = Renderer::spawn(tx.clone());
        let mut app = App::new(review, args.file, blocks, renderer, picker, meter, budgets);
        app.tx = Some(tx);
        if !bad_budgets.is_empty() {
            app.say(&bad_budgets.join("; "));
        }
        app.style_flag = args.style;
        app.env_style = std::env::var("STET_STYLE").ok();
        app.mark = (std::env::var("STET_MARK").as_deref() == Ok("1")).then_some(0);
        // Before the style is read: a save between the two is not missed.
        watch_config(&app.dirs.config, styles);
        app.restyle(terminal.backend_mut());
        let result = app.run(&mut terminal, &rx);
        // Leave nothing in the terminal's image store.
        let backend = terminal.backend_mut();
        app.images.retain(&|_| false, backend);
        app.forget_bars(backend);
        let _ = Write::flush(backend);
        // Quit, not killed and not a panic: STET_BYTES ends with the total.
        app.meter
            .total(app.images.unsent_count() + app.bar_images.unsent_count());
        result
    })();
    restore();
    result
}

/// The terminal as it was. Safe to call twice.
fn restore() {
    let _ = execute!(
        io::stdout(),
        DisableBracketedPaste,
        DisableMouseCapture,
        LeaveAlternateScreen,
        cursor::Show
    );
    let _ = disable_raw_mode();
}

/// A panic is written to the log. One that ends stet also gives the terminal
/// back and is printed; one on another thread (the render thread catches its
/// own) must not scribble on the screen, and neither must one that `diagram`
/// catches.
fn hook_panics() {
    let default = panic::take_hook();
    panic::set_hook(Box::new(move |info| {
        log(&format!("panic {info}"));
        // one caught while a diagram is drawn is that diagram's error row;
        // one that cannot get that far ends stet
        if thread::current().name() == Some("main") && !diagram::catches_panic() {
            restore();
            default(info);
        }
    }));
}

/// Keys, the mouse and resizes, to the one channel.
fn read_events(tx: Sender<Msg>) {
    let _ = thread::Builder::new()
        .name("stet-input".into())
        .spawn(move || {
            while let Ok(ev) = event::read() {
                out::stamp_input();
                if tx.send(Msg::Term(ev)).is_err() {
                    break;
                }
            }
        });
}

impl App {
    fn new(
        review: Review,
        file: PathBuf,
        blocks: Vec<Block>,
        renderer: Renderer,
        picker: Picker,
        meter: Meter,
        budgets: Budgets,
    ) -> App {
        let dark = Settings::from_env(0, 0, 1.0).dark;
        let style = style::builtin("house").expect("house is built in");
        App {
            tx: None,
            pdf_making: false,
            noted: review.load_noted(),
            review,
            file,
            changed: HashSet::new(),
            whole: None,
            blocks,
            dir: tiles_dir(),
            renderer,
            picker,
            meter,
            budgets,
            images: Images::new(budgets.all),
            size: (0, 0),
            cell: None,
            want_cell: true,
            want_device: true,
            client: None,
            typesetter: None,
            ink: Ink::of(style.colours(dark)),
            bars: HashMap::new(),
            bar_asked: HashSet::new(),
            bar_images: bar::bar_images(),
            style,
            style_flag: None,
            env_style: None,
            style_error: None,
            dirs: Dirs::from_env(),
            files: HashMap::new(),
            rows: Vec::new(),
            view: View::new((0, 0), 0, 0),
            generation: 0,
            pending: 0,
            in_flight: VecDeque::new(),
            retried: HashSet::new(),
            ms: 0.0,
            since: None,
            last_page: None,
            mode: Mode::default(),
            clicks: Clicks::default(),
            search: None,
            status: String::new(),
            status_until: None,
            trouble: None,
            dirty: true,
            mark: None,
            mark_due: false,
        }
    }

    fn run(&mut self, terminal: &mut Term, rx: &Receiver<Msg>) -> io::Result<()> {
        loop {
            self.tick(Instant::now());
            terminal.autoresize()?;
            let size = terminal.size()?;
            if self.size != (size.width, size.height) {
                self.resized((size.width, size.height));
            }
            if self.want_cell {
                self.ask_cell(terminal.backend_mut());
            }
            if self.dirty {
                self.dirty = false;
                self.draw(terminal)?;
            }
            // Until the terminal gives its cell size, ask every 100 ms; and
            // wake to take a status off the bar.
            let cell = self.want_cell.then_some(Duration::from_millis(100));
            let status = self
                .status_until
                .map(|t| t.saturating_duration_since(Instant::now()));
            let wait = match (cell, status) {
                (Some(a), Some(b)) => Some(a.min(b)),
                (a, b) => a.or(b),
            };
            let first = match wait {
                Some(wait) => match rx.recv_timeout(wait) {
                    Ok(msg) => Some(msg),
                    Err(RecvTimeoutError::Timeout) => None,
                    Err(RecvTimeoutError::Disconnected) => return Ok(()),
                },
                None => match rx.recv() {
                    Ok(msg) => Some(msg),
                    Err(_) => return Ok(()),
                },
            };
            let mut msgs: Vec<Msg> = first.into_iter().collect();
            msgs.extend(rx.try_iter());
            for msg in msgs {
                if self.handle(msg, terminal.backend_mut()) {
                    return Ok(());
                }
            }
        }
    }

    /// True to quit.
    fn handle(&mut self, msg: Msg, out: &mut dyn Write) -> bool {
        match &msg {
            Msg::Term(ev) => {
                // every event has a time waiting, the mouse's moves too
                let read_at = out::take_input_time();
                if let Some(kind) = input_kind(ev) {
                    self.meter.input(kind, read_at);
                    self.mark_due = true;
                }
            }
            // a change on disk is answered as an input is
            Msg::FileChanged(_) | Msg::StyleChanged(_) => {
                self.meter.input("file", None);
                self.mark_due = true;
            }
            Msg::Rendered(_) | Msg::Pdf(_) => {}
        }
        match msg {
            // The cell size may have changed with the pane, or alone.
            Msg::Term(Event::Resize(..)) => {
                self.want_cell = true;
                self.dirty = true;
            }
            Msg::Term(Event::Paste(text)) => self.paste(&text),
            Msg::Term(ev) => {
                let pending = self.mode.clone();
                let typing = typing(&self.mode);
                let action = input::action(&ev, &mut self.mode);
                // the mouse only moving asks for nothing: no frame for it
                self.dirty |= action.is_some() || self.mode != pending;
                let quit = action.is_some_and(|a| self.act(a));
                let tapped = matches!(action, Some(input::Action::Release { .. }));
                self.keyboard(typing, tapped);
                return quit;
            }
            Msg::FileChanged(seen) => self.reload(seen, out),
            Msg::StyleChanged(seen) => {
                let generation = self.generation;
                self.restyle(out);
                if self.generation != generation {
                    self.timed_from(seen);
                }
            }
            Msg::Rendered(r) => self.rendered(r, out),
            Msg::Pdf(made) => self.pdf_done(made),
        }
        false
    }

    /// On the phone, the keyboard follows the line being typed: up when one
    /// opens, down when it closes, and down after a tap that leaves none
    /// open, as Rex brought it up for the tap. `typing` is whether a line
    /// was being typed before.
    fn keyboard(&self, typing: bool, tapped: bool) {
        let Some(client) = self.client.as_deref() else {
            return;
        };
        if self.view.device() != Device::Phone {
            return;
        }
        match (typing, self::typing(&self.mode)) {
            (false, true) => self.review.keyboard(client, true),
            (true, false) => self.review.keyboard(client, false),
            (false, false) if tapped => self.review.keyboard(client, false),
            _ => {}
        }
    }

    // ---- the pane ----

    /// The lines of the pane the page has: all but the bar's.
    fn page_lines(&self) -> u16 {
        self.size.1.saturating_sub(BAR)
    }

    fn resized(&mut self, size: (u16, u16)) {
        self.want_device |= size.0 != self.size.0;
        self.size = size;
        self.view.resize(
            self.cell.unwrap_or_default(),
            size.0,
            self.page_lines(),
            self.view.device(),
        );
        if self.view.rows().is_empty() {
            self.build(None);
        }
        self.want_cell = true;
        self.dirty = true;
    }

    /// Asks the terminal for its size in pixels. Once it has one, the page is
    /// sized for it, and typeset if that changed anything.
    fn ask_cell(&mut self, out: &mut dyn Write) {
        let Ok(ws) = terminal::window_size() else {
            return;
        };
        if ws.width == 0 || ws.height == 0 || ws.columns == 0 || ws.rows == 0 {
            return;
        }
        let cell = (ws.width / ws.columns, ws.height / ws.rows);
        if cell.0 == 0 || cell.1 == 0 {
            return;
        }
        self.want_cell = false;
        self.sized(cell, out);
    }

    /// The terminal's cells are `cell` pixels: the page is sized for them on
    /// the device that shows the pane, asked of Rex first when a resize may
    /// have moved it, and typeset if that changed anything.
    fn sized(&mut self, cell: (u16, u16), out: &mut dyn Write) {
        let mut device = self.view.device();
        if self.want_device || self.cell != Some(cell) {
            self.want_device = false;
            (device, self.client) = self.review.device();
        }
        if device != self.view.device() {
            log(&format!("device {device:?}"));
        }
        if self.cell != Some(cell) {
            self.cell = Some(cell);
            self.picker.set_font_size(cell.into());
            log(&format!("cell {} {}", cell.0, cell.1));
            // Every image was padded to the old cells.
            self.images.retain(&|_| false, out);
            self.forget_bars(out);
        }
        self.view
            .resize(cell, self.size.0, self.page_lines(), device);
        let (w, split_h, scale) =
            page_size(self.size.0, self.size.1, cell, device, self.budgets.one);
        let settings = Settings::for_device(w, split_h, scale, device);
        if self.typesetter.as_ref().map(Typesetter::settings) != Some(&settings) {
            self.typeset(settings, out);
        }
        self.dirty = true;
    }

    // ---- the style ----

    /// The style asked for, by the flag, the environment and the config file
    /// as it is now. What the config file has that is not read is logged.
    fn chosen(&self, dirs: &Dirs) -> Resolved {
        let config = match std::fs::read_to_string(dirs.config_file()) {
            Ok(text) => {
                let (name, ignored) = style::config_style(&text);
                ignored.iter().for_each(|line| log(line));
                name
            }
            // no config file is the usual case
            Err(e) if e.kind() == io::ErrorKind::NotFound => None,
            Err(e) => {
                log(&format!("config: {e}"));
                None
            }
        };
        let name = style::choose(
            self.style_flag.as_deref(),
            self.env_style.as_deref(),
            config.as_deref(),
        );
        style::resolve(&name, dirs)
    }

    /// Chooses the style again, as the flag, the environment at startup and
    /// the files are now: at startup, and when a style, a font or the config
    /// file is saved. A style that is the one in use typesets nothing; what
    /// there is to say of the one asked for is said each time.
    fn restyle(&mut self, out: &mut dyn Write) {
        let chosen = self.chosen(&self.dirs);
        self.set_style(chosen, out);
    }

    /// The pages are drawn in `r.style` from now on, and typeset again if that
    /// is not the style they are in. What `r` has to say goes to the bar: a
    /// broken style's error stays there until a style that is not broken is
    /// set; a user file named as a built-in is said if there is nothing else.
    fn set_style(&mut self, r: Resolved, out: &mut dyn Write) {
        r.notes.iter().for_each(|note| log(note));
        // the last error is no longer what is wrong, if anything is
        if self.style_error.as_deref() == Some(self.status.as_str()) {
            self.unsay();
        }
        match &r.said {
            Some(said) => self.say(said),
            None if !r.notes.is_empty() => self.say(&r.notes.join("; ")),
            None => {}
        }
        self.style_error = r.said.filter(|_| r.broken);
        let dark = Settings::from_env(0, 0, 1.0).dark;
        self.ink = Ink::of(r.style.colours(dark));
        let same = r.style.hash == self.style.hash;
        self.style = r.style;
        if let (false, Some(settings)) = (same, self.typesetter.as_ref().map(|t| *t.settings())) {
            self.typeset(settings, out);
        }
        self.dirty = true;
    }

    // ---- the bar ----

    /// What the bar says on the page: the status, or else what is wrong with
    /// the style, or else nothing, which leaves it to the key hints.
    pub(super) fn bar(&self) -> &str {
        match (self.status.is_empty(), &self.style_error) {
            (true, Some(error)) => error,
            _ => &self.status,
        }
    }

    /// Puts `status` in the bar, for 3 s.
    fn say(&mut self, status: &str) {
        self.say_at(status, Instant::now());
    }

    fn say_at(&mut self, status: &str, now: Instant) {
        if self.status != status {
            self.status = status.to_string();
            log(&format!("status {status}"));
        }
        self.status_until = Some(now + STATUS);
        self.dirty = true;
    }

    /// Takes the status off the bar.
    fn unsay(&mut self) {
        if !self.status.is_empty() {
            self.status.clear();
            self.dirty = true;
        }
        self.status_until = None;
    }

    /// The time is `now`: a status that has had its 3 s goes.
    fn tick(&mut self, now: Instant) {
        if self.status_until.is_some_and(|t| t <= now) {
            self.unsay();
        }
    }

    // ---- drawing ----

    /// One frame, sent as one synchronized update (DEC 2026): the terminal
    /// shows none of it until all of it is there, so a scroll that rewrites
    /// many placeholder lines is never seen half done. The end is written
    /// whatever became of the frame.
    fn draw(&mut self, terminal: &mut Term) -> io::Result<()> {
        queue!(terminal.backend_mut(), BeginSynchronizedUpdate)?;
        let drawn = self.draw_frame(terminal);
        let end = queue!(terminal.backend_mut(), EndSynchronizedUpdate)
            .and_then(|()| io::Write::flush(terminal.backend_mut()));
        drawn.and(end)
    }

    /// The marker's colour for the frame now starting, with `STET_MARK`: the
    /// next one when an input was taken since the last frame, which the
    /// frame's `at` line then says; the same one in a frame drawn for
    /// anything else.
    fn step_mark(&mut self, out: &mut dyn Write) -> Option<u8> {
        let due = std::mem::take(&mut self.mark_due);
        let colour = self.mark?;
        if !due {
            return Some(colour);
        }
        let next = (colour + 1) % MARKS.len() as u8;
        self.mark = Some(next);
        self.meter.mark(next);
        // Ahead of the frame's images, which are sent before its cells: the
        // marker reaches the screen as the answer starts to, not once all of
        // it has. The frame's own cells paint it again.
        let _ = out.write_all(mark_bytes(MARKS[usize::from(next)]).as_bytes());
        let _ = out.flush();
        Some(next)
    }

    fn draw_frame(&mut self, terminal: &mut Term) -> io::Result<()> {
        let vh = usize::from(self.page_lines());
        let top = self.view.top() as usize;
        // The frame's time includes reading and encoding the images it needs.
        self.meter.begin_frame();
        let mark = self.step_mark(terminal.backend_mut());
        // the bar's image, asked for or made, before the page's pieces
        let shown = self.bar_shown();
        let placed = draw::placed(&self.view);
        if let Some(cell) = self.cell {
            // Pieces near the screen get their images; those furthest from it
            // lose theirs when the terminal would hold too much.
            let cols = self.view.page_cols();
            let out = terminal.backend_mut();
            let trouble = self
                .images
                .window(&placed, top, vh, cols, cell, &self.picker, out);
            let trouble = if trouble.over_budget {
                Some("images near the screen are over the budget")
            } else if trouble.unreadable {
                Some("could not read an image")
            } else {
                None
            };
            // said when it starts, not again every frame it lasts
            if trouble != self.trouble {
                self.trouble = trouble;
                if let Some(status) = trouble {
                    if self.status != status {
                        self.status = status.to_string();
                        log(&format!("status {status}"));
                    }
                    self.status_until = Some(Instant::now() + STATUS);
                }
            }
        }

        // What making this frame's images cost, before the frame's line.
        for made in self
            .bar_images
            .take_made()
            .iter()
            .chain(&self.images.take_made())
        {
            self.meter.piece(made);
        }

        let (view, images) = (&self.view, &self.images);
        let (mode, status, ink) = (&self.mode, self.bar(), self.ink);
        let bar = shown
            .as_ref()
            .and_then(|b| Some((self.bar_images.get(&b.name)?, b.x)));
        // the pieces whose images this frame draws
        let mut drawn: Vec<&str> = Vec::new();
        terminal.draw(|f| {
            drawn = draw::frame(f, view, images, &placed, mode, status, ink, bar);
            if let Some(colour) = mark {
                draw::mark(f, MARKS[usize::from(colour)]);
            }
        })?;
        if let Some(b) = &shown {
            self.bar_images.sent(&b.name);
        }
        // Their transmits are in this frame: the log says so before it ends.
        let drawn: Vec<String> = drawn.into_iter().map(str::to_string).collect();
        drop(placed);
        for name in &drawn {
            self.images.sent(name);
        }
        self.meter.end_frame();
        // Nothing is typeset before the cell size is known, so that is pending too.
        if self.pending == 0 && self.cell.is_some() && !self.want_cell {
            log("idle");
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::testing::*;
    use crate::out::tests::Shared;
    use crate::style::resolve;
    use crate::style::testing::{dirs, put};
    use ratatui::layout::Size;
    use ratatui::style::Color;

    const BEGIN: &[u8] = b"\x1b[?2026h";
    const END: &[u8] = b"\x1b[?2026l";

    fn at(hay: &[u8], needle: &[u8]) -> Option<usize> {
        hay.windows(needle.len()).position(|w| w == needle)
    }

    fn sink_term(sink: &Shared, lines: u16) -> Term {
        let (out, _) = Out::new(Box::new(sink.clone()), None, None);
        let backend = NoClear::sized(CrosstermBackend::new(out), Size::new(40, lines + BAR));
        Terminal::new(backend).unwrap()
    }

    /// A frame is one synchronized update: the terminal shows none of it
    /// until all of it is there.
    #[test]
    fn a_frame_is_one_synchronized_update() {
        let (mut app, _rx) = app(DOC, 12, None);
        let sink = Shared::default();
        let mut term = sink_term(&sink, 12);
        app.draw(&mut term).unwrap();
        let bytes = sink.0.borrow().clone();
        assert!(bytes.starts_with(BEGIN), "{bytes:?}");
        assert!(bytes.ends_with(END), "{bytes:?}");
        assert_eq!(
            bytes.windows(BEGIN.len()).filter(|w| *w == BEGIN).count(),
            1
        );
    }

    /// What the frame does to images, the deletes before it is drawn, is in the pair.
    #[test]
    fn an_image_delete_is_inside_the_update() {
        let (mut app, _rx) = app(DOC, 12, None);
        let dir = temp_dir("sync");
        let path = dir.join("a.png");
        image::RgbaImage::from_pixel(160, 70, image::Rgba([1, 2, 3, 255]))
            .save(&path)
            .unwrap();
        let cell = (16, 35);
        let mut picker = Picker::halfblocks();
        picker.set_protocol_type(ProtocolType::Kitty);
        picker.set_font_size(cell.into());
        app.picker = picker;
        app.cell = Some(cell);
        // over its budget, with an image the terminal holds that no row wants
        app.images = Images::new(0);
        assert!(app.images.show("gone-0", &path, 10, cell, &app.picker));
        app.images.sent("gone-0");
        let sink = Shared::default();
        let mut term = sink_term(&sink, 12);
        app.draw(&mut term).unwrap();
        let bytes = sink.0.borrow().clone();
        let delete = at(&bytes, b"\x1b_Ga=d,d=I,i=").expect("the image was deleted");
        assert_eq!(at(&bytes, BEGIN), Some(0));
        assert!(delete >= BEGIN.len() && delete < bytes.len() - END.len());
        assert!(bytes.ends_with(END));
    }

    #[test]
    fn status_lasts_3s() {
        let (mut app, _rx) = app(DOC, 12, None);
        let t0 = Instant::now();
        app.say_at("search wrapped", t0);
        app.dirty = false;
        app.tick(t0 + Duration::from_millis(2900));
        assert_eq!(app.status, "search wrapped");
        assert!(!app.dirty);
        app.tick(t0 + Duration::from_secs(3));
        assert_eq!(app.status, "");
        assert!(app.dirty && app.status_until.is_none());
        // said again, it has 3 s more
        app.say_at("search wrapped", t0);
        app.say_at("search wrapped", t0 + Duration::from_secs(2));
        app.tick(t0 + Duration::from_secs(4));
        assert_eq!(app.status, "search wrapped");
        app.tick(t0 + Duration::from_secs(5));
        assert_eq!(app.status, "");
    }

    /// The selection bar and the lit outline are in the style's accent, for
    /// the mode; the phone's paper is its page, and what is drawn on it is
    /// muted.
    #[test]
    fn the_accent_is_the_styles() {
        let (app, _rx) = app(DOC, 12, None);
        let dark = Settings::from_env(0, 0, 1.0).dark;
        let house = style::builtin("house").unwrap();
        let colours = house.colours(dark);
        assert_eq!(app.ink.accent, draw::colour(&colours.accent));
        assert_ne!(app.ink.accent, Color::Reset);
        assert_eq!(app.ink.paper, draw::colour(&colours.page));
        assert_eq!(app.ink.muted, draw::colour(&colours.muted));
        assert_ne!(app.ink.paper, Color::Reset);
        assert_eq!(app.style.name, "house");
    }

    /// The app as it is once the terminal has said its cell size: with a
    /// typesetter, and images written to a folder of the test's.
    /// A resize, as the terminal tells it.
    fn resize(app: &mut App, cols: u16, lines: u16) {
        let ev = Msg::Term(Event::Resize(cols, lines));
        assert!(!app.handle(ev, &mut io::sink()));
        app.resized((cols, lines));
    }

    /// The width, the margin and the device the page is set for.
    fn set_for(app: &App) -> (u32, bool, Device) {
        let s = app.typesetter.as_ref().unwrap().settings();
        (s.w, s.margin, app.view.device())
    }

    /// The body size the page is set at, px. The tests run with no `STET_SIZE`.
    fn body_size(app: &App) -> f64 {
        app.typesetter.as_ref().unwrap().settings().size
    }

    #[test]
    fn the_marker_steps_with_the_first_frame_after_an_input() {
        let (mut app, _rx) = shown_by(DOC, 19, &["phone"]);
        let mut sent: Vec<u8> = Vec::new();
        // without STET_MARK there is no marker, whatever is typed
        assert!(!key(&mut app, KeyCode::Char('j')));
        assert_eq!(app.step_mark(&mut sent), None);
        // with it: red to start with, and a frame no input caused keeps it
        app.mark = Some(0);
        assert_eq!(app.step_mark(&mut sent), Some(0));
        // an input, then its frame: green; the frames after it stay green
        assert!(!key(&mut app, KeyCode::Char('j')));
        assert_eq!(app.step_mark(&mut sent), Some(1));
        assert_eq!(app.step_mark(&mut sent), Some(1));
        // two inputs before one frame are one step
        assert!(!key(&mut app, KeyCode::Char('j')));
        assert!(!key(&mut app, KeyCode::Char('k')));
        assert_eq!(app.step_mark(&mut sent), Some(2));
        // and round again: yellow, red, green
        let mut seen = Vec::new();
        for _ in 0..3 {
            assert!(!key(&mut app, KeyCode::Char('j')));
            seen.push(app.step_mark(&mut sent));
        }
        assert_eq!(seen, [Some(3), Some(0), Some(1)]);
        // each step was written at once, ahead of its frame: five of them
        let sent = String::from_utf8(sent).unwrap();
        assert_eq!(sent.matches('█').count(), 5, "{sent:?}");
        assert!(sent.starts_with("\x1b7\x1b[1;1H\x1b[38;2;0;255;0;48;2;0;255;0m█\x1b[0m\x1b8"));
    }

    #[test]
    fn inputs_are_named_by_their_kind() {
        use crossterm::event::{KeyEvent, KeyModifiers, MouseEvent, MouseEventKind};
        let mouse = |kind| {
            Event::Mouse(MouseEvent {
                kind,
                column: 0,
                row: 0,
                modifiers: KeyModifiers::NONE,
            })
        };
        let key = Event::Key(KeyEvent::new(KeyCode::Char('j'), KeyModifiers::NONE));
        assert_eq!(input_kind(&key), Some("key"));
        assert_eq!(
            input_kind(&mouse(MouseEventKind::ScrollDown)),
            Some("wheel")
        );
        assert_eq!(
            input_kind(&mouse(MouseEventKind::Down(
                crossterm::event::MouseButton::Left
            ))),
            Some("mouse")
        );
        assert_eq!(input_kind(&mouse(MouseEventKind::Moved)), None);
        assert_eq!(input_kind(&Event::Resize(80, 24)), Some("resize"));
        assert_eq!(input_kind(&Event::FocusGained), Some("other"));
    }

    const PHONE_CELL: (u16, u16) = (25, 55);
    const MAC_CELL: (u16, u16) = (16, 35);

    #[test]
    fn opened_on_the_phone_the_first_page_is_the_phones() {
        let (mut app, _rx) = shown_by(DOC, 19, &["phone"]);
        resize(&mut app, 44, 19);
        app.sized(PHONE_CELL, &mut io::sink());
        // 42 columns of 25 px at scale 2, and no margin of its own
        assert_eq!(set_for(&app), (525, false, Device::Phone));
        assert_eq!(body_size(&app), 26.0);
        assert_eq!(app.view.page_cols(), 42);
    }

    #[test]
    fn the_page_follows_the_pane_from_device_to_device() {
        let (mut app, _rx) = shown_by(DOC, 19, &["mac", "phone", "mac"]);
        resize(&mut app, 192, 60);
        app.sized(MAC_CELL, &mut io::sink());
        // 189 columns of 16 px at scale 2
        assert_eq!(set_for(&app), (1512, true, Device::Mac));
        assert_eq!(body_size(&app), 18.0);
        // the changed marks are kept across the moves
        let id = app.view.rows()[2].id.clone();
        app.changed = HashSet::from([id.clone()]);
        app.view.set_changed(&app.changed);
        let generation = app.generation;
        resize(&mut app, 44, 36);
        app.sized(PHONE_CELL, &mut io::sink());
        assert_eq!(set_for(&app), (525, false, Device::Phone));
        assert_eq!(body_size(&app), 26.0);
        assert!(app.generation > generation, "typeset for the phone");
        assert!(app.view.marks(2).0);
        resize(&mut app, 192, 60);
        app.sized(MAC_CELL, &mut io::sink());
        assert_eq!(set_for(&app), (1512, true, Device::Mac));
        assert_eq!(body_size(&app), 18.0);
        assert!(app.view.marks(2).0);
        // with no new columns or cells, nothing is asked or typeset
        let generation = app.generation;
        app.sized(MAC_CELL, &mut io::sink());
        assert_eq!(app.generation, generation);
    }

    /// The `rex` runs the app's review has made.
    fn rex_runs(app: &App) -> usize {
        app.review.rex_runs()
    }

    #[test]
    fn the_keyboard_on_the_phone_asks_rex_nothing_and_typesets_nothing() {
        let (mut app, _rx) = shown_by(DOC, 36, &["phone"]);
        resize(&mut app, 44, 36);
        app.sized(PHONE_CELL, &mut io::sink());
        assert_eq!(set_for(&app), (525, false, Device::Phone));
        let (runs, generation) = (rex_runs(&app), app.generation);
        // the keyboard comes up: half the lines, the same columns and cells
        resize(&mut app, 44, 18);
        app.sized(PHONE_CELL, &mut io::sink());
        resize(&mut app, 44, 36);
        app.sized(PHONE_CELL, &mut io::sink());
        assert_eq!(rex_runs(&app), runs);
        assert_eq!(app.generation, generation);
        // the columns change: Rex is asked again
        resize(&mut app, 45, 36);
        app.sized(PHONE_CELL, &mut io::sink());
        assert!(rex_runs(&app) > runs);
    }

    #[test]
    fn a_move_to_the_phone_is_seen_by_its_columns_or_its_cells() {
        let (mut app, _rx) = shown_by(DOC, 60, &["mac", "phone"]);
        resize(&mut app, 192, 60);
        app.sized((16, 35), &mut io::sink());
        assert_eq!(app.view.device(), Device::Mac);
        // the phone shows it: 44 columns of its cells
        resize(&mut app, 44, 36);
        app.sized(PHONE_CELL, &mut io::sink());
        assert_eq!(set_for(&app), (525, false, Device::Phone));
        // a new cell size alone is asked about too
        let (mut app, _rx) = shown_by(DOC, 36, &["mac", "phone"]);
        resize(&mut app, 44, 36);
        app.sized((16, 35), &mut io::sink());
        assert_eq!(app.view.device(), Device::Mac);
        app.sized(PHONE_CELL, &mut io::sink());
        assert_eq!(app.view.device(), Device::Phone);
    }

    #[test]
    fn the_mac_when_rex_names_no_owner() {
        // no client is the owner of ME: Rex answers with an error
        let (mut owned, _rx) = shown_by(DOC, 19, &[]);
        resize(&mut owned, 44, 19);
        owned.sized(PHONE_CELL, &mut io::sink());
        assert_eq!(set_for(&owned), (512, true, Device::Mac));
        // and in no pane at all
        let (mut alone, _rx) = app(DOC, 19, None);
        alone.sized(PHONE_CELL, &mut io::sink());
        assert_eq!(alone.view.device(), Device::Mac);
    }

    fn typeset_app(name: &str) -> (App, std::sync::mpsc::Receiver<Msg>) {
        let (mut app, rx) = app(DOC, 12, None);
        app.dir = temp_dir(name);
        app.typeset(Settings::from_env(640, 384, 1.0), &mut io::sink());
        (app, rx)
    }

    fn row_keys(app: &App) -> Vec<String> {
        app.view.rows().iter().map(|r| r.key.clone()).collect()
    }

    #[test]
    fn an_unknown_style_is_said_and_is_house() {
        let d = dirs("app-unknown");
        let (mut app, _rx) = app(DOC, 12, None);
        app.set_style(resolve("nope", &d), &mut io::sink());
        assert_eq!(app.status, "no style nope: using house");
        assert_eq!(app.style.name, "house");
        // not broken: the bar is the hints' again after its 3 s
        app.tick(Instant::now() + Duration::from_secs(4));
        assert_eq!(app.bar(), "");
    }

    /// A style of another hash is a new generation and new keys; the same
    /// style again typesets nothing.
    #[test]
    fn another_style_typesets_again() {
        let d = dirs("app-other");
        let (mut app, _rx) = typeset_app("style-other");
        let (generation, keys) = (app.generation, row_keys(&app));
        assert!(keys.iter().all(|k| !k.is_empty()));
        let ids: Vec<String> = app.view.rows().iter().map(|r| r.id.clone()).collect();

        app.set_style(resolve("tufte", &d), &mut io::sink());
        assert_eq!(app.style.name, "tufte");
        assert_eq!(app.generation, generation + 1);
        let tufte = row_keys(&app);
        for (old, new) in keys.iter().zip(&tufte) {
            assert_ne!(old, new);
        }
        // a row's id is not of the style
        let now: Vec<String> = app.view.rows().iter().map(|r| r.id.clone()).collect();
        assert_eq!(ids, now);
        let dark = Settings::from_env(0, 0, 1.0).dark;
        assert_eq!(
            app.ink.accent,
            draw::colour(&app.style.colours(dark).accent)
        );
        assert_ne!(
            app.ink.accent,
            draw::colour(&style::builtin("house").unwrap().colours(dark).accent)
        );
        assert_eq!(app.status, "");

        app.set_style(resolve("tufte", &d), &mut io::sink());
        assert_eq!(app.generation, generation + 1);
        assert_eq!(row_keys(&app), tufte);
    }

    /// Without a typesetter (no cell size yet) the style is kept for when there is one.
    #[test]
    fn a_style_set_before_the_cell_size_typesets_nothing() {
        let d = dirs("app-early");
        let (mut app, _rx) = app(DOC, 12, None);
        app.set_style(resolve("tufte", &d), &mut io::sink());
        assert_eq!((app.style.name.as_str(), app.generation), ("tufte", 0));
        assert!(app.typesetter.is_none());
    }

    /// A broken style's message has the bar for as long as the style is
    /// broken: a status shows over it for its 3 s and gives the bar back.
    #[test]
    fn a_broken_style_keeps_the_bar() {
        let d = dirs("app-broken");
        put(&d, "mine", "#import \"house.typ\": *\n\n#let x = (\n");
        let (mut app, _rx) = typeset_app("style-broken");
        let generation = app.generation;
        app.set_style(resolve("mine", &d), &mut io::sink());
        let said = app.status.clone();
        assert!(said.starts_with("style mine: 3: "), "{said}");
        assert_eq!(app.style_error.as_deref(), Some(said.as_str()));
        // it is house, as before: nothing is typeset again
        assert_eq!(
            (app.style.name.as_str(), app.generation),
            ("house", generation)
        );
        // still in the bar after the status timeout
        let t0 = Instant::now();
        app.tick(t0 + Duration::from_secs(4));
        assert_eq!(app.status, "");
        assert_eq!(app.bar(), said);
        // a status shows over it, and gives the bar back
        app.say_at("search wrapped", t0);
        assert_eq!(app.bar(), "search wrapped");
        app.tick(t0 + Duration::from_secs(4));
        assert_eq!(app.bar(), said);
        // still broken, another way: the bar says the new error
        put(&d, "mine", "#import \"house.typ\": *\n#let x = (\n");
        app.set_style(resolve("mine", &d), &mut io::sink());
        assert!(app.bar().starts_with("style mine: 2: "), "{}", app.bar());
        assert_eq!(app.generation, generation);
        // mended: the message goes at once, though its 3 s are not over
        put(&d, "mine", "#import \"house.typ\": *\n");
        app.set_style(resolve("mine", &d), &mut io::sink());
        assert_eq!((app.bar(), app.style_error.as_deref()), ("", None));
        assert_eq!(
            (app.style.name.as_str(), app.generation),
            ("mine", generation + 1)
        );
        // and so does a switch to another style
        put(&d, "mine", "#let x = (\n");
        app.set_style(resolve("mine", &d), &mut io::sink());
        assert!(app.style_error.is_some());
        app.set_style(resolve("tufte", &d), &mut io::sink());
        assert_eq!((app.bar(), app.style_error.as_deref()), ("", None));
    }

    /// A user file named as a built-in is said in the bar when there is
    /// nothing else to say of the style.
    #[test]
    fn an_ignored_file_is_said_when_nothing_else_is() {
        let d = dirs("app-ignored");
        put(&d, "house", "#let colours = 1\n");
        let (mut app, _rx) = app(DOC, 12, None);
        app.set_style(resolve("house", &d), &mut io::sink());
        assert_eq!(app.status, "styles/house.typ is ignored: house is built in");
        app.set_style(resolve("nope", &d), &mut io::sink());
        assert_eq!(app.status, "no style nope: using house");
    }

    /// The flag goes before the environment, and that before the config file.
    #[test]
    fn the_style_is_chosen_by_flag_environment_and_config() {
        let d = dirs("app-chosen");
        let (mut app, _rx) = app(DOC, 12, None);
        assert_eq!((&app.style_flag, &app.env_style), (&None, &None));
        assert_eq!(app.chosen(&d).style.name, "house");
        std::fs::write(d.config_file(), "style = \"tufte\"\n").unwrap();
        assert_eq!(app.chosen(&d).style.name, "tufte");
        app.env_style = Some("nope".into());
        assert_eq!(
            app.chosen(&d).said.as_deref(),
            Some("no style nope: using house")
        );
        app.style_flag = Some("tufte".into());
        assert_eq!(app.chosen(&d).style.name, "tufte");
        (app.style_flag, app.env_style) = (Some(String::new()), Some(String::new()));
        assert_eq!(app.chosen(&d).style.name, "tufte");
    }

    /// On the phone, as on the Mac, the bar is one line: the page has the
    /// rest, and a tap on it is one on the bar, not on a block.
    #[test]
    fn on_the_phone_the_bar_is_one_line() {
        let (mut app, _rx) = shown_by(DOC, 36, &["phone"]);
        resize(&mut app, 44, 36);
        app.sized(PHONE_CELL, &mut io::sink());
        assert_eq!(app.page_lines(), 35);
        // a tap on outline's first column, between two labels, presses it
        // and selects no block
        tap_at(&mut app, 28, 35);
        assert_eq!(app.view.selected(), None);
        assert!(app.view.outline());
        keys(&mut app, "zR");
        // the line above the bar is the page's
        let last = app.view.hit(34);
        tap_at(&mut app, 20, 34);
        assert_eq!(app.view.selected(), last);
    }

    #[test]
    fn the_bar_is_not_the_page() {
        let (app, _rx) = app(DOC, 12, None);
        assert_eq!(app.page_lines(), 11);
        assert_eq!(app.view.hit(10), None, "below the last row");
        assert_eq!(app.view.hit(7), Some(3));
        // a pane of no lines at all
        let (app, _rx) = testing::app(DOC, 0, None);
        assert_eq!(app.page_lines(), 0);
    }
}

//! The compiler's view of the outside: fonts, the generated main file, and the
//! files it refers to.

use std::collections::{BTreeMap, HashMap};
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

use typst::diag::{FileError, FileResult, SourceDiagnostic};
use typst::foundations::{Bytes, Datetime, Duration};
use typst::syntax::{DiagSpan, FileId, RootedPath, Source, VirtualPath, VirtualRoot};
use typst::text::{Font, FontBook};
use typst::utils::LazyHash;
use typst::{Library, LibraryExt, World, WorldExt};
use typst_kit::files::{FileLoader, FileStore, FsRoot};
use typst_kit::fonts::{self, FontStore};

/// A world that lives across compilations, so that parsed sources, loaded fonts
/// and comemo's caches are reused.
pub struct RenderWorld {
    library: LazyHash<Library>,
    /// The fonts folder and its stamp, as the last job named them.
    folder: Option<(PathBuf, String)>,
    /// The folder's fonts, then stet's and Typst's embedded ones.
    fonts: FontStore,
    /// The same with the system fonts between the two; scanning them is slow, so
    /// it is deferred until a job needs it.
    with_system: OnceLock<FontStore>,
    use_system: bool,
    /// The families the compiles since the last `take_unknown_fonts` warned of.
    unknown: Vec<String>,
    files: FileStore<Files>,
}

impl RenderWorld {
    pub fn new() -> Self {
        Self::with_record(None)
    }

    /// A world that keeps what it reads from disk: see [`RenderWorld::loaded`].
    pub fn recording() -> Self {
        Self::with_record(Some(Mutex::default()))
    }

    fn with_record(read: Option<Mutex<BTreeMap<String, Vec<u8>>>>) -> Self {
        let main = RootedPath::new(
            VirtualRoot::Project,
            VirtualPath::new("/stet-main.typ").expect("a plain absolute path"),
        )
        .intern();
        Self {
            library: LazyHash::new(Library::default()),
            folder: None,
            fonts: font_store(None, false),
            with_system: OnceLock::new(),
            use_system: false,
            unknown: Vec::new(),
            files: FileStore::new(Files {
                main,
                text: String::new(),
                memory: HashMap::new(),
                disk: FsRoot::new(PathBuf::from("/")),
                sealed: None,
                read,
            }),
        }
    }

    /// Sets the in-memory files and font set for the compilations that follow, and
    /// the folder (`sealed`) whose files are served from memory only.
    ///
    /// `fonts` is a folder of fonts and its stamp: its fonts come before the
    /// system's and the embedded ones. The folder is scanned, and the system's
    /// fonts are forgotten, when either differs from the last call's.
    pub fn configure(
        &mut self,
        memory: &HashMap<String, Vec<u8>>,
        system_fonts: bool,
        sealed: Option<&str>,
        fonts: Option<&(PathBuf, String)>,
    ) {
        if self.folder.as_ref() != fonts {
            self.folder = fonts.cloned();
            self.fonts = font_store(self.folder(), false);
            self.with_system = OnceLock::new();
        }
        let files = self.files.loader_mut();
        files.sealed = sealed.map(|dir| format!("{}/", dir.trim_end_matches('/')));
        files.memory = memory
            .iter()
            .map(|(path, data)| (path.clone(), Bytes::new(data.clone())))
            .collect();
        self.use_system = system_fonts;
    }

    /// Replaces the main file. Files read from disk are read again on next use;
    /// the previous parse of the main file is edited in place.
    pub fn set_main(&mut self, text: String) {
        self.files.reset();
        self.files.loader_mut().text = text;
    }

    /// The byte range in the main file that a diagnostic points to, if it
    /// points there.
    pub fn main_range(&self, span: DiagSpan) -> Option<Range<usize>> {
        if span.id() != Some(self.main()) {
            return None;
        }
        self.range(span)
    }

    /// Where a diagnostic points to, as a file's path and line (from 1), unless it
    /// points into the main file or nowhere.
    pub fn place(&self, span: DiagSpan) -> Option<(String, usize)> {
        let id = span.id().filter(|id| *id != self.main())?;
        let start = self.range(span)?.start;
        let line = self.source(id).ok()?.lines().byte_to_line(start)?;
        Some((id.vpath().get_with_slash().to_string(), line + 1))
    }

    /// Every file read from disk since this world was made, by path, with the bytes
    /// as they were last read. Empty unless the world is `recording`.
    pub fn loaded(&self) -> Vec<(String, Vec<u8>)> {
        let Some(read) = &self.files.loader().read else {
            return Vec::new();
        };
        let read = read.lock().unwrap_or_else(|e| e.into_inner());
        read.iter().map(|(k, v)| (k.clone(), v.clone())).collect()
    }

    /// Keeps the families a compile's warnings say no font was found for.
    pub fn note_warnings(&mut self, warnings: &[SourceDiagnostic]) {
        for warning in warnings {
            if let Some(family) = warning.message.strip_prefix("unknown font family: ")
                && !self.unknown.iter().any(|known| known == family)
            {
                self.unknown.push(family.to_string());
            }
        }
    }

    /// The families no font was found for since this was last asked, as Typst
    /// names them (in lower case), each once, in the order they were met.
    pub fn take_unknown_fonts(&mut self) -> Vec<String> {
        std::mem::take(&mut self.unknown)
    }

    fn folder(&self) -> Option<&Path> {
        self.folder.as_ref().map(|(folder, _)| folder.as_path())
    }

    fn store(&self) -> &FontStore {
        if self.use_system {
            self.with_system
                .get_or_init(|| font_store(self.folder(), true))
        } else {
            &self.fonts
        }
    }
}

impl Default for RenderWorld {
    fn default() -> Self {
        Self::new()
    }
}

/// The fonts stet compiles in beside Typst's, for styles to name: Literata and
/// ET Book (family `ETBembo`). Their licences are in `fonts/` and `NOTICES.txt`.
const STET_FONTS: [&[u8]; 7] = [
    include_bytes!("../../fonts/literata/Literata-Regular.ttf"),
    include_bytes!("../../fonts/literata/Literata-Italic.ttf"),
    include_bytes!("../../fonts/literata/Literata-Bold.ttf"),
    include_bytes!("../../fonts/literata/Literata-BoldItalic.ttf"),
    include_bytes!("../../fonts/et-book/et-book-roman-line-figures.ttf"),
    include_bytes!("../../fonts/et-book/et-book-display-italic-old-style-figures.ttf"),
    include_bytes!("../../fonts/et-book/et-book-bold-line-figures.ttf"),
];

fn stet_fonts() -> impl Iterator<Item = (Font, typst::text::FontInfo)> {
    STET_FONTS.into_iter().flat_map(|data| {
        Font::iter(Bytes::new(data)).map(|font| {
            let info = font.info().clone();
            (font, info)
        })
    })
}

/// The folder's fonts, the system's, then stet's and Typst's embedded ones:
/// earlier fonts win when a family exists twice or a fallback is a tie.
fn font_store(folder: Option<&Path>, system: bool) -> FontStore {
    let mut store = FontStore::new();
    if let Some(folder) = folder.filter(|folder| folder.is_dir()) {
        store.extend(fonts::scan(folder));
    }
    if system {
        store.extend(fonts::system());
    }
    store.extend(stet_fonts());
    store.extend(fonts::embedded());
    store
}

impl World for RenderWorld {
    fn library(&self) -> &LazyHash<Library> {
        &self.library
    }

    fn book(&self) -> &LazyHash<FontBook> {
        self.store().book()
    }

    fn main(&self) -> FileId {
        self.files.loader().main
    }

    fn source(&self, id: FileId) -> FileResult<Source> {
        self.files.source(id)
    }

    fn file(&self, id: FileId) -> FileResult<Bytes> {
        self.files.file(id)
    }

    fn font(&self, index: usize) -> Option<Font> {
        self.store().font(index)
    }

    fn today(&self, _offset: Option<Duration>) -> Option<Datetime> {
        None
    }
}

/// The main file from memory; everything else by absolute path, from the
/// job's in-memory files or else from disk. Packages are not available.
struct Files {
    main: FileId,
    text: String,
    memory: HashMap<String, Bytes>,
    disk: FsRoot,
    /// A folder, ending in `/`, that nothing is read from disk in.
    sealed: Option<String>,
    /// What was read from disk, when a record is kept: behind a lock, since `load`
    /// takes `&self`.
    read: Option<Mutex<BTreeMap<String, Vec<u8>>>>,
}

impl FileLoader for Files {
    fn load(&self, id: FileId) -> FileResult<Bytes> {
        if id == self.main {
            return Ok(Bytes::from_string(self.text.clone()));
        }
        if !matches!(id.root(), VirtualRoot::Project) {
            return Err(FileError::Other(Some("packages are not available".into())));
        }
        if let Some(bytes) = self.memory.get(id.vpath().get_with_slash()) {
            return Ok(bytes.clone());
        }
        let path = id.vpath().get_with_slash();
        if self
            .sealed
            .as_deref()
            .is_some_and(|dir| path.starts_with(dir))
        {
            // The style's files are those its hash covers: what it read when it was loaded.
            return Err(FileError::Other(Some(
                format!("{path} was not read when the style was loaded (a style reads its files at the top, whatever the page)").into(),
            )));
        }
        let bytes = self.disk.load(id.vpath())?;
        if let Some(read) = &self.read {
            let mut read = read.lock().unwrap_or_else(|e| e.into_inner());
            read.insert(id.vpath().get_with_slash().to_string(), bytes.to_vec());
        }
        Ok(bytes)
    }
}

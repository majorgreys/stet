//! A style: the Typst file whose functions draw the pages. `house` and `tufte` are
//! compiled in; the drawing itself is in `styles/house.typ`. A style is tried once
//! when it is loaded (`render::probe`): that gives its colours, which the code theme,
//! the diagrams and the terminal's accent take, and every file it reads.
//!
//! Which style: `--style`, else `STET_STYLE`, else the `style` of `config.toml`,
//! else house (`choose`). A name is `house`, `tufte`, or a file `NAME.typ` of the
//! user's styles folder (`resolve`); one that is neither, and a style that is
//! broken, are house, and the bar says so.
//!
//! `stet style list|show NAME|path` (`command`) says which styles there are, prints
//! one, and names the folder for the user's own.
use std::collections::{BTreeMap, HashMap};
use std::ffi::OsString;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};
use std::time::Instant;

use sha1::{Digest, Sha1};

use crate::log::log;
use crate::open::Failure;
use crate::render::{ProbeError, Probed, probe, probe_builtin};
use crate::typeset::{self, Settings, Typesetter};

/// Where the built-in styles are for the compiler: a folder that is only in memory.
pub const BUILTIN_DIR: &str = "/stet-style";
/// The styles compiled in, as `stet style list` orders them.
const BUILTINS: [&str; 2] = ["house", "tufte"];
pub const HOUSE: &str = include_str!("styles/house.typ");
pub const TUFTE: &str = include_str!("styles/tufte.typ");

/// Where the syntax theme is served from while a style is tried: memory only.
const SAMPLE_THEME: &str = "/stet-style/sample.tmTheme";

/// How a style's diagrams are drawn: the families of its body text, in order,
/// and whether their labels take the `embolden` outline.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Diagram {
    pub fonts: Vec<String>,
    pub hairline: bool,
}

impl Diagram {
    /// What house's `stet-diagram` gave.
    fn read(value: &serde_json::Value) -> Result<Diagram, String> {
        let fonts = value["font"]
            .as_array()
            .and_then(|families| {
                families
                    .iter()
                    .map(|f| f.as_str().map(str::to_string))
                    .collect::<Option<Vec<_>>>()
            })
            .filter(|families| !families.is_empty())
            .ok_or("fonts.body must be a string or an array of strings")?;
        let hairline = value["hairline"]
            .as_bool()
            .ok_or("hairline.diagram must be true or false")?;
        Ok(Diagram { fonts, hairline })
    }
}

/// The colours of one mode of a style, each as `#rrggbb`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Colours {
    pub page: String,
    pub text: String,
    pub muted: String,
    pub line: String,
    pub surface: String,
    pub accent: String,
    pub rule: String,
    pub keyword: String,
    pub call: String,
    pub string: String,
    pub number: String,
    pub comment: String,
}

impl Colours {
    /// One mode of what house's `stet-colours` gave. A colour that is not `#` and six
    /// hex digits is the error, by its name.
    fn read(mode: &serde_json::Value) -> Result<Colours, String> {
        let get = |name: &str| match &mode[name] {
            serde_json::Value::String(c) if is_rrggbb(c) => Ok(c.clone()),
            other => Err(format!("colour {name} is not #rrggbb: {other}")),
        };
        Ok(Colours {
            page: get("page")?,
            text: get("text")?,
            muted: get("muted")?,
            line: get("line")?,
            surface: get("surface")?,
            accent: get("accent")?,
            rule: get("rule")?,
            keyword: get("keyword")?,
            call: get("call")?,
            string: get("string")?,
            number: get("number")?,
            comment: get("comment")?,
        })
    }
}

fn is_rrggbb(c: &str) -> bool {
    let c = c.as_bytes();
    c.len() == 7 && c[0] == b'#' && c[1..].iter().all(u8::is_ascii_hexdigit)
}

/// Why a style cannot be used.
/// `file` is set when the line is in a file the style imports, not in its own.
#[derive(Debug, PartialEq, Eq)]
pub struct Broken {
    pub file: Option<String>,
    pub line: Option<usize>,
    pub message: String,
}

impl Broken {
    fn said(message: String) -> Broken {
        Broken {
            file: None,
            line: None,
            message,
        }
    }
}

pub struct Style {
    pub name: String,
    /// The absolute path the preamble imports the style from.
    pub entry: String,
    /// Every file the style loads, by path, for `Job.files`, as the bytes that were
    /// read when it was probed: its own at `entry`, those it imports or reads, and
    /// house.typ and tufte.typ beside `entry`. Memory shadows the disk, so
    /// `"house.typ"` is always the built-in, and a job compiles what was hashed
    /// whatever the disk holds by then.
    pub files: HashMap<String, Vec<u8>>,
    /// 16 hex digits over every source the style loads and over the fonts it may
    /// be set in: `font_stamp` of the fonts folder, and of the system's folders
    /// (`system_folders`) when `system_fonts`.
    pub hash: String,
    pub light: Colours,
    pub dark: Colours,
    pub diagram: Diagram,
    /// The style names a family that neither the embedded fonts nor the fonts
    /// folder have: its jobs ask for the system's fonts.
    pub system_fonts: bool,
    /// The fonts folder the style was loaded with, for `Job.fonts`, and its
    /// stamp, which, when `system_fonts`, is followed by `+` and the stamp of the
    /// system's folders: when it changes the render thread scans its fonts again.
    pub fonts: Option<(PathBuf, String)>,
}

impl Style {
    /// Probes the style: its colours, its files and its hash over them, or why it is
    /// broken. `source` is its text when it is not on disk at `entry`. `fonts` is
    /// a folder whose fonts it may name beside the embedded ones (it need not exist).
    ///
    /// The caller waits for its two probes, each at most `render::LIMIT`. The time it
    /// took is logged as `style NAME MS`.
    ///
    /// The probes typeset one sample, light: a file the style reads only for some
    /// pages (dark ones, say) is not among `files`, and a job refuses it (`Job.sealed`).
    pub fn load(
        name: &str,
        entry: &str,
        source: Option<&str>,
        fonts: Option<&Path>,
    ) -> Result<Style, Broken> {
        Style::load_by(probe, name, entry, source, fonts)
    }

    fn load_by(
        run: Probe,
        name: &str,
        entry: &str,
        source: Option<&str>,
        fonts: Option<&Path>,
    ) -> Result<Style, Broken> {
        let start = Instant::now();
        let loaded = Style::probed(run, name, entry, source, fonts);
        log(&format!("style {name} {}", start.elapsed().as_millis()));
        loaded
    }

    fn probed(
        run: Probe,
        name: &str,
        entry: &str,
        source: Option<&str>,
        fonts: Option<&Path>,
    ) -> Result<Style, Broken> {
        let own = match source {
            Some(text) => text.as_bytes().to_vec(),
            None => std::fs::read(entry).map_err(|e| Broken::said(format!("{entry}: {e}")))?,
        };
        let (house, tufte) = (beside(entry, "house.typ"), beside(entry, "tufte.typ"));
        let files_with = |read: &BTreeMap<String, Vec<u8>>| {
            let mut files: HashMap<String, Vec<u8>> =
                read.iter().map(|(k, v)| (k.clone(), v.clone())).collect();
            files.insert(entry.to_string(), own.clone());
            // The built-ins go in last: a file of the user's by one of their names is not read.
            files.insert(house.clone(), HOUSE.as_bytes().to_vec());
            files.insert(tufte.clone(), TUFTE.as_bytes().to_vec());
            files
        };
        let broken = |e: ProbeError| {
            let dir = Path::new(entry).parent().unwrap_or(Path::new("/"));
            // The place nearest the error that is in a file of the user's: the style's
            // own, or one it imports (an error there has the import in its trace, so the
            // style's own line would be that of the import). Never a line of house.typ,
            // which is not the user's to mend.
            let theirs = |file: &str| file != house && file != tufte;
            let (file, line) = match e.at.iter().find(|(file, _)| theirs(file)) {
                Some((file, line)) if file == entry => (None, Some(*line)),
                Some((file, line)) => {
                    let path = Path::new(file);
                    let shown = path.strip_prefix(dir).unwrap_or(path);
                    (Some(shown.to_string_lossy().into_owned()), Some(*line))
                }
                None => (None, None),
            };
            Broken {
                file,
                line,
                message: e.message,
            }
        };

        // First the colours, house's merge of its own and the style's as strings, and
        // how diagrams are drawn.
        let mut read = BTreeMap::new();
        let preamble = [
            format!("#import {} as house", typeset::str(&house)),
            format!("#import {} as s", typeset::str(entry)),
            "#metadata((house.stet-colours)(dictionary(s)) + (diagram: (house.stet-diagram)(dictionary(s)))) <stet>".to_string(),
        ]
        .join("\n");
        let Probed { value, loaded, .. } =
            run(&preamble, &[], &files_with(&read), fonts).map_err(broken)?;
        read.extend(loaded);
        let value = value.unwrap_or_default();
        let light = Colours::read(&value["light"]).map_err(Broken::said)?;
        let dark = Colours::read(&value["dark"]).map_err(Broken::said)?;
        let diagram = Diagram::read(&value["diagram"]).map_err(Broken::said)?;

        // Then the pages a typesetter writes for one row of every kind, over the
        // style as loaded so far: it is broken only if none of them can be drawn.
        let tried = Arc::new(Style {
            name: name.to_string(),
            entry: entry.to_string(),
            files: files_with(&read),
            hash: String::new(),
            light,
            dark,
            diagram,
            system_fonts: false,
            fonts: None,
        });
        let settings = Settings {
            w: 800,
            split_h: 0,
            scale: 1.0,
            dark: false,
            compact: false,
            justify: false,
            size: 18.0,
            embolden: 0.3,
            margin: true,
        };
        let t = Typesetter::new(settings, tried.clone());
        let mut files = tried.files.clone();
        files.insert(SAMPLE_THEME.to_string(), t.tm_theme().into_bytes());
        let (path, svg) = typeset::SAMPLE_SVG;
        files.insert(path.to_string(), svg.as_bytes().to_vec());
        let pages: Vec<String> = t
            .rows(&typeset::sample())
            .iter()
            .map(|r| t.page(r))
            .collect();
        let sample = run(&t.preamble(SAMPLE_THEME), &pages, &files, fonts).map_err(broken)?;
        read.extend(sample.loaded);
        // The probe had the embedded fonts and the folder's: a family it did not find
        // is the system's, if anyone's.
        let system_fonts = !sample.unknown_fonts.is_empty();
        let folder_stamp = font_stamp(&fonts.into_iter().collect::<Vec<_>>());
        let system_stamp = if system_fonts {
            let folders = system_folders();
            font_stamp(&folders.iter().map(PathBuf::as_path).collect::<Vec<_>>())
        } else {
            String::new()
        };

        let mut hash = Sha1::new();
        let mut cover = |part: &[u8]| {
            // each part with its length, so that no two splits of the same bytes agree
            hash.update((part.len() as u64).to_le_bytes());
            hash.update(part);
        };
        for part in [HOUSE.as_bytes(), TUFTE.as_bytes(), entry.as_bytes(), &own] {
            cover(part);
        }
        for (path, bytes) in &read {
            cover(path.as_bytes());
            cover(bytes);
        }
        // Only what is there: a style has the hash it had before there were fonts
        // folders, so long as it has no font of its own.
        for stamp in [&folder_stamp, &system_stamp] {
            if !stamp.is_empty() {
                cover(stamp.as_bytes());
            }
        }
        let hash = hash
            .finalize()
            .iter()
            .take(8)
            .map(|b| format!("{b:02x}"))
            .collect();
        Ok(Style {
            name: name.to_string(),
            entry: entry.to_string(),
            files: files_with(&read),
            hash,
            light: tried.light.clone(),
            dark: tried.dark.clone(),
            diagram: tried.diagram.clone(),
            system_fonts,
            fonts: fonts.map(|folder| {
                let stamp = if system_fonts {
                    format!("{folder_stamp}+{system_stamp}")
                } else {
                    folder_stamp
                };
                (folder.to_path_buf(), stamp)
            }),
        })
    }

    /// The colours of the light or the dark pages.
    pub fn colours(&self, dark: bool) -> &Colours {
        if dark { &self.dark } else { &self.light }
    }

    /// The folder the style is in, for `Job.sealed`.
    pub fn dir(&self) -> String {
        let dir = Path::new(&self.entry).parent().unwrap_or(Path::new("/"));
        dir.to_string_lossy().into_owned()
    }

    /// Where `"house.typ"` is for this style: beside its own file.
    pub fn house_path(&self) -> String {
        beside(&self.entry, "house.typ")
    }
}

/// A probe: `render::probe`, or the one for stet's own styles.
type Probe =
    fn(&str, &[String], &HashMap<String, Vec<u8>>, Option<&Path>) -> Result<Probed, ProbeError>;

/// What is in the folders, for a key: 16 hex digits over the sorted
/// `PATH:SIZE:MTIME-MS` of every file under them, or `""` when there is no file
/// (no folder, or none with a file in it). It changes when a file is added, taken
/// away or written again.
pub fn font_stamp(folders: &[&Path]) -> String {
    fn walk(dir: &Path, depth: usize, lines: &mut Vec<String>) {
        // deep enough for any fonts folder, and an end to a link that goes round
        let Some(depth) = depth.checked_sub(1) else {
            return;
        };
        for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
            let path = entry.path();
            let Ok(meta) = std::fs::metadata(&path) else {
                continue;
            };
            if meta.is_dir() {
                walk(&path, depth, lines);
            } else {
                let ms = meta
                    .modified()
                    .ok()
                    .and_then(|at| at.duration_since(std::time::UNIX_EPOCH).ok())
                    .map_or(0, |since| since.as_millis());
                lines.push(format!("{}:{}:{ms}", path.display(), meta.len()));
            }
        }
    }
    let mut lines = Vec::new();
    for folder in folders {
        walk(folder, 8, &mut lines);
    }
    if lines.is_empty() {
        return String::new();
    }
    lines.sort();
    let hash = Sha1::digest(lines.join("\n"));
    hash.iter().take(8).map(|b| format!("{b:02x}")).collect()
}

/// Where a font is installed for it to be seen while stet runs: a style that names
/// a family of the system's has these in its hash. A font put anywhere else the
/// system's fonts are looked for (`/System/Library/Fonts`) is not seen until the
/// style changes.
fn system_folders() -> Vec<PathBuf> {
    let home = std::env::var_os("HOME").map(|home| PathBuf::from(home).join("Library/Fonts"));
    home.into_iter()
        .chain([PathBuf::from("/Library/Fonts")])
        .collect()
}

/// The path of `file` in the folder of `entry`.
fn beside(entry: &str, file: &str) -> String {
    let dir = Path::new(entry).parent().unwrap_or(Path::new("/"));
    dir.join(file).to_string_lossy().into_owned()
}

/// `house` or `tufte`, at `/stet-style/NAME.typ`. Each is loaded once.
pub fn builtin(name: &str) -> Option<Arc<Style>> {
    static LOADED: [OnceLock<Arc<Style>>; 2] = [OnceLock::new(), OnceLock::new()];
    let (cell, source) = match name {
        "house" => (&LOADED[0], HOUSE),
        "tufte" => (&LOADED[1], TUFTE),
        _ => return None,
    };
    let style = cell.get_or_init(|| {
        let entry = format!("{BUILTIN_DIR}/{name}.typ");
        // stet's own style is waited for to its end: there is none to use in its place
        match Style::load_by(probe_builtin, name, &entry, Some(source), None) {
            Ok(style) => Arc::new(style),
            Err(broken) => panic!("the built-in style {name} is broken: {}", broken.message),
        }
    });
    Some(style.clone())
}

/// Where the user's styles, fonts and config file are.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Dirs {
    /// `…/stet`.
    pub config: PathBuf,
}

impl Dirs {
    /// `$XDG_CONFIG_HOME/stet`, or else `~/.config/stet`.
    pub fn from_env() -> Dirs {
        Dirs::from(
            std::env::var_os("XDG_CONFIG_HOME"),
            std::env::var_os("HOME"),
        )
    }

    /// An `XDG_CONFIG_HOME` that is empty or no absolute path is as none.
    fn from(xdg: Option<OsString>, home: Option<OsString>) -> Dirs {
        let base = match xdg.map(PathBuf::from).filter(|x| x.is_absolute()) {
            Some(xdg) => xdg,
            None => PathBuf::from(home.unwrap_or_default()).join(".config"),
        };
        Dirs {
            config: base.join("stet"),
        }
    }

    /// The user's styles: `NAME.typ`, and what those import.
    pub fn styles(&self) -> PathBuf {
        self.config.join("styles")
    }

    pub fn fonts(&self) -> PathBuf {
        self.config.join("fonts")
    }

    pub fn config_file(&self) -> PathBuf {
        self.config.join("config.toml")
    }
}

/// The `style` of a config.toml's text, and a log line per thing ignored.
///
/// The file has one key, so this reads no more of TOML than that: blank lines and
/// `#` comments; `style = "NAME"` or `'NAME'`, with no escapes; any other key is
/// said by its name, and a line that is neither (a table, a value that is no
/// string) by its number.
pub fn config_style(text: &str) -> (Option<String>, Vec<String>) {
    let (mut style, mut ignored) = (None, Vec::new());
    for (ix, line) in text.lines().enumerate() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let bare = |key: &str| !key.is_empty() && key.bytes().all(in_a_name);
        match line.split_once('=').map(|(k, v)| (k.trim(), v.trim())) {
            Some(("style", value)) => match quoted(value) {
                Some(name) => style = Some(name.to_string()),
                None => ignored.push(format!("config: cannot read line {}", ix + 1)),
            },
            Some((key, _)) if bare(key) => ignored.push(format!("config: unknown key {key}")),
            _ => ignored.push(format!("config: cannot read line {}", ix + 1)),
        }
    }
    (style, ignored)
}

/// What is between the quotes of `"…"` or `'…'`, with nothing after them but a comment.
fn quoted(value: &str) -> Option<&str> {
    let quote = value.chars().next().filter(|q| matches!(q, '"' | '\''))?;
    let (inner, after) = value[1..].split_once(quote)?;
    let after = after.trim_start();
    let plain = !inner.contains('\\');
    (plain && (after.is_empty() || after.starts_with('#'))).then_some(inner)
}

/// May a style's name have this byte? Letters, digits, `_` and `-`.
fn in_a_name(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_' || b == b'-'
}

/// Can this be a style's name? So a name is never a path.
fn is_a_name(name: &str) -> bool {
    !name.is_empty() && name.bytes().all(in_a_name)
}

/// `--style`, else `STET_STYLE`, else the config file's, else `house`. Empty values
/// count as unset.
pub fn choose(flag: Option<&str>, env: Option<&str>, config: Option<&str>) -> String {
    [flag, env, config]
        .into_iter()
        .flatten()
        .find(|name| !name.is_empty())
        .unwrap_or("house")
        .to_string()
}

/// The style a name stands for, and what there is to say of it.
pub struct Resolved {
    /// The style to draw in: house's when the one named is unknown or broken.
    pub style: Arc<Style>,
    /// For the bar: the style is unknown or broken.
    pub said: Option<String>,
    /// The style is there and cannot be used: `said` stays in the bar until it can.
    pub broken: bool,
    /// For the log only.
    pub notes: Vec<String>,
}

/// The style called `name`: `house` or `tufte`, or else `NAME.typ` of the user's
/// styles folder, where a name is letters, digits, `_` and `-` and so never a path.
/// Any other name is unknown, and it and a style that is broken are house.
///
/// A file of the user's named `house.typ` or `tufte.typ` is never read, and noted.
pub fn resolve(name: &str, dirs: &Dirs) -> Resolved {
    let styles = dirs.styles();
    let notes = BUILTINS
        .into_iter()
        .filter(|own| styles.join(format!("{own}.typ")).is_file())
        .map(|own| format!("styles/{own}.typ is ignored: {own} is built in"))
        .collect();
    let house = |said: String, broken: bool, notes| Resolved {
        style: builtin("house").expect("house is built in"),
        said: Some(said),
        broken,
        notes,
    };
    if let Some(style) = builtin(name) {
        return Resolved {
            style,
            said: None,
            broken: false,
            notes,
        };
    }
    let entry = styles.join(format!("{name}.typ"));
    if !is_a_name(name) || !entry.is_file() {
        return house(format!("no style {name}: using house"), false, notes);
    }
    // The compiler's paths are absolute.
    let entry = std::path::absolute(&entry).unwrap_or(entry);
    let fonts = dirs.fonts();
    let fonts = std::path::absolute(&fonts).unwrap_or(fonts);
    match Style::load(name, &entry.to_string_lossy(), None, Some(&fonts)) {
        Ok(style) => Resolved {
            style: Arc::new(style),
            said: None,
            broken: false,
            notes,
        },
        Err(b) => {
            let place = match (&b.file, b.line) {
                (Some(file), Some(line)) => format!("{file}:{line}: "),
                (_, Some(line)) => format!("{line}: "),
                (_, None) => String::new(),
            };
            let message: Vec<&str> = b.message.split_whitespace().collect();
            let said = format!("style {name}: {place}{}", message.join(" "));
            house(said, true, notes)
        }
    }
}

pub const USAGE: &str = "usage: stet style [list|show NAME|path]";

/// `stet style [list|show NAME|path]`, written to `out`.
///
/// `list`, and no argument: the styles there are, one a line, the built-ins and then
/// the user's by name, with `* ` before the one a `stet FILE` here would use
/// (`env_style` is `STET_STYLE`, and then the config file's) and two spaces before
/// the rest. `show NAME`: the style's source, byte for byte. `path`: the folder for
/// the user's styles, there or not.
pub fn command(
    args: &[String],
    dirs: &Dirs,
    env_style: Option<&str>,
    out: &mut dyn Write,
) -> Result<(), Failure> {
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let text = match args[..] {
        [] | ["list"] => list(dirs, env_style).into_bytes(),
        ["show", name] => source(name, dirs)
            .ok_or_else(|| Failure::failed(format!("stet style: no style {name}")))?,
        ["path"] => format!("{}\n", dirs.styles().display()).into_bytes(),
        _ => return Err(Failure::usage(USAGE)),
    };
    // a reader that stops early (`| head`) is no failure
    let _ = out.write_all(&text);
    Ok(())
}

/// The lines of `stet style list`. An active name that is no style marks nothing.
fn list(dirs: &Dirs, env_style: Option<&str>) -> String {
    let config = std::fs::read_to_string(dirs.config_file()).ok();
    let config = config.and_then(|text| config_style(&text).0);
    let active = choose(None, env_style, config.as_deref());
    let mut lines = String::new();
    let mut line = |name: &str, what: &str| {
        let mark = if name == active { '*' } else { ' ' };
        lines.push_str(&format!("{mark} {name}{what}\n"));
    };
    for name in BUILTINS {
        line(name, " (built in)");
    }
    for name in user_styles(&dirs.styles()) {
        line(&name, "");
    }
    lines
}

/// The names `resolve` would find in the user's folder, sorted: its `NAME.typ`
/// files, less those named as a built-in is, which are never read.
fn user_styles(styles: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(styles)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|entry| entry.path().is_file())
        .filter_map(|entry| {
            Some(
                entry
                    .file_name()
                    .to_str()?
                    .strip_suffix(".typ")?
                    .to_string(),
            )
        })
        .filter(|name| is_a_name(name) && !BUILTINS.contains(&name.as_str()))
        .collect();
    names.sort();
    names
}

/// A style's source as it is on disk, or compiled in: a built-in's name is always
/// the built-in.
fn source(name: &str, dirs: &Dirs) -> Option<Vec<u8>> {
    match name {
        "house" => Some(HOUSE.as_bytes().to_vec()),
        "tufte" => Some(TUFTE.as_bytes().to_vec()),
        _ if is_a_name(name) => std::fs::read(dirs.styles().join(format!("{name}.typ"))).ok(),
        _ => None,
    }
}

/// For the tests of this and other modules: `dirs(name)` makes a fresh temp `Dirs`;
/// `put(&d, "mine", src)` writes `styles/mine.typ`.
#[cfg(test)]
pub(crate) mod testing {
    use super::Dirs;

    pub fn dirs(name: &str) -> Dirs {
        let config = std::env::temp_dir()
            .join(format!("stet-dirs-{name}-{}", std::process::id()))
            .join("stet");
        let _ = std::fs::remove_dir_all(&config);
        let d = Dirs { config };
        std::fs::create_dir_all(d.styles()).unwrap();
        d
    }

    pub fn put(d: &Dirs, name: &str, src: &str) {
        std::fs::write(d.styles().join(format!("{name}.typ")), src).unwrap();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(d: &Dirs, args: &[&str]) -> Result<(), Failure> {
        let args: Vec<String> = args.iter().map(|a| a.to_string()).collect();
        command(&args, d, None, &mut Vec::new())
    }

    /// What `stet style ARGS` prints, with `STET_STYLE` as `env`.
    fn said(d: &Dirs, env: Option<&str>, args: &[&str]) -> String {
        let args: Vec<String> = args.iter().map(|a| a.to_string()).collect();
        let mut out = Vec::new();
        command(&args, d, env, &mut out).unwrap();
        String::from_utf8(out).unwrap()
    }

    #[test]
    fn list_marks_the_active_style() {
        let d = dirs("list");
        put(&d, "zen", "#import \"house.typ\": *\n");
        put(&d, "house", "ignored");
        assert_eq!(
            said(&d, None, &["list"]),
            "* house (built in)\n  tufte (built in)\n  zen\n"
        );
        assert_eq!(
            said(&d, Some("zen"), &[]),
            "  house (built in)\n  tufte (built in)\n* zen\n"
        );
        // the config file's, when the environment names none
        std::fs::write(d.config_file(), "style = \"tufte\"\n").unwrap();
        assert_eq!(
            said(&d, Some(""), &["list"]),
            "  house (built in)\n* tufte (built in)\n  zen\n"
        );
        assert_eq!(
            said(&d, Some("zen"), &["list"]),
            "  house (built in)\n  tufte (built in)\n* zen\n"
        );
        // a name that is no style marks nothing
        assert_eq!(
            said(&d, Some("nope"), &["list"]),
            "  house (built in)\n  tufte (built in)\n  zen\n"
        );
    }

    #[test]
    fn list_is_the_users_styles_by_name_and_nothing_else() {
        let d = dirs("list-names");
        for name in ["zen", "alpha", "tufte", "my style"] {
            put(&d, name, "");
        }
        std::fs::write(d.styles().join("notes.txt"), "").unwrap();
        std::fs::create_dir(d.styles().join("folder.typ")).unwrap();
        assert_eq!(
            said(&d, None, &["list"]),
            "* house (built in)\n  tufte (built in)\n  alpha\n  zen\n"
        );
        // no styles folder at all: the built-ins
        let none = Dirs {
            config: d.config.join("nowhere"),
        };
        assert_eq!(
            said(&none, None, &[]),
            "* house (built in)\n  tufte (built in)\n"
        );
    }

    #[test]
    fn show_prints_the_source_and_path_the_folder() {
        let d = dirs("show");
        put(&d, "house", "ignored");
        assert_eq!(said(&d, None, &["show", "house"]), HOUSE);
        assert_eq!(said(&d, None, &["show", "tufte"]), TUFTE);
        put(
            &d,
            "zen",
            "#import \"house.typ\": *\r\n// no newline at the end",
        );
        assert_eq!(
            said(&d, None, &["show", "zen"]),
            "#import \"house.typ\": *\r\n// no newline at the end"
        );
        assert_eq!(
            said(&d, None, &["path"]),
            format!("{}\n", d.styles().display())
        );
        let none = Dirs {
            config: d.config.join("nowhere"),
        };
        assert_eq!(
            said(&none, None, &["path"]),
            format!("{}\n", none.styles().display())
        );
        assert_eq!(
            run(&d, &["show", "nope"]),
            Err(Failure::failed("stet style: no style nope"))
        );
        // a name is never a path
        std::fs::write(d.config.join("out.typ"), "outside").unwrap();
        assert_eq!(
            run(&d, &["show", "../out"]),
            Err(Failure::failed("stet style: no style ../out"))
        );
        assert_eq!(run(&d, &["what"]), Err(Failure::usage(USAGE)));
        for bad in [
            &["show"][..],
            &["show", "house", "tufte"],
            &["list", "house"],
            &["path", "x"],
        ] {
            assert_eq!(run(&d, bad), Err(Failure::usage(USAGE)), "{bad:?}");
        }
    }

    fn load(src: &str) -> Result<Style, Broken> {
        Style::load("t", "/stet-style/t.typ", Some(src), None)
    }

    #[test]
    fn a_builtin_is_in_memory_beside_house() {
        let tufte = builtin("tufte").unwrap();
        assert_eq!(tufte.entry, "/stet-style/tufte.typ");
        assert_eq!(tufte.house_path(), "/stet-style/house.typ");
        assert_eq!(tufte.files["/stet-style/house.typ"], HOUSE.as_bytes());
        assert_eq!(tufte.files["/stet-style/tufte.typ"], TUFTE.as_bytes());
        assert_eq!(tufte.files.len(), 2);
        assert!(builtin("nothing").is_none());
        // loaded once
        assert!(Arc::ptr_eq(&tufte, &builtin("tufte").unwrap()));
    }

    #[test]
    fn the_hash_follows_the_source_and_the_path() {
        let hash = |entry, source| Style::load("t", entry, Some(source), None).unwrap().hash;
        let a = hash("/stet-style/t.typ", "#import \"house.typ\": *");
        assert_eq!(a.len(), 16);
        assert_eq!(a, hash("/stet-style/t.typ", "#import \"house.typ\": *"));
        assert_ne!(a, hash("/stet-style/t.typ", "#import \"tufte.typ\": *"));
        assert_ne!(a, hash("/elsewhere/t.typ", "#import \"house.typ\": *"));
    }

    #[test]
    fn a_file_named_as_a_builtin_is_the_builtin() {
        let style = Style::load("house", "/styles/house.typ", Some("not house"), None).unwrap();
        assert_eq!(style.files["/styles/house.typ"], HOUSE.as_bytes());
    }

    #[test]
    fn house_has_the_modus_tinted_colours() {
        let s = builtin("house").unwrap();
        fn all(c: &Colours) -> [&str; 12] {
            [
                &c.page, &c.text, &c.muted, &c.line, &c.surface, &c.accent, &c.rule, &c.keyword,
                &c.call, &c.string, &c.number, &c.comment,
            ]
            .map(String::as_str)
        }
        assert_eq!(
            all(&s.light),
            [
                "#fbf7f0", "#000000", "#595959", "#595959", "#efe9dd", "#a0132f", "#dfd5cf",
                "#0031a9", "#602938", "#00598b", "#531ab6", "#7f0000"
            ]
        );
        assert_eq!(
            all(&s.dark),
            [
                "#0d0e1c", "#ffffff", "#989898", "#989898", "#1d2235", "#b6a0ff", "#61647a",
                "#79a8ff", "#f78fe7", "#2fafff", "#b6a0ff", "#ef8386"
            ]
        );
        assert_eq!(s.colours(false), &s.light);
        assert_eq!(s.colours(true), &s.dark);
    }

    #[test]
    fn tufte_keeps_its_colours() {
        let s = builtin("tufte").unwrap();
        assert_eq!(
            (
                s.light.page.as_str(),
                s.light.accent.as_str(),
                s.light.comment.as_str()
            ),
            ("#fffff8", "#8a3324", "#5d5d5d")
        );
        assert_eq!(
            (
                s.dark.page.as_str(),
                s.dark.accent.as_str(),
                s.dark.comment.as_str()
            ),
            ("#151515", "#e0a080", "#808080")
        );
        assert_eq!(s.dark.keyword, "#8f96ed");
    }

    /// A style that gives only some colours, or only `light`, opened dark: every
    /// missing one is house's for that mode; nothing is black on black or fails.
    #[test]
    fn a_colour_a_style_leaves_out_is_houses() {
        let s = load("#import \"house.typ\": *\n#let colours = (light: (accent: \"#123456\"))\n")
            .unwrap();
        assert_eq!(
            (s.light.accent.as_str(), s.light.page.as_str()),
            ("#123456", "#fbf7f0")
        );
        assert_eq!(s.dark, builtin("house").unwrap().dark);
    }

    #[test]
    fn a_colour_that_is_not_rrggbb_breaks_the_style() {
        for bad in ["red", "#fff", "#12345g"] {
            let src =
                format!("#import \"house.typ\": *\n#let colours = (dark: (accent: \"{bad}\"))\n");
            let Err(b) = load(&src) else {
                panic!("{bad} passed")
            };
            assert_eq!(
                b.message,
                format!("colour accent is not #rrggbb: \"{bad}\"")
            );
        }
        // one that is no string at all
        let Err(b) = load("#import \"house.typ\": *\n#let colours = (light: (page: 3))\n") else {
            panic!("3 passed")
        };
        assert_eq!(b.message, "colour page is not #rrggbb: 3");
    }

    #[test]
    fn a_syntax_error_is_reported_with_its_line() {
        let Err(b) = load("#import \"house.typ\": *\n\n#let x = (\n") else {
            panic!()
        };
        assert_eq!((b.file, b.line), (None, Some(3)));
    }

    #[test]
    fn a_style_that_draws_no_row_is_broken() {
        // no import: it has `setup` and nothing else
        let src = "#let setup(ctx, theme, body) = body\n";
        assert!(load(src).is_err());
    }

    #[test]
    fn one_kind_that_fails_does_not_break_the_style() {
        for src in [
            "#import \"house.typ\": *\n#let heading(ctx, ..args) = panic(\"no\")\n",
            // raised when the context is run: no span of it is in a page
            "#import \"house.typ\": *\n#let heading(ctx, ..args) = context panic(\"no\")\n",
            // Typst lets no page break inside a page's body: an error of that row
            "#import \"house.typ\": *\n#let rule(ctx) = pagebreak()\n",
        ] {
            assert!(load(src).is_ok(), "{src}");
        }
    }

    /// A bad value fails inside house's code: its line there is not shown as the style's.
    #[test]
    fn a_bad_value_is_said_without_a_line_of_house() {
        let Err(b) = load("#import \"house.typ\": *\n#let fonts = (heading: 3)\n") else {
            panic!()
        };
        assert_eq!((b.file, b.line), (None, None));
        assert!(b.message.contains("fonts.heading"), "{}", b.message);
    }

    #[test]
    fn the_built_ins_have_hashes_of_their_own() {
        assert_ne!(
            builtin("house").unwrap().hash,
            builtin("tufte").unwrap().hash
        );
        let hash = |src| load(src).unwrap().hash;
        assert_ne!(
            hash("#import \"house.typ\": *\n"),
            hash("#import \"house.typ\": *\n// other\n")
        );
    }

    /// A style of two files in a folder of its own on disk.
    fn on_disk(name: &str, lib: &str) -> (std::path::PathBuf, String, String) {
        let dir = std::env::temp_dir().join(format!("stet-style-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let (entry, lib_path) = (dir.join("mine.typ"), dir.join("lib.typ"));
        std::fs::write(&lib_path, lib).unwrap();
        std::fs::write(
            &entry,
            "#import \"house.typ\": *\n#import \"lib.typ\": ink\n#let colours = (light: (accent: ink))\n",
        )
        .unwrap();
        let path = |p: &std::path::Path| p.to_str().unwrap().to_string();
        (dir.clone(), path(&entry), path(&lib_path))
    }

    /// A job compiles the bytes that were hashed, not what the disk holds by then.
    #[test]
    fn a_style_is_compiled_from_what_was_probed() {
        let (dir, entry, lib) = on_disk("probed", "#let ink = \"#123456\"\n");
        let s = Style::load("mine", &entry, None, None).unwrap();
        assert_eq!(s.light.accent, "#123456");
        for file in [&entry, &lib] {
            assert_eq!(s.files[file], std::fs::read(file).unwrap());
        }
        assert!(
            s.files
                .contains_key(dir.join("house.typ").to_str().unwrap())
        );
        // the hash follows the file it imports
        std::fs::write(&lib, "#let ink = \"#123457\"\n").unwrap();
        assert_ne!(
            s.hash,
            Style::load("mine", &entry, None, None).unwrap().hash
        );
        std::fs::remove_dir_all(dir).unwrap();
    }

    /// An error in a file the style imports is placed there, by its name beside the style.
    #[test]
    fn an_error_in_an_imported_file_names_the_file() {
        let (dir, entry, _) = on_disk("imported", "#let ink = \"#123456\"\n\n\n#let x = (\n");
        let Err(b) = Style::load("mine", &entry, None, None) else {
            panic!()
        };
        assert_eq!((b.file.as_deref(), b.line), (Some("lib.typ"), Some(4)));
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_style_whose_file_cannot_be_read_is_broken() {
        let Err(b) = Style::load("gone", "/stet-style-nowhere/gone.typ", None, None) else {
            panic!()
        };
        assert_eq!((b.file, b.line), (None, None));
    }

    /// A style that names a family the embedded fonts and the folder lack asks for
    /// the system's fonts; one that names none does not.
    #[test]
    fn a_family_stet_does_not_carry_asks_for_the_system_fonts() {
        let s =
            load("#import \"house.typ\": *\n#let fonts = (heading: \"No Such Face\")\n").unwrap();
        assert!(s.system_fonts);
        assert!(!load("#import \"house.typ\": *\n").unwrap().system_fonts);
        assert!(!builtin("house").unwrap().system_fonts);
        assert!(!builtin("tufte").unwrap().system_fonts);
        assert_eq!(builtin("house").unwrap().fonts, None);
    }

    fn fonts_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("stet-style-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    #[test]
    fn the_stamp_follows_the_files_of_the_folders() {
        let dir = fonts_dir("stamp");
        assert_eq!(font_stamp(&[]), "");
        assert_eq!(font_stamp(&[&dir]), "", "a missing folder");
        std::fs::create_dir_all(dir.join("sub")).unwrap();
        assert_eq!(font_stamp(&[&dir]), "", "a folder with no file");
        std::fs::write(dir.join("a.ttf"), b"a").unwrap();
        let one = font_stamp(&[&dir]);
        assert_eq!(one.len(), 16);
        assert_eq!(one, font_stamp(&[&dir]));
        // a folder that is not there adds nothing
        assert_eq!(one, font_stamp(&[&dir, &dir.join("none")]));
        std::fs::write(dir.join("a.ttf"), b"a, and longer").unwrap();
        let longer = font_stamp(&[&dir]);
        assert_ne!(longer, one);
        // files under a folder of the folder count too
        std::fs::write(dir.join("sub/b.otf"), b"b").unwrap();
        assert_ne!(font_stamp(&[&dir]), longer);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn the_key_follows_the_fonts_folder() {
        let dir = fonts_dir("fonts");
        std::fs::create_dir_all(&dir).unwrap();
        let load = || {
            let src = Some("#import \"house.typ\": *\n");
            Style::load("t", "/stet-style/t.typ", src, Some(&dir)).unwrap()
        };
        let before = load();
        assert_eq!(before.fonts, Some((dir.clone(), String::new())));
        std::fs::write(dir.join("a.ttf"), b"not a font, but a file").unwrap();
        let after = load();
        assert_ne!(after.hash, before.hash);
        assert_eq!(after.fonts, Some((dir.clone(), font_stamp(&[&dir]))));
        // and a folder that is not there is as none at all, but for the job's sake
        let none = Style::load(
            "t",
            "/stet-style/t.typ",
            Some("#import \"house.typ\": *\n"),
            None,
        );
        assert_eq!(none.unwrap().hash, before.hash);
        std::fs::remove_dir_all(dir).unwrap();
    }

    /// A user's style is loaded with the fonts folder beside the styles folder.
    #[test]
    fn a_users_style_has_the_fonts_folder() {
        let d = dirs("fonts-folder");
        put(&d, "mine", "#import \"house.typ\": *\n");
        let r = resolve("mine", &d);
        assert_eq!(r.said, None);
        let fonts = std::path::absolute(d.fonts()).unwrap();
        assert_eq!(r.style.fonts, Some((fonts, String::new())));
    }

    use super::testing::{dirs, put};

    #[test]
    fn the_flag_then_the_environment_then_the_config() {
        assert_eq!(choose(Some("a"), Some("b"), Some("c")), "a");
        assert_eq!(choose(None, Some("b"), Some("c")), "b");
        assert_eq!(choose(None, Some(""), Some("c")), "c");
        assert_eq!(choose(Some(""), None, Some("c")), "c");
        assert_eq!(choose(None, None, Some("")), "house");
        assert_eq!(choose(None, None, None), "house");
    }

    #[test]
    fn the_config_file_has_one_key() {
        assert_eq!(
            config_style("# mine\nstyle = \"tufte\"\n"),
            (Some("tufte".into()), vec![])
        );
        assert_eq!(
            config_style("style = 'x'\ncolour = \"red\"\n"),
            (Some("x".into()), vec!["config: unknown key colour".into()])
        );
        assert_eq!(
            config_style("style = 3\n[a]\n"),
            (
                None,
                vec![
                    "config: cannot read line 1".into(),
                    "config: cannot read line 2".into()
                ]
            )
        );
        assert_eq!(config_style(""), (None, vec![]));
        // a comment after the value, and no spaces
        assert_eq!(
            config_style("\n  style=\"a-b\"  # mine\n"),
            (Some("a-b".into()), vec![])
        );
        for bad in [
            "style = \"a",
            "style = \"a\" b",
            "style",
            "= \"a\"",
            "style = a",
        ] {
            assert_eq!(
                config_style(bad),
                (None, vec!["config: cannot read line 1".into()]),
                "{bad}"
            );
        }
    }

    #[test]
    fn the_folders_are_under_the_xdg_one_or_home() {
        let os = |s: &str| Some(std::ffi::OsString::from(s));
        let d = Dirs::from(os("/x"), os("/home/u"));
        assert_eq!(d.config, PathBuf::from("/x/stet"));
        assert_eq!(d.styles(), PathBuf::from("/x/stet/styles"));
        assert_eq!(d.fonts(), PathBuf::from("/x/stet/fonts"));
        assert_eq!(d.config_file(), PathBuf::from("/x/stet/config.toml"));
        for xdg in [os(""), os("relative"), None] {
            assert_eq!(
                Dirs::from(xdg, os("/home/u")).config,
                PathBuf::from("/home/u/.config/stet")
            );
        }
    }

    #[test]
    fn a_user_style_starts_from_house() {
        let d = dirs("user");
        put(
            &d,
            "mine",
            "#import \"house.typ\": *\n#let colours = (light: (accent: \"#123456\"))\n",
        );
        let r = resolve("mine", &d);
        assert_eq!(
            (r.style.name.as_str(), r.said, r.style.light.accent.as_str()),
            ("mine", None, "#123456")
        );
        assert!(!r.broken);
        assert_ne!(r.style.hash, builtin("house").unwrap().hash);
        // its folder, which a job is sealed to, is the styles folder
        assert_eq!(PathBuf::from(r.style.dir()), d.styles());
    }

    #[test]
    fn a_user_file_named_house_is_ignored() {
        let d = dirs("shadow");
        put(&d, "house", "#let colours = 1\n");
        put(&d, "mine", "#import \"house.typ\": *\n");
        assert_eq!(
            resolve("house", &d).style.hash,
            builtin("house").unwrap().hash
        );
        let r = resolve("mine", &d);
        assert_eq!(r.said, None);
        assert_eq!(r.notes, ["styles/house.typ is ignored: house is built in"]);
        assert_eq!(r.style.light, builtin("house").unwrap().light);
        put(&d, "tufte", "#let colours = 1\n");
        assert_eq!(
            resolve("tufte", &d).notes,
            [
                "styles/house.typ is ignored: house is built in",
                "styles/tufte.typ is ignored: tufte is built in"
            ]
        );
        assert_eq!(
            resolve("tufte", &d).style.hash,
            builtin("tufte").unwrap().hash
        );
    }

    /// A name that is a path or nonsense is an unknown style, and no file outside
    /// the styles folder is read for it.
    #[test]
    fn a_name_that_is_no_style_falls_back() {
        let d = dirs("unknown");
        std::fs::write(d.config.join("x.typ"), "#import \"styles/house.typ\": *\n").unwrap();
        for name in ["nope", "../x", "a/b", "house.typ", ""] {
            let r = resolve(name, &d);
            assert_eq!(r.said, Some(format!("no style {name}: using house")));
            assert_eq!(r.style.name, "house");
            assert!(!r.broken);
        }
    }

    #[test]
    fn a_broken_style_is_house_and_says_why() {
        let d = dirs("broken");
        put(&d, "mine", "#import \"house.typ\": *\n\n#let x = (\n");
        let r = resolve("mine", &d);
        assert_eq!(r.style.name, "house");
        assert!(r.broken);
        let said = r.said.unwrap();
        assert!(
            said.starts_with("style mine: 3: ") && !said.contains('\n'),
            "{said}"
        );
        put(&d, "gone", "#import \"nowhere.typ\": *\n");
        let said = resolve("gone", &d).said.unwrap();
        assert!(said.starts_with("style gone: 1: "), "{said}");
    }

    /// A style imports a helper of its own and only the helper changes: the hash,
    /// and so every row's key, changes, and no old image is shown.
    #[test]
    fn the_hash_follows_an_imported_file() {
        let d = dirs("import");
        std::fs::create_dir_all(d.styles().join("lib")).unwrap();
        std::fs::write(d.styles().join("lib/rules.typ"), "#let weight = 1pt\n").unwrap();
        put(
            &d,
            "mine",
            "#import \"house.typ\": *\n#import \"lib/rules.typ\": *\n",
        );
        let before = resolve("mine", &d).style.hash.clone();
        std::fs::write(d.styles().join("lib/rules.typ"), "#let weight = 2pt\n").unwrap();
        assert_ne!(resolve("mine", &d).style.hash, before);
    }

    /// An error in a helper is said with the helper's name; one in house's code
    /// (a bad value) without a line.
    #[test]
    fn the_bar_names_the_file_of_the_error() {
        let d = dirs("where");
        std::fs::create_dir_all(d.styles().join("lib")).unwrap();
        std::fs::write(d.styles().join("lib/rules.typ"), "\n#let x = (\n").unwrap();
        put(
            &d,
            "mine",
            "#import \"house.typ\": *\n#import \"lib/rules.typ\": *\n",
        );
        let said = resolve("mine", &d).said.unwrap();
        assert!(said.starts_with("style mine: lib/rules.typ:2: "), "{said}");
        put(
            &d,
            "bad",
            "#import \"house.typ\": *\n#let fonts = (heading: 3)\n",
        );
        let said = resolve("bad", &d).said.unwrap();
        assert_eq!(
            said,
            "style bad: panicked with: fonts.heading must be a string or an array of strings"
        );
    }
}

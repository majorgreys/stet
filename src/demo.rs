//! `stet demo`: the tour that comes with stet, for a first look with no file
//! of one's own.
use std::path::{Path, PathBuf};

/// The tour, compiled in.
pub const TOUR: &str = include_str!("../sample/demo.md");

/// Where the tour is written under the cache folder `root`.
pub fn path(root: &Path) -> PathBuf {
    root.join("demo").join("stet-tour.md")
}

/// Writes the tour under `root`, over one that is there, and says where. It is
/// a file so that notes on it have a document to go beside.
pub fn write(root: &Path) -> std::io::Result<PathBuf> {
    let file = path(root);
    if let Some(dir) = file.parent() {
        std::fs::create_dir_all(dir)?;
    }
    std::fs::write(&file, TOUR)?;
    Ok(file)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_tour_is_written_whole_and_put_back() {
        let root = std::env::temp_dir().join(format!("stet-rs-demo-{}", std::process::id()));
        let file = write(&root).unwrap();
        assert_eq!(file, root.join("demo").join("stet-tour.md"));
        assert_eq!(std::fs::read_to_string(&file).unwrap(), TOUR);
        std::fs::write(&file, "changed").unwrap();
        assert_eq!(write(&root).unwrap(), file);
        assert_eq!(std::fs::read_to_string(&file).unwrap(), TOUR);
        let _ = std::fs::remove_dir_all(&root);
    }

    /// The tour is shown with nothing beside it: no picture to find, nothing
    /// to fetch.
    #[test]
    fn the_tour_needs_no_other_file() {
        assert!(TOUR.starts_with("# A tour of stet\n"));
        assert!(!TOUR.contains("!["), "an image");
        assert!(!TOUR.contains("http://") && !TOUR.contains("https://"));
    }
}

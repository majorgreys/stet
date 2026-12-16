//! Where stet keeps what it can make again.
use std::env;
use std::ffi::OsString;
use std::path::PathBuf;

/// The cache root: `$STET_CACHE`, or else `stet` under `$XDG_CACHE_HOME`
/// (`~/.cache` without one).
pub fn cache_root() -> PathBuf {
    cache_root_from(
        env::var_os("STET_CACHE"),
        env::var_os("XDG_CACHE_HOME"),
        env::var_os("HOME"),
    )
}

fn cache_root_from(
    stet: Option<OsString>,
    xdg: Option<OsString>,
    home: Option<OsString>,
) -> PathBuf {
    if let Some(stet) = stet.filter(|s| !s.is_empty()) {
        return PathBuf::from(stet);
    }
    let base = match xdg.filter(|x| !x.is_empty()) {
        Some(xdg) => PathBuf::from(xdg),
        None => PathBuf::from(home.unwrap_or_default()).join(".cache"),
    };
    base.join("stet")
}

/// Where the images are kept, by content key: `tiles-rs` under the cache
/// root.
pub fn tiles_dir() -> PathBuf {
    cache_root().join("tiles-rs")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cache_root_is_stet_cache_or_the_xdg_one() {
        let os = |s: &str| Some(OsString::from(s));
        assert_eq!(
            cache_root_from(os("/c"), os("/x"), os("/home/u")),
            PathBuf::from("/c")
        );
        assert_eq!(
            cache_root_from(os(""), os("/x"), os("/home/u")),
            PathBuf::from("/x/stet")
        );
        assert_eq!(
            cache_root_from(None, os("/x"), os("/home/u")),
            PathBuf::from("/x/stet")
        );
        assert_eq!(
            cache_root_from(None, os(""), os("/home/u")),
            PathBuf::from("/home/u/.cache/stet")
        );
        assert_eq!(
            cache_root_from(None, None, os("/home/u")),
            PathBuf::from("/home/u/.cache/stet")
        );
    }

    #[test]
    fn the_images_are_under_the_cache_root() {
        assert_eq!(tiles_dir(), cache_root().join("tiles-rs"));
    }
}

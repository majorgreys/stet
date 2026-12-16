//! `stet --licenses`: the licences of what the binary carries.

/// stet's own licence, then the crates the binary is built from, the notice
/// of the fonts compiled in, and the text of every licence the crates carry.
/// `tests/notices.rs` writes the file and checks that it matches `Cargo.lock`.
pub const NOTICES: &str = include_str!("../NOTICES.txt");

#[cfg(test)]
mod tests {
    use super::NOTICES;

    #[test]
    fn licenses_start_with_stets_own() {
        let own = include_str!("../LICENSE");
        let (head, rest) = NOTICES.split_once("\n\n").expect("a heading");
        assert_eq!(head, "stet carries the software below. stet itself:");
        assert!(rest.starts_with(own));
    }

    #[test]
    fn licenses_name_typst_and_ratatui() {
        let line = |start: &str| {
            NOTICES
                .lines()
                .find(|l| l.starts_with(start))
                .unwrap_or_else(|| panic!("no line for {start}"))
        };
        assert_eq!(line("typst 0."), "typst 0.15.1: Apache-2.0");
        assert!(line("ratatui 0.").ends_with(": MIT"));
        let vendored = line("ratatui-image ");
        assert!(vendored.contains(": MIT"), "{vendored}");
        assert!(vendored.contains("vendored"), "{vendored}");
        assert!(vendored.contains("patches"), "{vendored}");
    }

    #[test]
    fn licenses_include_the_font_notice() {
        for needle in [
            "SIL OPEN FONT LICENSE Version 1.1",
            "Libertinus Serif fonts",
            "NewComputerModern fonts",
            "DejaVu fonts",
        ] {
            assert!(NOTICES.contains(needle), "{needle}");
        }
    }

    #[test]
    fn licenses_include_the_texts_the_crates_name() {
        for needle in [
            // Apache-2.0, MIT, BSD, Zlib, Unicode-3.0, MPL-2.0, BSL-1.0, CC0
            "TERMS AND CONDITIONS FOR USE, REPRODUCTION, AND DISTRIBUTION",
            "Permission is hereby granted, free of charge, to any person obtaining",
            "Redistribution and use in source and binary forms",
            "This software is provided 'as-is', without any express or implied",
            "UNICODE LICENSE V3",
            "Mozilla Public License Version 2.0",
            "Boost Software License - Version 1.0",
            "CC0 1.0 Universal",
        ] {
            assert!(NOTICES.contains(needle), "{needle}");
        }
    }

    /// The text names crates and files, never where they were on the machine
    /// that wrote it.
    #[test]
    fn licenses_carry_no_local_paths() {
        assert!(!NOTICES.contains(".cargo/registry"));
        assert!(!NOTICES.contains(env!("CARGO_MANIFEST_DIR")));
    }
}

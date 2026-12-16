# Design

## Context

- **The size today.** `Settings::from_vars` in `src/typeset.rs` reads `STET_SIZE` with a default of 18 (`num("STET_SIZE", 18.0)`). It does not know the device. The caller sets `margin` afterwards for the phone, which has no side margin of its own.
- **The device.** `rex.rs` gives `Device::Phone` when the pane's owner is the iOS app. stet asks at the start and on a resize that changes the columns or the cells, and the settings are read again then.
- **The key.** A row's key already takes in the type settings, the size among them, so a change of size typesets the rows again and the cache keeps both devices' images.
- **The phone's pane.** 44 columns of 25×55 px cells at scale 2: a page of 42 columns, 525 logical px. At 18 px a line holds about 60 characters; at 26 px about 40. 38 × 26 = 988 px is wider than the page, so the column is still the page's whole width.
- **The bar.** The phone's buttons are typeset by the style's `bar` from `small(ctx)`, so they follow the body size.
- **The subtitle.** `doc.rs` makes `Block::Subtitle { text }` with the paragraph's line ends in it (the golden fixtures hold `"A subtitle\nin two lines"`). `typeset.rs` passes that text to `s.subtitle(ctx, …)` as a string, and Typst sets a line end in a string as a break. Review quotes take the text from the block, not from the page.
- **The build.** `bin/build-release` runs `cargo build --release --locked`. `strip = true` does not remove the paths of panic locations (`/Users/NAME/.cargo/registry/src/…`, and the repository's own).

## Goals / Non-Goals

**Goals:**
- Body text on the iPhone at about the size iOS sets its own, with nothing to configure.
- The Mac unchanged to the pixel: `tests/pixels.rs` and `tests/golden.rs` pass as they are.
- A subtitle that wraps where the column ends.
- A 0.1.0 binary with no home path in it.

**Non-Goals:**
- The paragraph gaps, inline code and the body face (the rest of "Easier to read").
- A setting for the phone's size apart from `STET_SIZE`.
- Rebuilding the binaries of the three private releases. `public-release` decides what becomes of those releases.

## Decisions

- **The default is the device's, in one place.** `Settings::from_vars` takes the device (or the default size) from its caller, and two constants name the sizes: 18.0 and 26.0. *Instead of* a default applied after the fact, as `margin` is: `num` must know the default, because a `STET_SIZE` that is no number keeps it.
- **26 px is a constant, not a derivation.** *Instead of* working the size out from the cell (a fraction of the 55 px row) or from a target of characters a line: the cell follows the font size the user set in Rex for the terminal, which says nothing about how large a typeset page should be, and one number is easy to judge on glass and to change. Tahir chose 26 "for now".
- **`STET_SIZE` is the same variable on both devices.** A user who sets it for the Mac gets it on the phone as well. *Instead of* a `STET_SIZE_PHONE`: nobody has asked, and the variable is set in the pane's environment, which a user can set per pane.
- **The subtitle is joined when it is typeset.** `typeset.rs` replaces each line end in the subtitle's text with a space as it builds the page; the block's text, the goldens, the id and the review quotes do not change. A hard break in the subtitle (a line that ends in two spaces or a backslash) stays a break. *Instead of* joining in `doc.rs`: the golden fixtures hold the text with its line end, as the TypeScript stet made it of the same source, and a quote of the subtitle would change.
- **`VERSION` goes to `rs-7`.** The typesetting of a subtitle changes, and cached images are never invalidated, so the key must change. Every block is typeset once more on first show, to the same pixels where it is not a several-line subtitle.
- **The build remaps three prefixes** with `RUSTFLAGS=--remap-path-prefix`: the repository's root to `stet`, `$CARGO_HOME` (or `~/.cargo`) to `cargo`, and `$HOME` to `~`. After the build the script searches the binary for `$HOME` and refuses the release if it is there, as it refuses one whose `--licenses` is not `NOTICES.txt`. *Instead of* `-Ztrim-paths`: it needs a nightly toolchain.
- **The remap changes `RUSTFLAGS`, so the release build no longer shares its artefacts with `cargo build --release`** in the same `target`. The script gives its build a target directory of its own (`target/dist`), so `bin/stet`'s build is not thrown away by a release.

## Risks / Trade-offs

- **26 px is wrong on another phone.** A smaller or larger iPhone has other cells and another width. → One constant, judged on the iPhone 15 Pro; `STET_SIZE` is the way out; reports after the release say whether a rule is needed.
- **An iPad gets 26 px.** It reports `ios`. On its wide page the column's measure (38 × 26 px) holds, so lines are not long, only large. → Accepted, as its margins were; said in the README.
- **Fewer lines on a screen.** At 26 px the phone shows about two thirds of the lines it did. → That is the point; the paragraph gaps stay open in the roadmap.
- **The bar's labels may not fit.** → The spec has a scenario for 44 columns; if they do not fit, the bar keeps a size of its own in the style and the scenario stays.
- **A user's style that reads `ctx.size`.** It gets 26 on the phone with no change of its own. → Intended; the styles spec already has the style follow the body size.

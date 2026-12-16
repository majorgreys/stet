# Tasks

Commits are titled `phone-body-size X.Y: …` and end with the Co-Authored-By line of the agent that helped write them.

## 1. The body size by device

- [x] 1.1 `Settings::from_vars` takes the device's default size from its caller. Two constants in `src/typeset.rs` name them, `SIZE_MAC` (18.0) and `SIZE_PHONE` (26.0), with a doc comment that says why the phone's is larger. The app passes the phone's when its `Device` is `Phone`, where it already clears `margin`. Tests in `src/typeset.rs`:
  - with no `STET_SIZE` the size is 18 for the Mac and 26 for the phone;
  - `STET_SIZE=20` is 20 for both;
  - `STET_SIZE=big` is the device's default, and an empty value is 0 for both.

  An app test beside the device tests: a pane that moves from the Mac to the phone asks for rows typeset at 26, and back at 18. `cargo test` passes, `tests/pixels.rs` and `tests/golden.rs` unchanged. Commit.
- [x] 1.2 The phone's bar at 26 px. A test typesets the bar for a 44-column phone pane (1050 × 55 px) and checks that it compiles with its five labels and that none is clipped (the labels' widths from the style, or the bar's image compared with one at 18 px for overflow). If they do not fit, `house.typ`'s `bar` takes a size of its own and the test holds that. Commit.

## 2. The subtitle

- [x] 2.1 `typeset.rs` sets a subtitle's text with each line end replaced by a space. `doc.rs`, the block's text and the goldens stay. `VERSION` becomes `rs-7`. Tests:
  - the page built for `_A subtitle\nin two lines_` calls `s.subtitle` with "A subtitle in two lines";
  - a render test (`tests/render.rs`) at a width that fits it gives a subtitle one line high;
  - `tests/golden.rs` passes unchanged; `tests/pixels.rs` passes (no fixture has a subtitle over several lines).

  Commit.

## 3. The release build

- [x] 3.1 `bin/build-release` builds with the three prefixes remapped, into `target/dist`, and after the build refuses the release when the binary holds `$HOME` (`grep -a -c`), leaving the last good `dist/stet` as the other refusals do. Test: run it; `strings dist/stet | grep -c "$HOME"` is 0, `dist/stet --version` and `dist/stet --licenses` work, and a panic location in the binary reads `cargo/registry/…`. Commit.

## 4. On glass

- [ ] 4.1 Tahir reads `sample/layered.md` and one real agent plan on the iPhone 15 Pro with the built binary, light and dark (`STET_DARK=1`), and judges:
  - the body size (26, or another number, which then replaces the constant, the specs' and the README's);
  - the subtitle over several lines;
  - the bar's buttons, and a note written with the keyboard up.

  The Mac's pane shows the same documents as before. `verify/verify.sh` passes on the Mac. The roadmap records what was seen. Commit.

## 5. stet 0.1.0

- [x] 5.1 The version is 0.1.0 in `Cargo.toml`, `Cargo.lock`, the README (`--version`, the install line, "Not in" section as it applies) and the skill if it names one. The README's `STET_SIZE` row gives both defaults and says an iPad gets the phone's. `docs/roadmap.md` ticks the size and the subtitle under "Easier to read" and leaves the rest open. `cargo test` passes; `STET_UPDATE_NOTICES` is not needed unless a crate changed. Commit.
- [x] 5.2 (16 Dec: the release `v0.1.0` is on GitHub with `dist/stet`; the binary downloaded from it prints `stet 0.1.0` and is byte for byte the one built.) Tahir approves; then `bin/build-release`, the tag `v0.1.0` and a GitHub release with `dist/stet`, as for the private releases. If `public-release`'s history rewrite comes first, the tag is made after it. Test: the binary downloaded from the release prints `stet 0.1.0`.

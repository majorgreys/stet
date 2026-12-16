# Proposal

## Why

The phone is the part of stet to show when it goes public (`public-release`), and today its page is too small to read with ease. The body size is one number for every device, 18 px. On the iPhone 15 Pro (44 columns of 25×55 px cells, scale 2) that is 36 device px, about 12 pt, where iOS sets body text at 17 pt, and a line holds about 60 characters. The roadmap has this open under milestone 6, "Easier to read".

A screenshot of 14 Dec also shows a subtitle written over three source lines typeset as three short lines: the subtitle keeps the file's line ends as breaks, where a paragraph makes them spaces.

The release binary carries the builder's home path in its panic locations, since `bin/build-release` builds without `--remap-path-prefix`. The first public binary should not.

## What Changes

- **The body size has a default per device**: 18 px on the Mac, as now, and 26 px on the phone (52 device px, about 17 pt, about 40 characters a line on the 525 px page). `STET_SIZE` overrides it on both. Tahir chose 26 "for now" (14 Dec) and judges it again on the built binary before the release.
- **A subtitle's line ends are spaces** when it is typeset. Its text in a quote and in the review file is unchanged.
- **`bin/build-release` remaps** the repository's, cargo's and the home folder's paths, and refuses a binary that still holds the home path.
- **stet 0.1.0**: the version, the README and the roadmap, and a release with the binary, made as the private releases were.

Out of scope:
- the rest of "Easier to read": the paragraph gaps, the tinted boxes of inline code, Literata as the body face. They stay open in milestone 6;
- the Mac's pages, which do not change by a pixel;
- a size per device that the user sets (two variables, or a key in `config.toml`): `STET_SIZE` stays one number for the pane it is set in;
- the iPad as a device of its own: it reports `ios` and gets the phone's page and size, as `page-margins-on-paper` accepted;
- `one-piece-height`, which is independent and may land before or after.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `settings`: the default body size is the device's; `STET_SIZE` that is no number keeps the device's default.
- `typesetting`: the phone's page is typeset at 26 px unless `STET_SIZE` says otherwise, and a move between devices changes the size with the layout.
- `document`: a subtitle over several lines is set as one run of text.

## Impact

- `src/typeset.rs` (`Settings`, the subtitle's row, `VERSION` to `rs-7`), `src/app` where `Settings` is made for the device, `src/styles/house.typ` only if the phone's bar no longer fits.
- `bin/build-release`, `Cargo.toml` and `Cargo.lock` (0.1.0), `README.md`, `docs/roadmap.md`, `skills/` if it names the version.
- `one-piece-height` also modifies the settings requirement "Nothing needs to be set" (the budgets). Whichever change is archived second carries both edits.
- Needs Tahir at the iPhone to judge the size, light and dark.

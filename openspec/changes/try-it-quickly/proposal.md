# Proposal

## Why

Someone who wants to try stet runs four commands to install it, needs `~/.local/bin` on the `PATH`, and then needs a markdown file of their own before stet shows anything. Rex has no way for a program to be installed or found through it (its docs describe no plugins, and "a block is always a terminal"), so the shortening has to be stet's own. Rex's own install on Linux is one line of `curl … | sh`; stet's can be the same, and the first page a newcomer sees can come out of the binary.

## What Changes

- **`install.sh`**, at the root of the repository: one line installs the latest released binary. It refuses anything but macOS on Apple Silicon, puts `stet` in `~/.local/bin` (`STET_BIN` names another folder), checks that the file runs, and says what is missing (the folder on the `PATH`, `rex`) and what to type next.
- **`stet demo`**: shows a short document that is compiled into the binary, in the current pane. The document is a tour: what the keys do, with a table, code, a diagram, a task list and a footnote to try them on. It is written to the cache folder, so notes on it have a file to go beside.
- The README's "Install" leads with the one line and `stet demo`; the four commands stay as the way to do it by hand.

Out of scope: a Homebrew tap (a second repository to keep in step; when someone asks), builds for Intel Macs or Linux, an uninstall command, and `stet demo` options (a style, another document).

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `cli`: the usage gains `stet demo`; `stet demo` and `install.sh` are specified.

## Impact

- New: `install.sh`, `sample/demo.md`, `src/demo.rs`.
- Changed: `src/main.rs`, `src/cli.rs` (the usage), `src/lib.rs`, `tests/cli.rs`, `README.md`, `ARCHITECTURE.md`'s module table, `openspec/specs/cli/spec.md` on archive.
- The binary's version stays 0.1.0 while the repository is not yet public: the release is built again with `stet demo` in it. Tahir approves replacing the tag and the release.

# Tasks

Commits are titled `try-it-quickly X.Y: …` and end with the Co-Authored-By line of the agent that helped write them.

## 1. The tour

- [x] 1.1 `sample/demo.md`, "A tour of stet": the keys to move, select, quote, note, fold, search and make a PDF, each with something on the page to try it on (a table, code, a diagram, a task list, a footnote), in the layered shape the skill teaches. `src/demo.rs` compiles it in and writes it to `demo/stet-tour.md` under the cache folder. `stet demo` in `src/main.rs`; the usage in `src/cli.rs` gains its line. Tests: the file written is the document; the document has a title, names no image file and no web address to fetch; `stet demo x` exits 2 with the usage. `cargo test` passes. Commit.

## 2. The installer

- [x] 2.1 `install.sh` as the spec says, in POSIX `sh`. Test in `tests/cli.rs`, on macOS with Apple Silicon: with `STET_URL` a `file://` address of the built binary and `STET_BIN` a fresh folder, the script installs a file that prints the version and says where it is; with `STET_URL` an address that is not there, it exits 1 and leaves no file. Commit.

## 3. The words

- [x] 3.1 The README's "Install" leads with the one line and `stet demo`; "Quick start" names `stet demo`; the command-line table has it. `ARCHITECTURE.md`'s module table has `demo.rs`. Test: every relative link in the README resolves. Commit.

## 4. The release

- [x] 4.1 (16 Dec: the tag and release were made again with `stet demo` in the binary; with the repository public, the one line run with an empty environment and a fresh `STET_BIN` installed the release's binary, byte for byte, and `stet demo` from it showed the tour in a Rex pane.) Tahir approves; `bin/build-release`, and the tag `v0.1.0` and its release are made again from this commit, since the repository is not yet public. Test: the binary downloaded from the release runs `stet --version`, and its usage has `stet demo`. After the repository is public: the one line, run from a shell with no GitHub credentials and `STET_BIN` a fresh folder, installs it.

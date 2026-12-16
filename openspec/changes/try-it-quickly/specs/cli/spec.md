## MODIFIED Requirements

### Requirement: A wrong command line prints the usage and exits 2
When `stet` is run with no file, with two files, with a flag it does not know (anything else starting with `--`), or with `--agent` or `--style` as the last argument with no value, stet SHALL print its six-line usage, which starts `usage: stet FILE [--agent BLOCK] [--style NAME]`, on stderr and exit 2. There is no help flag: `--help` is an unknown flag.

#### Scenario: No arguments
- **WHEN** the user runs `stet` with no arguments
- **THEN** stderr has the usage, with one line each for `stet FILE`, `stet open`, `stet demo`, `stet skill`, `stet style` and `stet --version | --licenses`
- **AND** the exit code is 2

#### Scenario: Two files
- **WHEN** the user runs `stet a.md b.md`
- **THEN** stet prints the usage on stderr and exits 2

#### Scenario: A flag without its value
- **WHEN** the user runs `stet a.md --style`
- **THEN** stet prints the usage on stderr and exits 2

#### Scenario: --help
- **WHEN** the user runs `stet --help`
- **THEN** stet prints the usage on stderr and exits 2

#### Scenario: -h
- **WHEN** the user runs `stet -h` and there is no file named `-h`
- **THEN** `-h` is taken as the file's name: stet prints a line starting `stet: -h: ` on stderr and exits 1

## ADDED Requirements

### Requirement: stet demo shows a document that comes with stet
`stet demo` SHALL write the tour document that is compiled into stet to `demo/stet-tour.md` under stet's cache folder, replacing one that is there, and show it in the current pane as `stet FILE` would, with `STET_AGENT` as the agent's pane when it is set. The document SHALL need no other file and no network. When the file cannot be written, stet SHALL print `stet demo: ` and the reason on stderr and exit 1. With any argument after `demo`, stet SHALL print the usage on stderr and exit 2. A file named `demo` is shown with `stet ./demo`.

#### Scenario: The first try
- **WHEN** the user runs `stet demo` in a Rex pane
- **THEN** the pane shows the tour, titled "A tour of stet"
- **AND** the file `demo/stet-tour.md` under the cache folder holds the document

#### Scenario: An edited tour is put back
- **WHEN** the tour's file was changed, and the user runs `stet demo` again
- **THEN** the file holds the document as it came with stet

#### Scenario: An argument
- **WHEN** the user runs `stet demo plan.md`
- **THEN** stet prints the usage on stderr and exits 2

### Requirement: install.sh installs the latest released binary
The script `install.sh` of the repository SHALL download the binary `stet` of the latest GitHub release, check that it runs by its `--version`, and move it to `stet` in `~/.local/bin`, or in the folder `STET_BIN` names, making the folder when it is not there. It SHALL print `stet VERSION installed at PATH` and then what to type next, `stet demo`. When the folder is not on the `PATH` it SHALL say so, with the line that adds it. When `rex` is not on the `PATH` it SHALL say that stet needs Rex, with the address of Rex's installation page; neither stops the install. On anything but macOS on Apple Silicon it SHALL print `install.sh: stet is built for macOS on Apple Silicon only (this is SYSTEM MACHINE)` on stderr and exit 1, having downloaded nothing. When the download fails or the file does not run, it SHALL say which on stderr, leave no file in the folder, and exit 1. `STET_URL` names another address to download from.

#### Scenario: A Mac with Rex
- **WHEN** the user runs `curl -fsSL https://raw.githubusercontent.com/majorgreys/stet/main/install.sh | sh` on a Mac with Apple Silicon, with `~/.local/bin` on the `PATH`
- **THEN** `~/.local/bin/stet` is the latest release's binary
- **AND** the last lines printed are `stet VERSION installed at ~/.local/bin/stet` (the path in full) and the hint to run `stet demo`

#### Scenario: Another folder
- **WHEN** `STET_BIN=/opt/tools` is set and the script runs
- **THEN** the binary is `/opt/tools/stet`

#### Scenario: The folder is not on the PATH
- **WHEN** the folder the binary went to is not on the `PATH`
- **THEN** the script says so and prints the `export PATH=…` line that adds it
- **AND** the exit code is 0

#### Scenario: Not a Mac with Apple Silicon
- **WHEN** the script runs on Linux
- **THEN** stderr is `install.sh: stet is built for macOS on Apple Silicon only (this is Linux x86_64)` and the exit code is 1

#### Scenario: The download fails
- **WHEN** the address answers with an error
- **THEN** stderr has a line starting `install.sh: could not download`, the folder has no new file, and the exit code is 1

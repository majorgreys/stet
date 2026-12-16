# cli Specification

## Purpose
The `stet` command line is how a user or a coding agent starts stet and manages what goes with it. It shows a markdown file in the current pane or, from an agent's Rex pane, in a new pane beside it; it installs the agent skill, lists and prints styles, and prints the version and the licence notices. Each command reports failure with an exit code and one message on stderr.

## Requirements

### Requirement: stet FILE shows a file in the current pane
`stet FILE [--agent BLOCK] [--style NAME]` SHALL show `FILE` in the pane it is run in and exit 0 when the user quits. `FILE`, `--agent` and `--style` MAY come in any order, and each flag MAY be written `--flag VALUE` or `--flag=VALUE`.

#### Scenario: A file alone
- **WHEN** the user runs `stet plan.md`
- **THEN** stet shows `plan.md` in this pane with no agent pane to send to and no style named on the command line

#### Scenario: Flags before the file, with `=`
- **WHEN** the user runs `stet --agent=block:1 --style=tufte plan.md`
- **THEN** stet shows `plan.md` with the agent pane `block:1` and the style name `tufte`, as `stet plan.md --agent block:1 --style tufte` does

### Requirement: The agent pane is the value of --agent
The pane that quotes and notes go to SHALL be the value of `--agent` when it is given. An empty `--agent` value MUST count as no agent pane, also when `STET_AGENT` is set.

#### Scenario: An empty --agent with STET_AGENT set
- **WHEN** `STET_AGENT` is `block:2` and the user runs `stet plan.md --agent ''`
- **THEN** stet runs with no agent pane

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

### Requirement: An org file is refused by its name
When the file's extension is `org`, in any letter case, `stet FILE` SHALL print `stet: org files are not read by stet VERSION (markdown only)` on stderr, with stet's version for `VERSION`, print nothing on stdout, and exit 1 without showing a page.

#### Scenario: stet notes.org
- **WHEN** the user runs `stet notes.org` or `stet NOTES.ORG` with stet 0.1.0, and the file exists
- **THEN** stderr is `stet: org files are not read by stet 0.1.0 (markdown only)`
- **AND** stdout is empty and the exit code is 1

#### Scenario: org elsewhere in the name
- **WHEN** the user runs `stet notes.org.md`
- **THEN** the file is not refused as an org file

### Requirement: A failure to show the file exits 1 with a line on stderr
When `stet FILE` cannot read `FILE`, or fails while running, stet SHALL print one line starting `stet: ` on stderr and exit 1. A file that cannot be read MUST be reported before stet takes over the terminal.

#### Scenario: The file is not there
- **WHEN** the user runs `stet missing.md` and there is no such file
- **THEN** stderr has a line starting `stet: missing.md: ` followed by the system's reason
- **AND** the exit code is 1 and no page is shown

### Requirement: --version prints the version
`stet --version` and `stet -V`, each as the only argument, SHALL print `stet VERSION` on stdout and exit 0.

#### Scenario: --version
- **WHEN** the user runs `stet --version` or `stet -V` with stet 0.1.0
- **THEN** stdout is `stet 0.1.0` and the exit code is 0

#### Scenario: --version with another argument
- **WHEN** the user runs `stet --version plan.md`
- **THEN** stet prints the usage on stderr and exits 2

### Requirement: --licenses prints the licence notices
`stet --licenses`, as the only argument, SHALL print the licence notices compiled into the binary on stdout and exit 0: stet's own licence first, then the crates it is built from with their licences, the notice of the fonts compiled in, and the licence texts. It MUST exit 0 also when the reader of its output stops early.

#### Scenario: The notices start with stet's own licence
- **WHEN** the user runs `stet --licenses`
- **THEN** the first line of stdout is `stet carries the software below. stet itself:`
- **AND** after a blank line comes the text of stet's `LICENSE` file
- **AND** the exit code is 0

#### Scenario: Piped to head
- **WHEN** the user runs `stet --licenses | head`
- **THEN** stet exits 0

### Requirement: stet open shows a file in a new pane beside the agent's
`stet open FILE [--focus] [--style NAME]`, run in a Rex pane, SHALL ask `rex` to split a pane to the right of the pane named by `REX_BLOCK`, at ratio 45 and with the label `stet`, and to run this same stet binary there on the full path of `FILE` with `--agent` set to that `REX_BLOCK`. The new pane's working directory SHALL be the file's folder. On success stet SHALL print `stet: showing PATH in BLOCK` on stdout and exit 0.

#### Scenario: Opening a plan from an agent's pane
- **WHEN** `REX_BLOCK` is `AG` and the agent runs `stet open plan.md` in `/work`
- **THEN** stet runs `rex run -b AG --split right --ratio 45 --focus=false --label stet --cwd /work --json -- STET /work/plan.md --agent AG`, where `STET` is the path of the running stet
- **AND** with `S1` as the new pane, stdout is `stet: showing /work/plan.md in S1`
- **AND** the exit code is 0

### Requirement: The new pane takes the focus only with --focus
`stet open` SHALL leave the focus on the agent's pane (`--focus=false` to `rex run`) unless `--focus` is given, and then SHALL give the focus to the new pane (`--focus=true`).

#### Scenario: Without --focus
- **WHEN** the agent runs `stet open plan.md`
- **THEN** the focus stays on the agent's pane

#### Scenario: With --focus
- **WHEN** the agent runs `stet open plan.md --focus`
- **THEN** the new stet pane has the focus

### Requirement: stet open passes --style on
When `stet open` is given `--style NAME` or `--style=NAME`, the stet in the new pane SHALL be run with `--style NAME` after its `--agent`. When no style is given, the new pane's stet MUST be run with no `--style`.

#### Scenario: A style is named
- **WHEN** the agent runs `stet open plan.md --style tufte`
- **THEN** the command run in the new pane ends `--agent AG --style tufte`

#### Scenario: No style is named
- **WHEN** the agent runs `stet open plan.md`
- **THEN** the command run in the new pane ends `--agent AG`

### Requirement: One stet pane per agent pane
`stet open` SHALL record the pane it opens in the file `panes/<agent>` of stet's cache folder, where `<agent>` is the `REX_BLOCK` with every character but letters, digits, `_` and `-` made `_`. Before it opens a new pane it SHALL close, with `rex block close`, the pane recorded there for the same agent pane. It MUST NOT close a pane recorded for another agent pane, and MUST NOT close the agent's own pane when that is what the record names.

#### Scenario: Opening a second file
- **WHEN** an agent in pane `AG` ran `stet open a.md`, which opened pane `S1`, and now runs `stet open b.md`, which opens `S2`
- **THEN** stet runs `rex block close S1` before it opens the new pane
- **AND** `panes/AG` in the cache folder holds `S2`

#### Scenario: Another agent pane
- **WHEN** pane `AG` has a stet pane `S1` and an agent in pane `AG2` runs `stet open a.md`
- **THEN** `S1` is not closed

#### Scenario: The record names the agent's own pane
- **WHEN** `panes/AG` holds `AG` and the agent in `AG` runs `stet open a.md`
- **THEN** stet closes no pane

### Requirement: stet open closes a pane opened under the name tbv
`stet open` SHALL also read the record `panes/<agent>` in the folder `tbv` beside stet's cache folder, close the pane it names, and delete that record.

#### Scenario: A pane a tbv open recorded
- **WHEN** `tbv/panes/AG` beside the cache folder holds `T1` and the agent in `AG` runs `stet open plan.md`
- **THEN** stet runs `rex block close T1`
- **AND** the `tbv/panes/AG` file is gone and `panes/AG` in stet's cache folder holds the new pane

### Requirement: stet open needs a Rex pane
When `REX_BLOCK` is unset or empty, `stet open FILE` SHALL print `stet open: run it inside a Rex pane (REX_BLOCK is not set)` on stderr and exit 2, without running `rex`.

#### Scenario: Outside Rex
- **WHEN** `REX_BLOCK` is not set and the user runs `stet open plan.md`
- **THEN** stderr is `stet open: run it inside a Rex pane (REX_BLOCK is not set)`
- **AND** the exit code is 2 and no pane is opened or closed

### Requirement: A wrong stet open command line exits 2
When `stet open` is run with no file, two files, an unknown flag, or `--style` with no value, stet SHALL print `usage: stet open FILE [--focus] [--style NAME]` on stderr and exit 2. This check comes before the check of `REX_BLOCK`.

#### Scenario: No file
- **WHEN** the user runs `stet open` or `stet open --focus`
- **THEN** stderr is `usage: stet open FILE [--focus] [--style NAME]` and the exit code is 2

#### Scenario: An unknown flag
- **WHEN** the user runs `stet open a.md --what`
- **THEN** stderr is `usage: stet open FILE [--focus] [--style NAME]` and the exit code is 2

### Requirement: stet open refuses what it cannot show, before touching any pane
When the file named to `stet open` has the extension `org` in any letter case, stet SHALL print `stet open: org files are not read by stet VERSION (markdown only)` on stderr and exit 1. When the name is not an existing regular file, it SHALL print `stet open: NAME: no such file`, with the name as given, and exit 1. In both cases it MUST NOT run `rex`, so the stet pane opened before stays open and stays recorded.

#### Scenario: An org file
- **WHEN** the agent runs `stet open notes.ORG` with stet 0.1.0, and the file exists
- **THEN** stderr is `stet open: org files are not read by stet 0.1.0 (markdown only)` and the exit code is 1
- **AND** the stet pane opened before is not closed

#### Scenario: A file that is not there
- **WHEN** the agent runs `stet open nope.md` and there is no such file
- **THEN** stderr is `stet open: nope.md: no such file` and the exit code is 1
- **AND** the stet pane opened before is not closed

#### Scenario: A folder
- **WHEN** the agent runs `stet open docs` and `docs` is a folder
- **THEN** stderr is `stet open: docs: no such file` and the exit code is 1

### Requirement: stet open says what rex said when no pane opens
When `rex run` exits with a code other than 0, or its output does not name a new pane, `stet open` SHALL print `stet open: could not read the new pane from rex: ` followed by what `rex` printed on its stdout and stderr, exit 1, and record no pane. The pane opened before has been closed by then, and its record is left as it was.

#### Scenario: rex fails
- **WHEN** `rex run` exits 1 and prints `no such block` on stderr
- **THEN** stderr of stet is `stet open: could not read the new pane from rex: no such block`
- **AND** the exit code is 1 and no `panes/<agent>` file is written

#### Scenario: rex fails with a stet pane open
- **WHEN** `panes/AG` holds `S1`, the agent in `AG` runs `stet open b.md`, and `rex run` fails
- **THEN** stet has run `rex block close S1` before `rex run`
- **AND** `panes/AG` still holds `S1`

### Requirement: stet skill setup installs the skill for the agents it finds
`stet skill setup` SHALL write the skill compiled into stet, with a line marking it as installed by stet after its frontmatter, to `skills/stet/SKILL.md` under Claude Code's folder (`CLAUDE_CONFIG_DIR`, else `~/.claude`) when that folder exists, and to `~/.agents/skills/stet/SKILL.md` when any of `~/.agents`, `~/.codex`, `opencode` under `XDG_CONFIG_HOME` (else `~/.config`) or `~/.pi` exists. `install` is another name for `setup`.

#### Scenario: Claude Code and Codex are there
- **WHEN** `~/.claude` and `~/.codex` exist, no stet skill is installed, and the user runs `stet skill setup`
- **THEN** stdout is `Claude Code: installed  ~/.claude/skills/stet` and `Codex, OpenCode, Pi: installed  ~/.agents/skills/stet`
- **AND** both `SKILL.md` files exist and hold the line `<!-- Installed by "stet skill setup". Remove it with "stet skill remove". -->` after the frontmatter

#### Scenario: Only Claude Code is there
- **WHEN** only `~/.claude` exists and the user runs `stet skill setup`
- **THEN** the skill is installed under `~/.claude/skills/stet` and `~/.agents` is not created

### Requirement: Setup prints one line per place
`stet skill setup` SHALL print one line on stdout for each place it writes: `WHO: installed` where there was no skill, `WHO: updated` where it replaced one, or `WHO: already current` where the skill was already the one this stet installs, then two spaces and the folder, and SHALL exit 0. `WHO` is `Claude Code` or `Codex, OpenCode, Pi`. A folder under `$HOME` is printed with `~` for the home folder, and any other folder in full.

#### Scenario: Setup again after an upgrade
- **WHEN** the installed skill carries stet's marker but differs from the one this stet carries, and the user runs `stet skill setup`
- **THEN** the file is replaced and the line reads `Claude Code: updated  ~/.claude/skills/stet`

#### Scenario: Setup when it is current
- **WHEN** the installed skill is the one this stet installs and the user runs `stet skill setup`
- **THEN** the line reads `Claude Code: already current  ~/.claude/skills/stet`

#### Scenario: A folder outside the home folder
- **WHEN** `CLAUDE_CONFIG_DIR` names an existing folder outside `$HOME` and the user runs `stet skill status`
- **THEN** the line prints that folder's `skills/stet` path whole, not with `~`

### Requirement: Setup leaves alone a stet skill it did not install
When a `skills/stet/SKILL.md` is there without the marker of stet (or of tbv), `stet skill setup` SHALL NOT change it and SHALL print `WHO: FOLDER holds a stet skill stet did not install; left alone (--force replaces it)`. With `--force` as the argument after `setup`, it SHALL replace that file and print `WHO: updated`, two spaces and the folder.

#### Scenario: A skill of the user's own
- **WHEN** `~/.claude/skills/stet/SKILL.md` holds `mine` and the user runs `stet skill setup`
- **THEN** stdout is `Claude Code: ~/.claude/skills/stet holds a stet skill stet did not install; left alone (--force replaces it)`
- **AND** the file still holds `mine` and the exit code is 0

#### Scenario: --force
- **WHEN** the same user runs `stet skill setup --force`
- **THEN** the file holds stet's skill and stdout is `Claude Code: updated  ~/.claude/skills/stet`

### Requirement: stet skill status says the state of each install and writes nothing
`stet skill status`, and `stet skill` with no further argument, SHALL print one line per place, `WHO: STATE`, two spaces and the folder, where `STATE` is `current` (what this stet installs), `outdated` (carries the marker but differs), `missing` (no `SKILL.md`), or `other` (a `SKILL.md` without the marker). It MUST NOT create or change any file.

#### Scenario: Nothing installed
- **WHEN** `~/.claude` and `~/.codex` exist, no skill is installed, and the user runs `stet skill`
- **THEN** stdout is `Claude Code: missing  ~/.claude/skills/stet` and `Codex, OpenCode, Pi: missing  ~/.agents/skills/stet`
- **AND** neither `~/.claude/skills` nor `~/.agents` is created

#### Scenario: After setup
- **WHEN** the user runs `stet skill setup` and then `stet skill status`
- **THEN** the status line reads `Claude Code: current  ~/.claude/skills/stet`

#### Scenario: An installed skill that was edited
- **WHEN** text is added to a `SKILL.md` that stet installed and the user runs `stet skill status`
- **THEN** the line reads `Claude Code: outdated  ~/.claude/skills/stet`

#### Scenario: A skill stet did not install
- **WHEN** `~/.claude/skills/stet/SKILL.md` holds `mine` and the user runs `stet skill status`
- **THEN** the line reads `Claude Code: other  ~/.claude/skills/stet`

### Requirement: stet skill remove removes only what stet installed
`stet skill remove` SHALL delete each `SKILL.md` that carries the marker, and its `stet` folder when nothing else is in it, and print `WHO: removed`, two spaces and the folder. Where there is none it SHALL print `WHO: not installed`. A `SKILL.md` without the marker MUST be left, with the line `WHO: FOLDER was not installed by stet; left alone`. `uninstall` is another name for `remove`.

#### Scenario: Removing an install
- **WHEN** stet's skill is installed for Claude Code, `~/.codex` exists with no skill installed, and the user runs `stet skill remove`
- **THEN** stdout is `Claude Code: removed  ~/.claude/skills/stet` and `Codex, OpenCode, Pi: not installed`
- **AND** `~/.claude/skills/stet` is gone

#### Scenario: A skill stet did not install
- **WHEN** `~/.claude/skills/stet/SKILL.md` holds `mine` and the user runs `stet skill remove`
- **THEN** stdout is `Claude Code: ~/.claude/skills/stet was not installed by stet; left alone` and the file stays

### Requirement: stet skill show prints the skill
`stet skill show` SHALL print the skill compiled into stet on stdout, without the installed-by marker, and exit 0, whether or not any agent is found.

#### Scenario: No agent on the machine
- **WHEN** none of the agents' folders exist and the user runs `stet skill show`
- **THEN** stdout is the text of the skill, with no `Installed by` line, and the exit code is 0

### Requirement: The skill installed under the name tbv is cleaned up
`stet skill setup` and `stet skill remove` SHALL delete a `skills/tbv/SKILL.md` beside the stet skill when it carries tbv's marker, and print `WHO: removed the old tbv skill`, two spaces and its folder. One without that marker MUST be left, with `WHO: FOLDER holds a tbv skill tbv did not install; left alone`. `stet skill status` SHALL report an old tbv skill with a line of its own and delete nothing. A `skills/stet/SKILL.md` that carries tbv's marker counts as stet's own, and is `outdated`.

#### Scenario: Setup after the rename
- **WHEN** `~/.claude/skills/tbv/SKILL.md` carries `<!-- Installed by "tbv skill setup". Remove it with "tbv skill remove". -->` and the user runs `stet skill setup`
- **THEN** stdout has `Claude Code: installed  ~/.claude/skills/stet` and then `Claude Code: removed the old tbv skill  ~/.claude/skills/tbv`
- **AND** `~/.claude/skills/tbv/SKILL.md` is gone

#### Scenario: Status with the old skill there
- **WHEN** the same old skill is there and the user runs `stet skill status`
- **THEN** stdout has the line `Claude Code: the old tbv skill is still installed  ~/.claude/skills/tbv  ("stet skill setup" removes it)`
- **AND** the old skill is still there

#### Scenario: A tbv skill of the user's own
- **WHEN** `~/.claude/skills/tbv/SKILL.md` has no tbv marker and the user runs `stet skill setup`
- **THEN** stdout has `Claude Code: ~/.claude/skills/tbv holds a tbv skill tbv did not install; left alone` and the file stays

### Requirement: stet skill failures
When none of the agents' folders is found, `stet skill setup`, `status` and `remove` SHALL print `stet skill: found no agent (looked for ~/.claude, ~/.agents, ~/.codex, opencode, ~/.pi)` on stderr, exit 1 and create nothing. When setup cannot write a skill it SHALL print `stet skill: cannot write PATH: REASON` on stderr and exit 1.

#### Scenario: No agent found
- **WHEN** the home folder has none of the agents' folders and the user runs `stet skill setup`
- **THEN** stderr is `stet skill: found no agent (looked for ~/.claude, ~/.agents, ~/.codex, opencode, ~/.pi)`
- **AND** the exit code is 1 and the home folder is still empty

#### Scenario: The skills folder cannot be written
- **WHEN** `~/.claude/skills` is a file, not a folder, and the user runs `stet skill setup`
- **THEN** stderr starts `stet skill: cannot write ~/.claude/skills/stet/SKILL.md: ` and the exit code is 1

### Requirement: An unknown stet skill subcommand prints the usage when an agent is found
A subcommand of `stet skill` that stet does not know SHALL print `usage: stet skill [setup [--force]|status|remove|show]` on stderr and exit 2 when at least one agent is found. When none is found it gets the no-agent message and exit 1, as `setup` does.

#### Scenario: An unknown subcommand
- **WHEN** `~/.claude` exists and the user runs `stet skill upgrade`
- **THEN** stderr is `usage: stet skill [setup [--force]|status|remove|show]` and the exit code is 2

#### Scenario: An unknown subcommand with no agent
- **WHEN** the home folder has none of the agents' folders and the user runs `stet skill upgrade`
- **THEN** stderr is `stet skill: found no agent (looked for ~/.claude, ~/.agents, ~/.codex, opencode, ~/.pi)` and the exit code is 1

### Requirement: stet style list prints the styles and marks the active one
`stet style list`, and `stet style` with no further argument, SHALL print one style a line: `house (built in)`, `tufte (built in)`, then the user's styles sorted by name. Each line SHALL start with `* ` for the style a plain `stet FILE` run here would use (`STET_STYLE`, else the `style` of `config.toml`, else `house`; an empty value counts as unset) and with two spaces otherwise. When the active name is no listed style, no line is marked.

#### Scenario: Nothing chosen
- **WHEN** the styles folder holds `zen.typ`, `STET_STYLE` is unset, there is no `config.toml`, and the user runs `stet style`
- **THEN** stdout is `* house (built in)`, then `  tufte (built in)`, then `  zen`
- **AND** the exit code is 0

#### Scenario: STET_STYLE names a style
- **WHEN** `STET_STYLE` is `zen` and `config.toml` has `style = "tufte"`
- **THEN** only the `zen` line starts with `* `

#### Scenario: The config file names a style
- **WHEN** `STET_STYLE` is empty and `config.toml` has `style = "tufte"`
- **THEN** only the `tufte (built in)` line starts with `* `

#### Scenario: A name that is no style
- **WHEN** `STET_STYLE` is `nope` and there is no style of that name
- **THEN** every line starts with two spaces

### Requirement: The user's styles in the list are the NAME.typ files of the styles folder
`stet style list` SHALL list as the user's styles the regular files `NAME.typ` in the styles folder whose `NAME` is a valid style name, less those named `house` or `tufte`. Other files and folders MUST NOT be listed. With no styles folder, the list is the two built-in styles.

#### Scenario: Mixed contents
- **WHEN** the styles folder holds `zen.typ`, `alpha.typ`, `tufte.typ`, `my style.typ`, `notes.txt` and a folder `folder.typ`
- **THEN** `stet style list` prints `house (built in)`, `tufte (built in)`, `alpha` and `zen`, in that order, and nothing else

#### Scenario: No styles folder
- **WHEN** the styles folder does not exist
- **THEN** `stet style list` prints the two built-in styles and exits 0

### Requirement: stet style show prints a style's source
`stet style show NAME` SHALL print the source of the style on stdout exactly as stored, byte for byte, and exit 0. For `house` and `tufte` it MUST print the source compiled into stet, even when the styles folder holds a file of that name. When there is no style `NAME`, it SHALL print `stet style: no style NAME` on stderr and exit 1.

#### Scenario: A built-in style
- **WHEN** the styles folder holds a `house.typ` of the user's and the user runs `stet style show house`
- **THEN** stdout is the built-in house style's source, not the user's file

#### Scenario: A style of the user's
- **WHEN** `zen.typ` in the styles folder has CRLF line ends and no newline at its end, and the user runs `stet style show zen`
- **THEN** stdout is the file's bytes unchanged

#### Scenario: No such style
- **WHEN** the user runs `stet style show nope` and there is no `nope.typ`
- **THEN** stderr is `stet style: no style nope` and the exit code is 1

### Requirement: stet style path prints the styles folder
`stet style path` SHALL print the `styles` folder of the config folder on one line and exit 0, whether or not the folder exists.

#### Scenario: The default place
- **WHEN** `XDG_CONFIG_HOME` is unset, `HOME` is `/Users/me`, and the user runs `stet style path`
- **THEN** stdout is `/Users/me/.config/stet/styles`

#### Scenario: The folder does not exist
- **WHEN** the styles folder has not been made and the user runs `stet style path`
- **THEN** stet prints the path all the same, creates nothing, and exits 0

### Requirement: A wrong stet style command line exits 2
When `stet style` is given a subcommand it does not know, `show` without exactly one name, or an argument after `list` or `path`, stet SHALL print `usage: stet style [list|show NAME|path]` on stderr and exit 2.

#### Scenario: show with no name
- **WHEN** the user runs `stet style show`
- **THEN** stderr is `usage: stet style [list|show NAME|path]` and the exit code is 2

#### Scenario: An extra argument
- **WHEN** the user runs `stet style list house` or `stet style path x`
- **THEN** stderr is `usage: stet style [list|show NAME|path]` and the exit code is 2

### Requirement: bin/stet builds stet from the repository when it is stale, then runs it
The script `bin/stet` of the repository SHALL run `target/release/stet` with the arguments it was given. When that binary is missing or older than the sources or the files it embeds, it SHALL first build it with `cargo build --release --locked`, with cargo's output on stderr. When a build is needed and `cargo` is not on the `PATH`, it SHALL print `stet: no cargo on PATH to build stet with (https://rustup.rs)` on stderr and exit 1.

#### Scenario: The first run from a clone
- **WHEN** the user runs `bin/stet --version` in a fresh clone, with cargo installed
- **THEN** stet is built in release, with cargo's lines on stderr
- **AND** stdout is only `stet VERSION`

#### Scenario: A build is needed and there is no cargo
- **WHEN** the binary is missing, `cargo` is not on the `PATH`, and the user runs `bin/stet plan.md`
- **THEN** stderr is `stet: no cargo on PATH to build stet with (https://rustup.rs)` and the exit code is 1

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

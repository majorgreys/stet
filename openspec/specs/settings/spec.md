# settings Specification

## Purpose
stet is set through `STET_*` environment variables and one config file, `config.toml`, which has one key. This spec names each of them: its values, its default, what it sets, and what stet does with a value it cannot use. It also covers the files stet writes when asked to: the event log of `STET_LOG`, and the `STET_REC` and `STET_BYTES` files used for checks and bug reports.

## Requirements

### Requirement: Nothing needs to be set
stet SHALL run with no `STET_*` variable set and no config file. The defaults are: the `house` style, the light page, a body size of 18 px, normal spacing, text that is not justified, an outline of 0.3 px, an image budget of 9000000 bytes for one image and 67108864 bytes for all, no agent pane, and no log, recording or frame file.

#### Scenario: No variables and no config file
- **WHEN** stet is run on a file with no `STET_*` variable set and no `config.toml`
- **THEN** the page is typeset in the `house` style, light, at 18 px, not compact, not justified, with a 0.3 px outline
- **AND** the budgets are 9000000 and 67108864 bytes
- **AND** no log, recording or frame file is written

### Requirement: STET_AGENT names the agent pane
stet SHALL take `STET_AGENT` as the agent pane when `--agent` is not given. `--agent` goes before it. An empty value is the same as none.

#### Scenario: The variable alone
- **WHEN** stet is run as `stet plan.md` with `STET_AGENT=block:2`
- **THEN** the agent pane is `block:2`

#### Scenario: The flag goes first
- **WHEN** stet is run as `stet plan.md --agent block:1` with `STET_AGENT=block:2`
- **THEN** the agent pane is `block:1`

#### Scenario: An empty value
- **WHEN** stet is run as `stet plan.md` with `STET_AGENT` set to the empty string
- **THEN** stet has no agent pane

### Requirement: STET_STYLE names the style
`STET_STYLE` SHALL name a style. An empty value counts as not set. It is read once, when stet starts.

#### Scenario: An empty variable
- **WHEN** `STET_STYLE` is set to the empty string and `config.toml` has `style = "tufte"`
- **THEN** the style is `tufte`

### Requirement: config.toml is in the config folder
stet SHALL read `config.toml` in its config folder. A file that is not there is not an error and is not logged. A file that is there but cannot be read sets nothing, and the log gets a line `config: ` followed by the error.

#### Scenario: No config file
- **WHEN** there is no `config.toml`
- **THEN** stet starts as usual and the log has no `config:` line

### Requirement: config.toml has one key, style
stet SHALL read one key from `config.toml`: `style`, written as `style = "NAME"` or `style = 'NAME'`, with or without spaces around `=`. Blank lines and lines that start with `#` are passed over, and a `#` comment may follow the value. The value must be a quoted string with no backslash in it and nothing but a comment after it. When `style` is given more than once, the last one that can be read is used.

#### Scenario: A style and a comment
- **WHEN** `config.toml` is a line `# mine` and a line `style = "tufte"`
- **THEN** the config file's style is `tufte` and nothing is logged for the file

#### Scenario: Single quotes, no spaces, a trailing comment
- **WHEN** `config.toml` has the line `style='a-b'  # mine`
- **THEN** the config file's style is `a-b`

#### Scenario: An empty file
- **WHEN** `config.toml` is empty
- **THEN** the config file names no style and nothing is logged for it

### Requirement: What config.toml has besides style is passed over and logged
stet SHALL NOT stop or show an error on the page over the content of `config.toml`. A line with another key is passed over and logged as `config: unknown key KEY`. A line that cannot be read (a `style` whose value is not a quoted string, a table header, a line with no `=` or no key, a key with other characters than letters, digits, `_` and `-`) is passed over and logged as `config: cannot read line N`, where N counts lines from 1. The other lines of the file still count.

#### Scenario: An unknown key beside style
- **WHEN** `config.toml` is `style = 'x'` and then `colour = "red"`
- **THEN** the config file's style is `x`
- **AND** the log has the line `config: unknown key colour`

#### Scenario: A value that is no string, and a table
- **WHEN** `config.toml` is `style = 3` and then `[a]`
- **THEN** the config file names no style
- **AND** the log has the lines `config: cannot read line 1` and `config: cannot read line 2`

#### Scenario: A key with a dot or quotes
- **WHEN** the one line of `config.toml` is `a.b = 1` or `"k" = 1`
- **THEN** the log has the line `config: cannot read line 1`, not an unknown key

#### Scenario: Lines that cannot be read
- **WHEN** the one line of `config.toml` is `style = "a`, or `style = "a" b`, or `style`, or `= "a"`, or `style = a`
- **THEN** the config file names no style
- **AND** the log has the line `config: cannot read line 1`

### Requirement: STET_DARK=1 sets the dark page
stet SHALL use the dark page when `STET_DARK` is exactly `1`, and the light page with any other value or none.

#### Scenario: Dark
- **WHEN** stet is run with `STET_DARK=1`
- **THEN** the page is typeset with the style's dark colours

#### Scenario: Another value
- **WHEN** stet is run with `STET_DARK=true`
- **THEN** the page is light

### Requirement: STET_DENSITY=compact sets tighter spacing
stet SHALL typeset with the compact line and block spacing when `STET_DENSITY` is exactly `compact`, and with the normal spacing with any other value or none.

#### Scenario: Compact
- **WHEN** stet is run with `STET_DENSITY=compact`
- **THEN** the page is typeset compact

#### Scenario: Another value
- **WHEN** stet is run with `STET_DENSITY=tight`
- **THEN** the page is typeset with the normal spacing

### Requirement: STET_JUSTIFY=1 justifies and hyphenates
stet SHALL justify and hyphenate paragraphs when `STET_JUSTIFY` is exactly `1`. With any other value or none the text is ragged on the right.

#### Scenario: Justified
- **WHEN** stet is run with `STET_JUSTIFY=1`
- **THEN** the page is typeset justified

#### Scenario: Not set
- **WHEN** stet is run without `STET_JUSTIFY`
- **THEN** the page is typeset ragged on the right

### Requirement: STET_SIZE sets the body size in px
stet SHALL take `STET_SIZE` as the body size in px, a number that may have a fraction and spaces around it. The default is 18. A value that is not a finite number keeps 18, with no message. An empty value, or one of spaces only, is 0.

#### Scenario: A size
- **WHEN** stet is run with `STET_SIZE=20`
- **THEN** the body size is 20 px

#### Scenario: Not a number
- **WHEN** stet is run with `STET_SIZE=big`
- **THEN** the body size is 18 px and nothing is said

#### Scenario: An empty value
- **WHEN** stet is run with `STET_SIZE` set to the empty string
- **THEN** the body size is 0 px, not 18

### Requirement: STET_EMBOLDEN sets the outline in px
stet SHALL take `STET_EMBOLDEN` as the width of the hairline outline in px, a number that may have a fraction and spaces around it. The default is 0.3. `0` and an empty value turn the outline off. A value that is not a finite number keeps 0.3, with no message.

#### Scenario: Off
- **WHEN** stet is run with `STET_EMBOLDEN=0`
- **THEN** the outline is 0 px, which is off

#### Scenario: An empty value
- **WHEN** stet is run with `STET_EMBOLDEN` set to the empty string
- **THEN** the outline is off

#### Scenario: Not a number
- **WHEN** stet is run with `STET_EMBOLDEN=thin`
- **THEN** the outline is 0.3 px

### Requirement: STET_CACHE names the cache directory
stet SHALL keep its cache in the directory `STET_CACHE` names. Without it, or with an empty value, the cache is `$XDG_CACHE_HOME/stet`, and without an `XDG_CACHE_HOME`, or with an empty one, `~/.cache/stet`.

#### Scenario: STET_CACHE is set
- **WHEN** `STET_CACHE=/c`, `XDG_CACHE_HOME=/x` and `HOME=/home/u`
- **THEN** the cache directory is `/c`

#### Scenario: Only XDG_CACHE_HOME is set
- **WHEN** `STET_CACHE` is not set or empty, and `XDG_CACHE_HOME=/x`
- **THEN** the cache directory is `/x/stet`

#### Scenario: Neither is set
- **WHEN** `STET_CACHE` and `XDG_CACHE_HOME` are not set or empty, and `HOME=/home/u`
- **THEN** the cache directory is `/home/u/.cache/stet`

### Requirement: STET_BUDGET_ONE and STET_BUDGET_ALL set the image budgets in bytes
stet SHALL take `STET_BUDGET_ONE` as the most decoded bytes of one image sent to the terminal (default 9000000) and `STET_BUDGET_ALL` as the most decoded bytes of all the images kept in the terminal at once (default 67108864). Each is a whole number of bytes above 0, read once at startup, and may have spaces around it. Each is read on its own. An empty value is the same as none.

#### Scenario: Both are set
- **WHEN** stet is run with `STET_BUDGET_ONE=2000000` and `STET_BUDGET_ALL=16777216`
- **THEN** the budget for one image is 2000000 bytes and the budget for all is 16777216 bytes
- **AND** nothing is said

#### Scenario: One is set
- **WHEN** stet is run with `STET_BUDGET_ALL=5000000` and no `STET_BUDGET_ONE`
- **THEN** the budget for all is 5000000 bytes and the budget for one image is 9000000 bytes

#### Scenario: An empty value
- **WHEN** `STET_BUDGET_ONE` is set to the empty string or to spaces
- **THEN** the budget for one image is 9000000 bytes and nothing is said

### Requirement: A budget that is not bytes keeps its default and is said in the bar
stet SHALL keep the default for a budget whose value is not a whole number above 0 (`0`, `-1`, `1.5`, `1e6`, `16M`, a number too large to hold), and say so in the bar at startup as `NAME=VALUE is not bytes: using DEFAULT`. When both are bad the two messages are joined with `; `. The other budget is not affected. When the style chosen at startup has a message too (an unknown or broken style, an ignored `house.typ` or `tufte.typ`), that message takes the bar and the budget's is in the log only.

#### Scenario: Both are bad
- **WHEN** stet is run with `STET_BUDGET_ONE=0` and `STET_BUDGET_ALL=16M`
- **THEN** both budgets keep their defaults
- **AND** the bar says `STET_BUDGET_ONE=0 is not bytes: using 9000000; STET_BUDGET_ALL=16M is not bytes: using 67108864`

#### Scenario: One is bad
- **WHEN** stet is run with `STET_BUDGET_ONE=1.5` and `STET_BUDGET_ALL=5000000`
- **THEN** the budget for one image is 9000000 bytes and the budget for all is 5000000 bytes
- **AND** the bar has one message, for `STET_BUDGET_ONE`

#### Scenario: A bad budget and an unknown style
- **WHEN** stet is run with `STET_BUDGET_ONE=0`, `--style nope` and `STET_LOG` set, and there is no style `nope`
- **THEN** the bar says `no style nope: using house`
- **AND** the log has the line `status STET_BUDGET_ONE=0 is not bytes: using 9000000`

### Requirement: STET_LOG names a file that gets one line per event
stet SHALL write one line per event to the file `STET_LOG` names, and write no log without it or with an empty value. The file is started afresh by the first event of a run. An event's text is on one line: a line break in it is written as a space. When the file cannot be made, stet runs as usual and logs nothing.

#### Scenario: A log is asked for
- **WHEN** stet is run on a file with `STET_LOG=/tmp/stet.log`
- **THEN** `/tmp/stet.log` is made, without what it had before, and its first line is `start`, unless watching the file failed: then a `watch failed: …` line comes before it

#### Scenario: No log
- **WHEN** stet is run without `STET_LOG`
- **THEN** no log file is written

#### Scenario: The file cannot be made
- **WHEN** `STET_LOG` names a file in a directory that is not there
- **THEN** stet shows the page as usual and writes no log

### Requirement: The log records what stet did
stet SHALL log these lines: `start` once the file is read; `cell W H` when the size of the terminal's cells is learned or changes; `show KEY-N ID` and `delete KEY-N ID` when piece N of a row's images is shown in or deleted from the terminal as kitty image ID; `retypeset MS` when a typesetting of the page is done; `idle` after a frame when nothing is left to typeset; `status TEXT` when the bar gets a new message; and `style NAME MS` when a style is loaded, with the time in ms.

#### Scenario: A message in the bar
- **WHEN** stet puts a message in the bar, such as that of a budget that is not bytes
- **THEN** the log has the line `status ` followed by the message

#### Scenario: A style is loaded
- **WHEN** stet loads the style `tufte`
- **THEN** the log has a line `style tufte MS`, where MS is the time it took in ms

### Requirement: The log records what stet passed over and what failed
stet SHALL log what it passes over: `config: unknown key KEY`, `config: cannot read line N` and `config: ERROR` for the config file; `styles/NAME.typ is ignored: NAME is built in` for a user style named as a built-in; and `font not found: FAMILY`, once per family, for a font family a page names that no font is there for. It SHALL log `panic …` for a panic, and `watch failed: …` or `watch error: …` when watching a file or folder fails.

#### Scenario: A user style named as a built-in
- **WHEN** the styles folder has a `house.typ`
- **THEN** the log has the line `styles/house.typ is ignored: house is built in`

#### Scenario: A family with no font
- **WHEN** two blocks of the page name the font family `Nowhere Sans`, and no font of that family is there
- **THEN** the log has the line `font not found: nowhere sans` once (the family as Typst names it, in lower case)

### Requirement: STET_REC names a file that gets every byte sent to the terminal
stet SHALL copy every byte it writes to the terminal on standard output into the file `STET_REC` names, started afresh when stet takes the terminal. Without the variable, with an empty value, or when the file cannot be made, nothing is copied and stet runs as usual.

#### Scenario: A recording is asked for
- **WHEN** stet is run with `STET_REC=/tmp/stet.rec`
- **THEN** `/tmp/stet.rec` holds the bytes stet wrote to the terminal, in order

### Requirement: STET_BYTES names a file that gets a line per frame
stet SHALL write a line per frame it draws to the file `STET_BYTES` names, started afresh when stet takes the terminal: `frame N bytes B transmits T ms M write W made K again A`: its number from 1, bytes written, images sent, time in ms, time writing to the terminal in µs, images made, and those of them made again. Bytes written between frames count to the later one. Without the variable, with an empty value, or when the file cannot be made, nothing is written.

#### Scenario: Frames are counted
- **WHEN** stet is run with `STET_BYTES=/tmp/stet.bytes` and draws its first frame
- **THEN** `/tmp/stet.bytes` has a line that starts `frame 1 bytes `

#### Scenario: A frame says its write time and the images it made
- **WHEN** stet is run with `STET_BYTES` set and draws a frame that makes two images
- **THEN** the frame's line ends `write W made 2 again A`, W a whole number and A at most 2

### Requirement: STET_BYTES gets a line for every image made
stet SHALL write `piece NAME ID bytes D sent S decode Td pad Tp encode Te zlib Tz base64 Tb again G` to `STET_BYTES` for each image it makes, before the line of the frame that makes it. NAME is the piece (`KEY-N`, the bar's too), ID its kitty id, D its decoded bytes (w × h × 4), S its transmission's bytes, times in µs (`zlib` and `base64` are part of `encode`), G 1 when NAME was made before at the same width and cell size, else 0.

#### Scenario: An image is made before it is drawn
- **WHEN** a piece comes within a screen of the screen and its image is made, and a later frame draws it
- **THEN** its `piece` line comes before the line of the frame that made it, and the frame that draws it counts it in `transmits`, under the same ID

#### Scenario: A piece deleted and made again
- **WHEN** a piece's image is deleted to keep under `STET_BUDGET_ALL`, and the reader scrolls back to it
- **THEN** its second `piece` line says `again 1`, under a new ID

#### Scenario: A new cell size is not again
- **WHEN** the cell size changes and the pieces on the screen are made anew
- **THEN** their `piece` lines say `again 0`

#### Scenario: A frame that makes nothing
- **WHEN** a frame makes no image
- **THEN** no `piece` line comes before its line, and it ends `made 0 again 0`

### Requirement: STET_BYTES ends with a total when stet is quit
stet SHALL write `total frames F made P sent T unsent U again A decode Td pad Tp encode Te zlib Tz base64 Tb write Tw` as the file's last line when it is quit. F is the frames, P the images made, T the images sent, U those deleted without being sent, A those made again; each time is summed over the `piece` lines, and `write` over the `frame` lines, in µs. A stet that is killed or ends in a panic writes no total.

#### Scenario: stet is quit
- **WHEN** stet is run with `STET_BYTES` set, scrolls, and is quit with `q`
- **THEN** the file's last line starts `total frames `, its `frames` is the number of `frame` lines, its `made` the number of `piece` lines, and its `sent` the sum of the frames' `transmits`

#### Scenario: stet is killed
- **WHEN** stet is run with `STET_BYTES` set and is killed
- **THEN** the file has no `total` line

### Requirement: STET_PAPER chooses the paper of the Mac's PDF
`STET_PAPER=letter` or `STET_PAPER=a4` SHALL set the paper of a PDF made for the Mac. Unset, or with any other value, the paper SHALL be Letter where the locale's country is `US`, `CA` or `MX`, and A4 elsewhere. It SHALL NOT change a PDF made for the phone.

#### Scenario: A4 asked for
- **WHEN** `STET_PAPER=a4` and the locale is `en_US.UTF-8`
- **THEN** the Mac's PDF has A4 pages

#### Scenario: Unset
- **WHEN** `STET_PAPER` is unset and `LANG=en_GB.UTF-8`
- **THEN** the Mac's PDF has A4 pages

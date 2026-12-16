# stet

[![test](https://github.com/majorgreys/stet/actions/workflows/test.yml/badge.svg)](https://github.com/majorgreys/stet/actions/workflows/test.yml)

A coding agent in a pane hands you a 300-line plan as raw markdown on a monospace grid: tables that
wrap, diagrams as source, the top already scrolled away. To push back on one paragraph you enter copy
mode, yank, switch panes, paste and retype the context. So you skim and type "ok", and from a phone you
approve it unread.

**stet** (the proofreader's mark for "let it stand") puts that plan on a typeset page beside the agent.
Each remark is one keystroke that quotes the exact block into the agent's prompt, and what the agent
changes in reply comes back marked. It works the same on the Mac and on the phone, in a
[Rex](https://www.superlogical.com/rex/docs/what-is-rex) pane.

<p align="center">
  <img src="docs/img/phone-0.1.0.png" width="340" alt="stet on an iPhone in Rex: a plan typeset as a page, its summary selected, with a bar of buttons for moving, quoting, notes, the outline and the PDF">
</p>

<p align="center">
  <img src="docs/img/mac-0.1.0.png" alt="stet beside a coding agent in Rex on a Mac: the agent has reordered the rows of a table after a comment sent from stet, and stet marks the table as changed">
</p>

## The review loop

- **One keystroke per remark.** `Enter` puts the selected block's source, word for word, into the
  agent's prompt under `[review plan.md § Section]`. `a` sends a comment, a question or a request to
  revise. Each is also written to a plain file beside the document.
- **The agent's reply is marked.** stet reloads the file when the agent edits it and marks the blocks
  that changed, so you do not read the whole plan again after each revision.
- **The agent opens it.** `stet open plan.md`, run by the agent, splits a pane beside its own. There is
  no window to find and no link to forward.
- **The keys are the ones you know:** `j`/`k`, `Ctrl-d`, `gg`/`G`, `}`/`{`, `/`, and `zM`/`zR` to fold
  the page to its outline and back.
- **The page is worth reading at length:** tables, code, figures, diagrams and footnotes set in
  proportional type, in a style you or an agent can write, with a PDF to take away.

```sh
stet plan.md                          # read it
stet plan.md --agent "$REX_BLOCK"     # review: quotes and notes go to that agent pane
stet open plan.md                     # from an agent's pane: show it in a split beside it
```

## Why a Rex pane

**stet needs Rex, and runs in no other terminal.** A browser preview or an editor plugin can typeset
markdown. The review needs three things they cannot do:

- **Reach the agent's pane.** A quote goes into the agent's prompt with `rex send`, and focus moves
  there, on whichever device you are holding.
- **Follow the session to the phone.** The page is in a pane, so it is wherever your session is, with
  no second app and nothing to sync.
- **Keep your place.** A block is named by what was written, so the selection, the folds and your
  notes survive a resize, a change of style and the move from the Mac to the phone.

The pages are a kind of terminal image that Rex draws on both.
[Installing Rex](https://www.superlogical.com/rex/docs/installation) is in Rex's docs. stet 0.1.0 was
tested with the Rex Mac app 1.0.0, the Rex server and CLI 1.0.1, and Rex for iOS 1.0.2.

## Where it stands

stet 0.1.0 is the first public version. The review loop above is built, and each part of it has a
spec in [openspec/specs](openspec/specs/).

- **Measured:** a key reaches the Mac's screen in a median of 17 ms. On an iPhone over Wi-Fi, 98 of 99
  steps were whole within half a second ([verify/RESULTS.md](verify/RESULTS.md),
  [verify/phone/RESULTS.md](verify/phone/RESULTS.md)).
- **Not measured yet:** the phone on cellular or a slow link, where a new screen is about 1 MB to
  send. That is the next piece of work.
- **Next after it:** review at the level of words (which words the agent changed, and a key to reject
  a change), and keeping your place between opens. [docs/roadmap.md](docs/roadmap.md) has the rest.
- **What it is not:** a general markdown reader. It is for people who run agents in Rex, on a Mac
  with Apple Silicon, and it is one person's tool.

stet is one Rust program, a cargo crate at the root of this repository. It typesets with
[Typst](https://typst.app), which is compiled in, and draws with [ratatui](https://ratatui.rs) and
kitty graphics. [How it works](#how-it-works) is below, and [ARCHITECTURE.md](ARCHITECTURE.md) has
each part.

## Install

**To try it,** in a Rex pane on a Mac with Apple Silicon:

```sh
curl -fsSL https://raw.githubusercontent.com/majorgreys/stet/main/install.sh | sh
stet demo
```

The first line puts the latest release in `~/.local/bin` (`STET_BIN` names another folder) and says
so if that folder is not on your `PATH` or `rex` is missing. The second shows a tour that comes with
stet, so you need no document of your own. [install.sh](install.sh) is short enough to read first.

**By hand,** the same single binary from GitHub Releases:

```sh
mkdir -p ~/.local/bin
curl -L -o ~/.local/bin/stet https://github.com/majorgreys/stet/releases/download/v0.1.0/stet
chmod +x ~/.local/bin/stet
stet --version
```

It needs nothing else of stet's: no Rust, no Typst, no fonts. It does need Rex, with `rex` on the `PATH`
of its panes: stet sends review quotes through it.

- The file is about 52 MB. It unpacks nothing. It writes the page images it makes to `~/.cache/stet/`
  (`STET_CACHE` or `XDG_CACHE_HOME` move that).
- A file that arrived through a browser or AirDrop is quarantined, and macOS refuses to run it. Clear
  that with `xattr -d com.apple.quarantine ~/.local/bin/stet`. A file fetched with `gh`, `curl`, `scp`
  or `rsync` is not quarantined.
- To replace a stet that is running, use `install` or `mv`, not `cp` over the old file: macOS kills a
  signed program whose file was written over.

**From source**, with cargo and nothing else:

```sh
git clone https://github.com/majorgreys/stet && cd stet
ln -s "$PWD/bin/stet" ~/.local/bin/stet
stet --version      # the first run builds stet in release, which takes a few minutes
```

`bin/stet` builds stet when its binary is missing or older than its sources, then runs it. See
[Building](#building).

## Quick start

```sh
stet demo             # a tour that comes with stet
stet FILE.md          # read it in this pane. q quits
stet open FILE.md     # in an agent's Rex pane: a stet pane to its right, reviewing with that agent
stet skill setup      # teach your agents to call stet open, and to read what comes back
```

In stet: `j`/`k` scroll, `}`/`{` (or a click) select a block, `Enter` quotes it into the agent's
prompt, `a` writes a comment on it, `zM` folds the page to its outline (`zR` opens it), `/` searches,
`p` opens the document as a PDF and `q` quits.

## Command line

| Command | What it does |
|---|---|
| `stet FILE [--agent BLOCK] [--style NAME]` | Show `FILE` in this pane. With `--agent` (or `STET_AGENT`), quotes and notes go to that Rex pane. `--style` chooses the look of the pages for this pane. See [Styles](#styles). |
| `stet open FILE [--focus] [--style NAME]` | Show `FILE` in a new pane to the right of this one, reviewing with this one, in that style if one is named. See [From an agent](#from-an-agent). |
| `stet demo` | Show the tour that comes with stet in this pane. It is written to `demo/stet-tour.md` in the cache folder each time, so notes on it have a file to go beside. |
| `stet style [list\|show NAME\|path]` | `list` prints the styles, the built-in ones and yours, with `*` before the one a plain `stet FILE` would use. `show NAME` prints a style's source. `path` prints the folder for styles of your own. `stet style` alone is `list`. |
| `stet skill [setup [--force]\|status\|remove\|show]` | Install, check, remove or print the agent skill. `stet skill` alone is `status`. |
| `stet --version` | Print `stet 0.1.0`. `-V` does the same. |
| `stet --licenses` | Print stet's licence and the licences of everything the binary carries: the Rust crates, Typst and the fonts. |

A usage error exits 2 and prints the usage: `open`, `skill` and `style` print one line of their own.
`stet open` outside a Rex pane exits 2 with a line of its own and no usage. Any other failure exits 1 with a line on stderr.

## Keys

The keys follow vim and helix.

| Keys | Action |
|---|---|
| `j`/`k` or arrows | scroll two lines |
| wheel or swipe | scroll: three lines a notch, one where the cells are tall (48 px or more, as on a phone) |
| `Ctrl-d`/`Ctrl-u` | half a page down / up |
| `Ctrl-f`/`Ctrl-b`, `space`/`b`, PageDown/PageUp | a page down / up |
| `gg` / `G` (or `ge`), Home / End | top / bottom |
| `}`/`{` (or `]p`/`[p`), click or tap | select the next / previous block, or the one clicked |
| `/`, `?` | search forward / backward: type the text, `Enter` |
| `n`/`N` | next / previous match (`N` goes against the search's direction) |
| `zM` / `zR` | fold every section, leaving the outline / open every section |
| `za` or `Tab` | fold or open the section the selected block is in |
| click or tap on a heading's `▸` or `▾` | fold or open that heading's section |
| click or tap on `outline`, at the right of the bar | fold every section; when they are folded, open them all |
| `Enter` or `y`, or a click on the selected block | quote the selected block to the agent |
| `a` | add a note on the selected block: a comment; `Tab` makes it a question or a revision request |
| `c` | ask for a change to the selected block (a revision request) |
| `Esc` | clear the selection; leave a note or a search being typed |
| `p`, or a tap on `pdf` on the phone | make a PDF of the document and open it on the device that shows the pane (see [PDF](#pdf)) |
| `q`, `ZZ`, `Ctrl-c` | quit |

The first key of `gg`, `ge`, `ZZ`, `]p`, `[p`, `zM`, `zR` and `za` waits for the second; any other
second key drops both.

**The bar** on the last line shows the key hints, or what stet has to say. In a narrow pane it shows
only the hints that fit whole. It ends in the word `outline`, which is lit from `zM` (or a tap on the
word) until `zR` (or the next tap). A `zM` that folds nothing does not light it. A message too long to stand clear of the word takes the whole bar,
and the word is not there to tap until the message goes.

<a id="pdf"></a>**A PDF** of the document is one key away. `p` (on the phone, the bar's `pdf` button) makes it in
the active style and hands it to `rex open`, which downloads it to the device showing the pane and
opens it there: Preview on the Mac, a preview on the phone, where its share button saves or sends it.
The bar says `making pdf…`, then `pdf opened`, or `pdf: ` and what went wrong; the pane stays in use
meanwhile. The file has the document's name (`plan.md` gives `plan.pdf`), all of it with folded
sections open, real text that can be searched and copied, and diagrams as drawings. Its shape follows
the device:

- **On the Mac, a print layout:** US Letter or A4 pages with an inch of margin, 11 pt text, dark on
  white whatever the pane's mode, each page's number at its foot, no heading left alone at the foot
  of a page. The paper follows the locale (Letter in the United States, Canada and Mexico, A4
  elsewhere) unless `STET_PAPER` says.
- **On the phone, the page as stet shows it:** pages as wide and as tall as the pane, text at the
  pane's size, in its light or dark mode. Fit to the screen's width it reads as stet does.

The review's quotes and notes are not in it, and there is no command to make one without a pane.

**Search** looks for plain text in each block, ignoring case unless the pattern has a capital letter. A
match selects its block, so `y`, `a` and `c` act on it. It wraps round the ends of the document, saying
`search wrapped`.

## Review

With no agent (no `--agent` or `STET_AGENT`), stet is a previewer: you can select blocks, but on a selected
block Enter, `y`, a click, `a` and `c` only show `preview — no agent (STET_AGENT or --agent)`, and
nothing is written to the review file.

- **Select a block:** click or tap it, press `}`/`{`, or search for it with `/`. A bar appears on the
  left.
- **Quote it to the agent:** click it again, or press Enter or `y`. The block is pasted as a quote into
  the agent's prompt, without being sent, under a `[review doc.md § Section]` line. When stet runs in a Rex pane
  (`REX_BLOCK` is set), the device you're using switches to the agent pane, so you write the comment
  there.
- **Write a note inline:** `a` starts a comment; `Tab` cycles the kind (comment, question, revise) and
  `Esc` cancels. `c` starts a revision request. `Enter` sends the note to the agent as a message, and the
  device switches to the agent pane as after a quote.
- **Record:** every entry is appended to `doc.md.review.jsonl` with the time, kind, block, content
  key, nearest heading and excerpt. Blocks with entries get a blue mark in the right margin.
- **See the answer:** stet re-reads the file when it changes, and marks the changed blocks in amber in
  the right margin.

### From an agent

`stet open FILE.md` is meant to be run by a coding agent in a Rex pane. It splits a pane to the right
of the agent's own (`$REX_BLOCK`), runs stet there with `--agent` pointing back, and keeps focus on the
agent unless `--focus` is given. There is one stet pane per agent pane: opening another file closes the
pane opened before. Without `REX_BLOCK` it exits 2.

`skills/stet/SKILL.md` teaches an agent when to call `stet open` and how to read the review messages it
gets back. Its section "Starting a document" covers an agent asked for a document as the thing you
want ("start a doc on X"): it settles the reader, the question and its answer with you, writes only
the title, the abstract and the headings, opens that in stet, and stops for your review before it
writes any body. A document that falls out of a task (a plan, a report of what it found) is written
whole, with no questions, in the same shape. Its section "Writing a style" covers an agent asked for a
different look ("make my headings sans"): it writes a [style](#styles) file, shows a document in it,
and leaves the built-in styles alone. The binary carries the skill. Install it with:

```sh
stet skill setup     # Claude Code (~/.claude/skills/stet) and ~/.agents/skills/stet (Codex, OpenCode, Pi)
stet skill status    # current, outdated, missing or other (a skill stet did not install), per agent
stet skill remove
stet skill show      # print the skill
```

Setup installs only for agents it finds, and leaves alone a `stet` skill it did not install (`--force`
replaces it). Run setup again after upgrading stet; status says when an install is outdated. Setup
also removes the skill that stet installed under its earlier name, tbv, and `stet open` closes a pane
opened under that name.

## What it shows

stet reads markdown (parsed by [pulldown-cmark](https://github.com/pulldown-cmark/pulldown-cmark)) into
blocks: paragraphs, lists, tables, code, figures and notes. Typst typesets every block into its own
image, and the terminal shows the images with kitty graphics.

| Markdown | Rendered as |
|---|---|
| the first level-1 heading (`# Heading`, or a line underlined with `===`) | title; a paragraph right after it that starts and ends in italics is the subtitle |
| the paragraph right after the title, or after its subtitle, when the title is the file's first block | the abstract: set in from both edges of the text, under a small-caps label, "Abstract" |
| `[^id]` + `[^id]: text` | superscript number, with the notes listed at the end |
| `> quote` + `> — Author` | italic epigraph (other blockquotes stay normal) |
| `![caption](img.png)` on its own line | figure scaled to the column, with an italic caption below |
| ` ```mermaid ` (+ `%% caption: …`) | diagram, drawn in the page's font and colours |

Headings, lists, task lists, tables and code blocks are what you expect. `sample/plan.md` is a typical
agent plan; `sample/sample.md` exercises images; `sample/layered.md` has an abstract and sections to
fold.

**The abstract** is found by its place, not by any syntax, so the file stays plain markdown. Only a
plain paragraph counts: a list, a table, code, a quote or a figure in that place is not an abstract,
and a document with no title has none. The label is the page's and is not in the file. A byline
belongs in the subtitle, in italics; written as a plain paragraph, it is taken for the abstract.

**Folding.** A section is a heading and the blocks under it, up to the next heading of any depth.
Folding a section hides those blocks, and `zM` folds every section. What is left is the outline: the
title, the subtitle, the abstract, every heading and the "Notes" line. These are never hidden. The
blocks between the abstract and the first heading are the title's section, and the endnotes are a
section of their own under "Notes".

- **The marks.** While any section is folded, a heading has a mark at its left, and so have the title
  and the "Notes" line: `▸` when its section
  is folded, `▾` when it is open. A heading with nothing under it has no mark and looks the same
  folded or not, so in a skeleton the empty sections are told from the filled ones.
- **A tap on the mark** folds or opens the section and does not select. The mark's target is wider
  than the mark: the first five columns of the heading's lines, and the pane's margin left of the
  page. A tap further right, or anywhere on a heading with no mark, selects the heading as before.
- **Review works on the folded page.** A folded heading is selected, quoted and noted like any block.
  It carries the amber and blue marks of the blocks it hides, so a change the agent made in a folded
  section shows on its heading.
- **Nothing is lost behind a fold.** `}` and `{` pass over hidden blocks. A search looks in them too,
  and opens the section of a match. When a fold hides the selected block, its heading is selected.
- **Messages.** `za` or `Tab` says `no section here` on a block that is in no section (the subtitle,
  the abstract, the blocks before the first heading of a document with no title) and on a heading with nothing under it, and asks for a selection when there is none.
  On a page with nothing to fold, `zM` says `no sections to fold`, and so do `za` and `Tab` when a block
  is selected.
- stet starts with every section open, and does not keep the folds between runs. Folding typesets
  nothing: the images of hidden blocks stay in the cache.

- **Images** are local files, PNG, JPEG or SVG. A web image (`http://…`) is not fetched: its block
  shows `remote image not fetched`.
- **Until a block's image is ready**, its text stands in for it, dimmed. A block that cannot be typeset
  (a diagram the renderer does not know, a missing image) shows its error in place: for a missing image, `image not found: PATH`.
- **An image is sent to the terminal once.** After that, scrolling only moves text: the terminal places
  the image by placeholder characters. Scrolling back sends nothing again while the terminal
  still has the image: one deleted to keep within `STET_BUDGET_ALL` is sent again when it comes back
  near the screen.
- **After an edit** only the changed blocks are typeset again. A block's images are cached by a hash of
  its content, the page settings and the style.
- **The page follows the pane.** It is as wide as the pane (297 columns at most, centred in a wider
  pane) and is typeset again when a change to the pane or its cell size changes the page's width in px,
  its scale or the height at which a tall block is cut into several images. A pane the Rex iOS app
  shows gets the phone's page: no side margin of its own, and a larger body (see `STET_SIZE`).
  An iPad gets the phone's page too.

## Styles

A style says how the pages look: the colours, the fonts, the sizes, and how each kind of block is
drawn. It is a Typst file. Two are built in:

- **`house`**, the default. Its colours are Modus Operandi Tinted on the light page and Modus Vivendi
  Tinted on the dark one.
- **`tufte`**, the look stet had before it had styles: the same typography in the colours of a Tufte
  handout, an off-white page with one earthy accent.

`STET_DARK` chooses the light or the dark page of whichever style is in use. The selection bar, a
selected heading's fold mark and the lit `outline` take the style's accent colour.

**Choosing one.** The first of these that names a style decides:

1. `--style NAME`, on `stet FILE` or `stet open FILE`, for that pane;
2. the environment variable `STET_STYLE`;
3. `style = "NAME"` in `~/.config/stet/config.toml`;
4. `house`.

The config file has that one key, and a line stet cannot read is named in the log and passed over.
With `XDG_CONFIG_HOME` set, the config folder is `$XDG_CONFIG_HOME/stet` and not `~/.config/stet`. A
name that is no style gives house's pages, and the bar says `no style NAME: using house`.

**Writing one.** Your styles are files `NAME.typ` in `~/.config/stet/styles/` (`stet style path` prints
the folder; a name is letters, digits, `-` and `_`). A style starts from a built-in one and redefines
only what it changes. This one sets the headings in a sans face and puts a rule under the title:

```typst
#import "house.typ": *
#import "house.typ" as house
#let fonts = (heading: "Helvetica Neue")
#let title(ctx, body) = {
  house.title(ctx, body)
  line(length: 100%, stroke: 0.5pt + ctx.colours.rule)
}
```

Saved as `~/.config/stet/styles/sans.typ`, it is shown by `stet --style sans plan.md`.

- **Values and functions.** `colours`, `fonts`, `sizes`, `gaps`, `metrics` and `hairline` are values: what a style gives is
  laid over house's, key by key, so `#let colours = (light: (accent: "#005f5f"))` changes one colour.
  Each kind of block (`title`, `heading`, `paragraph`, `list`, `code`, `table` and the rest) is a
  function, and one you redefine is used wherever that kind is drawn: a new `paragraph` also sets
  the paragraphs inside lists, quotes and table cells.
- **The reference** is the comment at the top of the house style, which lists every value, every
  function and its arguments: `stet style show house`.
- **Adding to a function.** A Typst function sees itself in its own body, so `title` called inside
  your `title` calls itself. Import house a second time by name, as above, and call `house.title`.
- **Typst's own functions.** `heading`, `list`, `table`, `figure`, `quote` and `title` are stet's in a
  style. Typst's are `std.heading`, `std.list` and so on.
- **No counters.** Every block is typeset as a page of its own, so a Typst counter does not carry
  from one block to the next. stet passes headings, figures and notes their numbers (`number`), and a
  style that numbers its headings uses those.
- **Other files.** A style may `import` or `read` files beside it. It must do so at the top of the
  file, not inside a function: stet takes the files a style read when it loaded it, and a page that
  asks for another shows an error.
- A file named `house.typ` or `tufte.typ` in your folder is ignored, and stet says so: those names
  always mean the built-in styles.

**Fonts.** A style may name any family. stet carries Libertinus Serif, DejaVu Sans Mono and New
Computer Modern (Typst's), and Literata and ET Book (named `ETBembo`). It loads every font in `~/.config/stet/fonts/`, and the system's installed fonts when a
style names a family that is in neither, or the document has characters stet's fonts may lack. For a family nobody has Typst falls back to
a face it does have (name a fallback after it: `("PragmataPro", "DejaVu Sans Mono")`), and the log (`STET_LOG`) says `font not found: FAMILY`, once, with the family in lower case.

**While stet runs** it watches its config folder. Save a style, a file it imports, a font or
`config.toml`, and the open pane sets its pages again, the blocks in view first, within a
second. Each state of a style has its own cached images, so going back to an earlier one typesets
nothing. If `~/.config/stet` does not exist when a pane starts, that pane watches nothing: make the
folder, then open a new pane.

**A broken style.** A style that cannot draw anything (a syntax error, a missing import, a colour
that is not `#rrggbb`, a function that fails for every block) is not used: the pages are house's, and
the bar says where and why for as long as the style stays broken:

```
style sans: 4: unclosed delimiter
```

That is the line of your file, and the message is Typst's. An error in a file the style imports is
`style sans: parts.typ:2: …`. A style is tried in two steps, and one whose step takes more than 2 seconds is
`style sans: took too long`. Fix the file and save, and the style is back, with no restart. stet never exits over a style.

**A style that fails for one kind of block.** If a function fails only for some blocks (your `table`
has a mistake and nothing else does), those blocks show Typst's error in place of their text, as a
block that cannot be typeset always has, and the others are drawn in the style. The same goes for a
function that makes two pages of one block.

## Settings

stet is set through environment variables, read at startup (`STET_DARK`, `STET_SIZE`, `STET_DENSITY`,
`STET_JUSTIFY` and `STET_EMBOLDEN` again at each resize and change of style). The style can also be set in a
config file (see [Styles](#styles)).

| Variable | What it sets |
|---|---|
| `STET_AGENT` | the agent pane, the same as `--agent` |
| `STET_STYLE=NAME` | the style: `house` (the default), `tufte`, or one of your own. See [Styles](#styles) |
| `STET_DARK=1` | the dark page (the light one is the default) |
| `STET_SIZE=18` | body size, in px, on the Mac and the phone alike. Without it the body is 18 px on the Mac and 26 px on the phone, which is about the size iOS sets its own text at |
| `STET_DENSITY=compact` | tighter line and block spacing |
| `STET_JUSTIFY=1` | justify and hyphenate |
| `STET_EMBOLDEN=PX` | the width in px of the hairline outline that matches CoreText's heavier glyphs. Default `0.3`; `0` or an empty value turns it off |
| `STET_CACHE` | the cache directory (`$XDG_CACHE_HOME/stet`, else `~/.cache/stet`) |
| `STET_BUDGET_ONE=BYTES` | the most decoded bytes (width × height × 4) of one image sent to the terminal. Default 9000000 |
| `STET_BUDGET_ALL=BYTES` | the most decoded bytes of all the images kept in the terminal at once. Default 67108864 |
| `STET_LOG=file` | write one line per event to `file`: `start`, `cell`, `show`, `delete`, `retypeset`, `idle`, `status`, `style`, and what stet passed over (a line of `config.toml`, a `config.toml` it cannot read, a font nobody has, a style file named as a built-in one), and `panic`, `watch failed` or `watch error` when that is what happened |
| `STET_PAPER=letter` or `a4` | the paper of a PDF made on the Mac (`p`). Without it, or with any other value, the locale decides: Letter where `LC_ALL`, `LC_PAPER` or `LANG` names the United States, Canada or Mexico, A4 elsewhere. The phone's PDF is not paper and ignores it |
| `STET_REC=file` | copy every byte stet writes to the terminal into `file` |
| `STET_BYTES=file` | write to `file` a line per frame (its bytes, its image uploads, its time, its time writing), a line per image made (its sizes and what decoding, padding and encoding it took), and a total when stet is quit. See `verify/README.md`. It also gets `input KIND T` for each input taken (`key`, `mouse`, `wheel`, `resize`, `file` for a change on disk, `other`) and `at N T` after frame N's line, T in ms since the Unix epoch, so a run can be laid beside a screen recording |
| `STET_MARK=1` | paint the pane's top left cell in red, green, blue and yellow in turn, stepping with the first frame after each input, so a screen recording shows when stet's answer reached the screen. That frame's `at` line ends `mark K`. For `verify/phone.sh` |

A budget that is not a whole number of bytes above 0 keeps its default, and the bar says so. A
`STET_SIZE` or `STET_EMBOLDEN` that is no number keeps its default (the device's, for the size) with no message; an empty one is 0.

The two budgets exist because a Rex pane's image store is finite and drops images without telling the
program. `verify/README.md` says when to lower them. The last three are for `verify.sh` and for
bug reports.

## Design

It works like a reader mode tuned for scanning, and takes the typography seriously. Tufte was the
starting point; what remains is the general book-typography core, adapted to screens. This is the
house style, and `tufte` shares it; a [style](#styles) of your own can change any of it:

- **Measure:** text is at most about 38 em wide (about 85 characters, inside the usual 45–90). Margins
  shrink before the text does. Body text is 18 px with 1.4 line spacing.
- **Hierarchy you can scan:** headings are bold and upright, with more space above than below.
- **Structure gets its own treatment:** code and tables may run wider than the text when the pane has
  room; task lists get a checkbox column; diagrams and figures are captioned; notes collect at the end.
- **Code sits level with the text:** the monospace's lowercase is much taller than the serif's at the
  same size, so code is set at 0.78 of the size of the text it is in, where the two x-heights are
  equal. That holds for inline code in body text, headings and notes, and for code blocks.
- **Lining figures** throughout, since artifacts are full of numbers.

## Not in 0.1.0

This stet is a rewrite in Rust of an earlier one in TypeScript, which was never public.
The rewrite kept the typeset view
and the review, and left these out:

- the terminal (text) view and the `t` key;
- org files (`stet notes.org` and `stet open notes.org` exit 1 and say so);
- the `:` command line, `:reload` and the `e` key (edit in your editor);
- web images.

[docs/roadmap.md](docs/roadmap.md) lists them under "Maybe". Each comes back only if it is still
wanted; the text view will not, as the typeset view is made to work on the phone instead. The `TBV_*` variables of the old name are no longer read.

## Building

The repository is a cargo crate. It needs a current stable Rust toolchain (the crate is
edition 2024; it is built with rustc 1.96).

```sh
cargo build --release                                    # target/release/stet
cargo test --release                                     # the tests
cargo clippy --release --all-targets -- -D warnings      # the lints
```

- **`bin/stet`** runs stet from the repo. It builds first when the binary is missing or older than
  `src`, `vendor`, `Cargo.toml`, `Cargo.lock`, `NOTICES.txt`, the skill or `LICENSE`.
- **`bin/build-release`** makes the release: `dist/stet` and `dist/NOTICES.txt`. macOS on Apple Silicon
  only. It refuses to build when the licence notices are out of date (below).
- **`vendor/ratatui-image`** is ratatui-image with stet's patches: stable kitty ids, a cell
  size that can be set, and zlib-compressed uploads. Format only stet's own code: `cargo fmt -p stet`.
- **Typst is pinned** (`=0.15.1`). Page images are cached by content hash, so the typesetting must not
  shift under a cache.

### Licence notices

`stet --licenses` prints `NOTICES.txt`, which is compiled in. The file is generated from the
dependency graph and checked in. After a change to the dependencies, write it again:

```sh
cargo fetch
STET_UPDATE_NOTICES=1 cargo test --release --test notices -- --ignored
```

The check that it is current (`notices_are_current`) is not part of an everyday `cargo test`, because
it needs the crates of both Mac targets in cargo's registry. `bin/build-release` runs it and fails if
it fails.

### Tests

- **`cargo test --release`** runs the unit tests and `tests/`. `tests/golden.rs` holds the
  parser and the Typst source to fixtures in `tests/golden/`. Those were dumped from the TypeScript stet. A
  deliberate change to the output rewrites them from the code, and the diff is what gets reviewed:
  `STET_UPDATE_GOLDEN=1 cargo test --release --test golden -- --ignored rewrite_goldens`.
- **`tests/pixels.rs`** holds the look of the pages. It renders seven documents in the style `tufte`
  and compares each block's image, pixel by pixel, with a render of the Typst source stet wrote before
  it had styles, frozen in `tests/before-styles/`. `TOLERANCE`, the most a pixel may differ, is 0.
- **`verify/verify.sh`** drives the built stet in real Rex panes, with nobody at the keyboard:
  it scrolls, reviews, edits the file, and checks the bytes stet wrote. Run it from a Rex pane on the
  Mac. `verify/README.md` describes every step.

## How it works

stet reads the markdown file into **blocks** (a paragraph, a table, a figure), and typesets each block
as a **row** of its own, a small page as wide as the pane. The rows are sent to the terminal as images,
each once, and placed from then on with ordinary text, so scrolling sends no image again. A row keeps
its place, its marks and your notes through an edit, a resize and a move to the phone, because it is
named by what was written and not by how it looks. What you select is a block, and a quote or a note
about it goes to the agent's pane and to a review file beside the document.

Other terminal document viewers show a page as one picture. Rows of blocks are what let an edit set
only the blocks that changed, and a scroll send text and no pixels: the same scroll wrote 2.99 MB
where a viewer that sent its images again wrote 7.09 MB
([the evidence](docs/adr/0001-evidence.md)).

[ADR 0001](docs/adr/0001-a-page-is-rows-of-images.md) says why it is built this way and what each choice
was weighed against; [ARCHITECTURE.md](ARCHITECTURE.md) how each part works.

## Contributing

- **stet is written with coding agents.** Claude Code writes the code, the specs and most of the prose,
  to proposals the author approves and reads; commits an agent wrote say so in a `Co-Authored-By` line.
  The proposals, designs and task lists are in [openspec/changes/](openspec/changes/).
- **Issues are welcome,** most of all what goes wrong in your Rex, with the Rex versions and the device.
- **Pull requests may wait, or be declined.** This is one person's tool. Open an issue first for anything
  larger than a fix.
- **Tests:** `cargo test --release` needs nothing but Rust. `verify/verify.sh` drives a real stet in a
  Rex pane and needs Rex, `jq` and `python3`; [verify/README.md](verify/README.md) says what each step
  proves.

## Documents

- [openspec/specs/](openspec/specs/): what stet does, one spec per capability.
- [openspec/changes/](openspec/changes/): the proposed and active changes, each with its design and tasks.
- [docs/roadmap.md](docs/roadmap.md): where stet is going, and the backlog.
- [ARCHITECTURE.md](ARCHITECTURE.md): how stet works now.
- [docs/adr/](docs/adr/): why a page is rows of images, with the measurements behind it.

A change starts with `/openspec-propose` and ends with `openspec archive`, which moves what it changed
into the specs.

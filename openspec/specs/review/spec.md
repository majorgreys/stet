# review Specification

## Purpose

The review is how a reader answers a document from inside stet. The reader selects a block and sends it to the agent in the pane beside stet, either as a quote left in the agent's prompt to be commented on there, or as a comment, a question or a revise request typed in stet's bar. Every entry sent is also a line of `FILE.md.review.jsonl` beside the file, and the blocks that have entries carry a blue mark.

## Requirements

### Requirement: Without an agent stet is a preview
When stet has no agent pane (no `--agent` and no `STET_AGENT`, or an empty one), stet SHALL send nothing and write nothing to the review file. A quote or a note on a selected block SHALL only show `preview — no agent (STET_AGENT or --agent)` in the bar.

#### Scenario: A quote with no agent
- **WHEN** stet runs with no agent, a block is selected, and the reader presses `y` or `⏎`, or taps the selected block
- **THEN** the bar says `preview — no agent (STET_AGENT or --agent)`
- **AND** no `rex` command is run and no `FILE.md.review.jsonl` is made

#### Scenario: A note with no agent
- **WHEN** stet runs with no agent, a block is selected, and the reader presses `a` or `c`
- **THEN** the bar says `preview — no agent (STET_AGENT or --agent)`
- **AND** no prompt opens in the bar

### Requirement: A quote or a note needs a selected block
When no block is selected, `y`, `⏎`, `a` and `c` SHALL do nothing but show `select a block first: tap it, or } {` in the bar, with or without an agent.

#### Scenario: Enter with nothing selected
- **WHEN** no block is selected and the reader presses `⏎` or `y`
- **THEN** the bar says `select a block first: tap it, or } {`
- **AND** nothing is sent

#### Scenario: A note with nothing selected
- **WHEN** no block is selected and the reader presses `a` or `c`
- **THEN** the bar says `select a block first: tap it, or } {`
- **AND** no prompt opens

### Requirement: The selected block is quoted into the agent's prompt
With a block selected, `y`, `⏎`, or a tap on the selected block (on a head that has a fold mark, a tap right of the page's fifth column) SHALL paste the block into the agent's prompt as a quote, with `rex send -b AGENT`, as one bracketed paste: the tag line, then each line of the block's text after `> `, then an empty line. stet MUST NOT submit the prompt. The bar SHALL say `quoted to agent`.

#### Scenario: A two-line block under a heading
- **WHEN** the file is `plan.md`, the agent pane is `AG`, and the reader quotes a block whose text is `a` and `b` on two lines, under the heading `Plan`
- **THEN** stet runs `rex send -b AG` with the text `ESC[200~[review plan.md § Plan]`, newline, `> a`, newline, `> b`, two newlines, `ESC[201~`
- **AND** no `rex send-key` is run
- **AND** the bar says `quoted to agent`

#### Scenario: A tap on the selected block
- **WHEN** the reader taps a block that is not selected, and then taps it again
- **THEN** the first tap selects it and sends nothing
- **AND** the second tap quotes it

### Requirement: The text of a block
A block's text, which is quoted, cut into the excerpt, searched, and shown dimmed until its images are there, SHALL be: for a figure, its caption; for a diagram, its caption and then its source in a ` ```mermaid ` fence, without the caption line; with neither, `(figure)` or `(diagram)`; for an epigraph, its text and a line `— NAME`; for an error block, its message; for a rule, nothing; for the "Notes" line, `Notes`; for an endnote, its superscript number, a space and its text.

#### Scenario: A diagram with a caption
- **WHEN** a mermaid diagram whose source has a `%% caption: ` line is quoted
- **THEN** the quote has the caption on its first line after the tag, then a ` ```mermaid ` line, the source without the `%% caption: ` line, and a ` ``` ` line, each after `> `

#### Scenario: A figure with no caption
- **WHEN** a figure with no caption is quoted
- **THEN** the quote's one line is `> (figure)`

#### Scenario: An endnote
- **WHEN** the first endnote, whose text is `See Tufte.`, is quoted
- **THEN** the quote's one line is `> ¹ See Tufte.`

### Requirement: A block is quoted once in 2 seconds
A quote of the block last quoted, less than 2 seconds after that quote, SHALL send nothing, write nothing, and leave the bar as it is. One tap that arrives as several events is one quote.

#### Scenario: The same tap arrives twice
- **WHEN** a selected block is tapped twice within 2 seconds
- **THEN** one quote is sent and one line is written to the review file

#### Scenario: After 2 seconds, or another block
- **WHEN** the same block is quoted again more than 2 seconds later, or another block is quoted within the 2 seconds
- **THEN** that quote is sent

#### Scenario: A quote that failed is not tried again at once
- **WHEN** a quote fails to send and the same block is quoted again within 2 seconds
- **THEN** nothing is sent and the bar is left as it is

### Requirement: The tag names the file and the section
Every quote and note SHALL start with a tag: `[review NAME § HEADING]`, where NAME is the file's name without its directory and HEADING is the text of the nearest heading, or the title, at or above the block. In NAME and HEADING each run of white space, a tab, a line break or a no-break space too, SHALL be one space, and none is left at the ends. When the block is under no heading or title, or the block's text is that heading's text, the tag SHALL be `[review NAME]`.

#### Scenario: A paragraph under the title only
- **WHEN** a paragraph of `plan.md` that follows the title `Title`, with no heading between, is quoted
- **THEN** the tag is `[review plan.md § Title]`

#### Scenario: The heading itself, or no heading
- **WHEN** a heading is quoted, or a block that has no heading or title above it
- **THEN** the tag is `[review plan.md]`

#### Scenario: A file named with its directory
- **WHEN** stet was started on `/tmp/x/plan.md`
- **THEN** the tag says `plan.md`, without the directory

#### Scenario: A tab in a heading
- **WHEN** a note is sent on a block under the heading `a`, a tab, `b`
- **THEN** the tag is `[review plan.md § a b]`, and the line sent has no tab in it
- **AND** a quote of that block starts with the line `[review plan.md § a b]`

#### Scenario: A heading with a tab in it, quoted itself
- **WHEN** the heading `a`, a tab, `b` is quoted
- **THEN** the tag is `[review plan.md]`

#### Scenario: A tab in a file's name
- **WHEN** stet was started on a file named `my`, a tab, `plan.md` and a block is quoted
- **THEN** the tag starts `[review my plan.md`

### Requirement: a and c open a prompt for a note in the bar
With an agent and a block selected, `a` SHALL open a prompt for a comment and `c` a prompt for a revise request. The bar SHALL show the kind, `: `, the text typed and a cursor, as `comment: why?▏`. Opening the prompt SHALL clear the bar's message and bring the selected block on screen, scrolling no further than it takes. While the prompt is open, keys are text for the note and not keys of the page, and taps on the page do nothing.

#### Scenario: Typing a comment
- **WHEN** the reader selects a block, presses `a`, and types `why q?`
- **THEN** the bar shows `comment: why q?▏`
- **AND** the `q` does not quit stet

#### Scenario: c is a revise request
- **WHEN** the reader selects a block and presses `c`
- **THEN** the bar shows `revise: ▏`

#### Scenario: The selected block is off screen
- **WHEN** the selected block is scrolled off the pane and the reader presses `a`
- **THEN** the page scrolls until the block is on screen, and the prompt opens

#### Scenario: A note longer than the bar
- **WHEN** the text typed is longer than the bar is wide
- **THEN** the bar keeps the kind, the end of the text and the cursor in sight

#### Scenario: A tap under the prompt
- **WHEN** the prompt is open and the reader taps another block
- **THEN** the selection does not move and nothing is quoted

### Requirement: Tab changes the kind, Backspace rubs out, Esc cancels
In the prompt, `Tab` SHALL change the kind in the order comment, question, revise, and comment again, keeping the text typed. `Backspace` SHALL take off the last character. `Esc` SHALL close the prompt, send nothing, and keep the block selected.

#### Scenario: Tab goes round the kinds
- **WHEN** the prompt is `comment: why?` and the reader presses `Tab`
- **THEN** the prompt is `question: why?`
- **AND** two more `Tab`s make it `revise: why?` and then `comment: why?`

#### Scenario: Esc leaves the prompt
- **WHEN** the reader presses `Esc` in the prompt
- **THEN** the prompt closes and nothing is sent or written
- **AND** the block is still selected

### Requirement: A paste into the prompt is one line
Text pasted while the prompt is open SHALL go into the note as one line: each run of newlines and tabs becomes one space, and the other control characters, U+0000 to U+001F, U+007F and U+0080 to U+009F, are left out. A newline in the paste MUST NOT send the note, and none of the paste is taken as keys of the page.

#### Scenario: A paste of several lines
- **WHEN** the prompt is `comment: see ` and the reader pastes `one`, a line break, `two`, two line breaks and a tab, `three`
- **THEN** the prompt is `comment: see one two three`
- **AND** nothing is sent until the reader presses `⏎`

#### Scenario: A paste with a C1 control in it
- **WHEN** the reader pastes `a`, U+009B, `201~b` into the prompt
- **THEN** the prompt holds `a201~b`

### Requirement: Enter sends the note as one submitted line
`⏎` in the prompt SHALL close it and send the note to the agent as one line, `TAG KIND on "EXCERPT": TEXT`, with `rex send -b AGENT`, and then submit it with `rex send-key -b AGENT enter`. KIND is `comment`, `question` or `revise`. TEXT is the note without the white space at its ends. The bar SHALL say `KIND sent to agent, saved`.

#### Scenario: A question on a short block
- **WHEN** the agent pane is `AG` and the reader sends the question ` why?` on the block `alpha one` of `plan.md`, under the title `Title`
- **THEN** stet runs `rex send -b AG` with `[review plan.md § Title] question on "alpha one": why?`
- **AND** then runs `rex send-key -b AG enter`
- **AND** the bar says `question sent to agent, saved`

#### Scenario: A note that says nothing
- **WHEN** the reader presses `⏎` in a prompt that is empty or has only spaces
- **THEN** the prompt closes
- **AND** nothing is sent and nothing is written

### Requirement: The note's excerpt is the block on one line, 120 characters at most
EXCERPT SHALL be the block's text on one line: the white space inside each line becomes single spaces, empty lines are left out, and the lines are joined with ` / `. An excerpt longer than 120 characters (UTF-16 code units) SHALL be cut to the first 120 and end in `…`.

#### Scenario: A list and a table row
- **WHEN** a revise request `split this` is sent on a block whose lines are `- one`, `-   two`, an empty line, and `| a |` tab `b |`, under the heading `Plan`
- **THEN** the line sent is `[review plan.md § Plan] revise on "- one / - two / | a | b |": split this`

#### Scenario: A long block
- **WHEN** a comment `why?` is sent on a block of 200 `x`
- **THEN** the excerpt is 120 `x` and then `…`, as `comment on "xxx…xxx…": why?`

### Requirement: Document text cannot end the paste or submit the prompt
From all that stet sends to the agent, the block's text, the heading, the file's name and the reader's note, stet SHALL take out the controls U+0000 to U+001F, U+007F and U+0080 to U+009F, but for the newlines and tabs of a quoted block's text, which stay. A note SHALL be sent with no newline and no tab in it. The note is cleaned before the white space at its ends is taken off; a note with nothing left is not sent and not written.

#### Scenario: A block with an escape sequence in it
- **WHEN** a block whose text has `ESC[201~`, a carriage return, U+009B and a bell in it is quoted
- **THEN** the paste has no ESC, carriage return or U+009B between stet's own `ESC[200~` and `ESC[201~`
- **AND** the rest of the block's text, tabs and line breaks too, is as it was

#### Scenario: A note on the same block
- **WHEN** a note is sent on that block
- **THEN** the line sent has no ESC, carriage return, newline or U+009B in it

#### Scenario: A note whose text has a C1 control
- **WHEN** the comment `why`, U+009B, `?` is sent on the block `alpha one` of `plan.md`, under the title `Title`
- **THEN** the line sent is `[review plan.md § Title] comment on "alpha one": why?`
- **AND** the entry's `text` in the review file is `why?`, with no U+009B in it

#### Scenario: A note of control characters only
- **WHEN** a note whose text is U+009B alone is sent
- **THEN** nothing is sent and nothing is written

### Requirement: After a send the reader is shown the agent's pane
When stet runs in a Rex pane (`REX_BLOCK` is set) and a quote or a note has been sent, stet SHALL switch the client that shows stet's pane to the agent's pane, without holding the page up. It tries `rex -C CLIENT focus AGENT`, then `rex -C CLIENT do pane.focus_previous`, then `rex -C CLIENT do pane.focus_next`, and stops as soon as Rex says that client shows the agent's pane.

#### Scenario: A client that follows the focus
- **WHEN** a quote is sent and the client showing stet's pane shows the agent's pane after `rex -C CLIENT focus AGENT`
- **THEN** no further pane action is run

#### Scenario: A phone showing one pane of the split
- **WHEN** the client does not show the agent's pane after `focus`
- **THEN** stet runs `rex -C CLIENT do pane.focus_previous`, and if the agent's pane is still not shown, `rex -C CLIENT do pane.focus_next`
- **AND** it tries no more than these three

#### Scenario: Nobody shows stet's pane
- **WHEN** Rex names no client for stet's pane
- **THEN** no focus command is run

### Requirement: Every entry sent is a line of FILE.md.review.jsonl
For each quote and note, stet SHALL append one JSON object and a newline to the file's path with `.review.jsonl` added (`plan.md.review.jsonl` beside `plan.md`), making the file if it is not there. The fields, in this order, are `ts`, `file`, `kind`, `block`, `key`, `heading`, `excerpt`, and for a note `text`. A quote has no `text` field.

#### Scenario: A quote and then a comment
- **WHEN** the reader quotes one block of `plan.md` and sends the comment ` why? ` on another
- **THEN** `plan.md.review.jsonl` has two lines, the first with `"kind":"quote"` and no `text`
- **AND** the second has `"kind":"comment"` and `"text":"why?"`

#### Scenario: A relative path
- **WHEN** stet was started as `stet docs/plan.md`
- **THEN** the entries are written to `docs/plan.md.review.jsonl` under the directory stet was started in
- **AND** each entry's `file` is `docs/plan.md`, as it was named

### Requirement: The fields of an entry
`ts` SHALL be the time in UTC as `YYYY-MM-DDTHH:MM:SS.mmmZ`. `file` is the file as it was named to stet. `kind` is `quote`, `comment`, `question` or `revise`. `block` is the block's number on the page, from 0. `key` names the block by its content: `x` and 16 hex digits, the same whatever the pane's width or the style. `heading` is the nearest heading or title at or above the block. `excerpt` is the first 300 characters (UTF-16 code units) of the block's text.

#### Scenario: A long block
- **WHEN** a note is sent on a block of 400 `é`
- **THEN** the entry's `excerpt` is 300 `é`

#### Scenario: The second block on the page
- **WHEN** the second block on the page is quoted
- **THEN** the entry's `block` is 1
- **AND** its `key` is the key the block's blue mark goes by

#### Scenario: Two blocks with the same content
- **WHEN** the page has two blocks with the same content
- **THEN** the first has the key `xHASH` and the second `xHASH-1`

### Requirement: A note is saved before it is sent, a quote after
stet SHALL write a note to the review file before sending it, and MUST NOT send a note it could not write: the bar says `not saved, not sent: ERROR`. A quote is sent first and written only when the send worked; if it then cannot be written, the bar says `quoted to agent; not saved: ERROR`.

#### Scenario: The review file cannot be written
- **WHEN** the file's directory cannot be written to, and the reader quotes a block and then sends a comment on it
- **THEN** the quote is sent and the bar says `quoted to agent; not saved: ` and the error
- **AND** the comment is not sent and the bar says `not saved, not sent: ` and the error

### Requirement: A send that fails is said in the bar
When `rex send` fails for a quote, the bar SHALL say `send failed: ` and what `rex` said, and nothing is written to the review file. When `rex send` or `rex send-key` fails for a note, the bar SHALL say `saved; send failed: ` and what `rex` said; the note stays in the review file, and `enter` is not sent after a failed `rex send`.

#### Scenario: The agent's pane is gone, a quote
- **WHEN** `rex send` fails with `no such block` on a quote
- **THEN** the bar says `send failed: no such block`
- **AND** the review file gets no line

#### Scenario: The agent's pane is gone, a note
- **WHEN** `rex send` fails with `no such block` on a comment
- **THEN** the bar says `saved; send failed: no such block`
- **AND** the comment is a line of the review file
- **AND** `rex send-key` is not run

### Requirement: A block with an entry has a blue mark
A block whose key is the `key` of a line in the review file SHALL show a blue `●` in the last column of the page, on the block's first line only, to the right of the column of the changed mark. On the phone the blue mark SHALL NOT be drawn; the entries are still written and read. The mark is of the block's content: a block whose text has changed since the entry no longer has it.

#### Scenario: A block of two lines with an entry
- **WHEN** a block that takes several lines of the pane has an entry in the review file
- **THEN** `●` shows in blue at the right edge of the page on the block's first line
- **AND** not on its other lines

#### Scenario: A noted block is rewritten
- **WHEN** a block with a comment is rewritten in the file
- **THEN** the block has no blue mark, and as a changed block it has the amber one

#### Scenario: A note sent from the phone
- **WHEN** the reader sends a note on a block while the phone shows the pane
- **THEN** the note is a line of `FILE.md.review.jsonl` and no blue mark is drawn
- **AND** when the Mac shows the pane again, the block has the blue mark

### Requirement: The marks are read from the review file at start and after each entry
stet SHALL read `FILE.md.review.jsonl` when it starts, with or without an agent, and again after each quote or note, and mark the blocks whose keys it holds. A line that is not JSON, has no `key`, or has a bad byte is passed over, and the other lines still count. A new width of the pane keeps the marks.

#### Scenario: A quote marks its block
- **WHEN** a block is quoted
- **THEN** it shows the blue mark at once
- **AND** it still shows it after the pane is resized

#### Scenario: The file opened again
- **WHEN** stet is closed and started again on a file that has entries, with or without an agent
- **THEN** the blocks with entries show the blue mark

#### Scenario: A damaged review file
- **WHEN** the review file has a line that is not JSON, a line with no `key`, and a line with a byte that is not UTF-8, among good lines
- **THEN** the blocks of the good lines show the mark

#### Scenario: A note that was saved but not sent
- **WHEN** a note is saved and its send fails
- **THEN** its block shows the blue mark

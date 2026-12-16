## MODIFIED Requirements

### Requirement: A paste into the prompt is one line
Text pasted while the prompt is open SHALL go into the note as one line: each run of newlines and tabs becomes one space, and the other control characters, U+0000 to U+001F, U+007F and U+0080 to U+009F, are left out. A newline in the paste MUST NOT send the note, and none of the paste is taken as keys of the page.

#### Scenario: A paste of several lines
- **WHEN** the prompt is `comment: see ` and the reader pastes `one`, a line break, `two`, two line breaks and a tab, `three`
- **THEN** the prompt is `comment: see one two three`
- **AND** nothing is sent until the reader presses `⏎`

#### Scenario: A paste with a C1 control in it
- **WHEN** the reader pastes `a`, U+009B, `201~b` into the prompt
- **THEN** the prompt holds `a201~b`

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

## REMOVED Requirements

### Requirement: The reader's note text is sent as it is in the prompt
**Reason**: A C1 control in a pasted note reached the agent's pane outside a bracketed paste, where the agent's program takes it as input. The note's text is now cleaned like the document's.
**Migration**: None. A note without control characters is sent as before; see "Document text cannot end the paste or submit the prompt".

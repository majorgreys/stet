## MODIFIED Requirements

### Requirement: An italic paragraph right after the title is the subtitle
stet SHALL make the subtitle of the paragraph that directly follows the title when the paragraph starts with a single `*` or `_` and ends with `*` or `_`. Its text SHALL be shown without those marks. A subtitle written over several lines SHALL be set as one run of text, each line end a space, and broken only where the column is full or where the file has a hard break (a line that ends in two spaces or a backslash). No other paragraph is a subtitle.

#### Scenario: A byline in italics
- **WHEN** the block after the title is `*A document for the pixel comparison, by nobody*`
- **THEN** that block is the subtitle "A document for the pixel comparison, by nobody"

#### Scenario: A subtitle in two lines
- **WHEN** the block after the title is `_A subtitle` and, on the next line, `in two lines_`
- **THEN** the block is the subtitle, and its text is both lines without the `_` marks
- **AND** on a page wide enough it is set on one line, "A subtitle in two lines"

#### Scenario: A hard break in a subtitle
- **WHEN** the subtitle's first line ends in two spaces
- **THEN** the subtitle is set on two lines, broken there

#### Scenario: An italic paragraph elsewhere
- **WHEN** an all-italic paragraph stands after a heading or after another paragraph
- **THEN** it is an ordinary paragraph

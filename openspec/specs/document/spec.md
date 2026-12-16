# document Specification

## Purpose

stet reads a markdown file and turns it into blocks, one for each part of the document: a title, a subtitle, an abstract, headings, paragraphs, lists, quotes, tables, code, figures and notes. This spec says which markdown stet reads and what kind of block each piece becomes, and what stands in a block's place when it cannot be made. How a block looks is the style's, and when it is typeset again is the typesetting's.

## Requirements

### Requirement: The file is read as markdown, block by block
stet SHALL read the file as markdown (parsed by pulldown-cmark, with tables, strikethrough and task lists on) and make one block of each top-level element, in the order of the file. Relative image paths SHALL start from the folder the file is in.

#### Scenario: A document of several elements
- **WHEN** the file holds a heading, a paragraph, a list and a table, one after the other
- **THEN** the page has four blocks in that order
- **AND** the whole list is one block, and so is the whole table

#### Scenario: An HTML block
- **WHEN** the file has an HTML block such as `<div>text</div>` on lines of its own
- **THEN** the block is a paragraph that shows the HTML as it is written

### Requirement: The first level-1 heading is the title
stet SHALL make the title of the first level-1 heading of the file, written as `# Text` or as text underlined with `===`, wherever in the file it stands. A level-1 heading after it SHALL be a second-level heading. The marks `*`, `_` and a backtick SHALL be taken out of a title's and a heading's text, and so are closing `#`s.

#### Scenario: A title on the first line
- **WHEN** the file starts with `# Every Kind of Block`
- **THEN** the first block is the title "Every Kind of Block"

#### Scenario: A title underlined
- **WHEN** the file starts with `Setext *Title*` and a line `===` under it
- **THEN** the title is "Setext Title"

#### Scenario: A second level-1 heading
- **WHEN** the file has `# First` and later `# Again`
- **THEN** "First" is the title
- **AND** "Again" is a second-level heading

### Requirement: An italic paragraph right after the title is the subtitle
stet SHALL make the subtitle of the paragraph that directly follows the title when the paragraph starts with a single `*` or `_` and ends with `*` or `_`. Its text SHALL be shown without those marks. No other paragraph is a subtitle.

#### Scenario: A byline in italics
- **WHEN** the block after the title is `*A document for the pixel comparison, by nobody*`
- **THEN** that block is the subtitle "A document for the pixel comparison, by nobody"

#### Scenario: A subtitle in two lines
- **WHEN** the block after the title is `_A subtitle` and, on the next line, `in two lines_`
- **THEN** the block is the subtitle, and its text is both lines without the `_` marks

#### Scenario: An italic paragraph elsewhere
- **WHEN** an all-italic paragraph stands after a heading or after another paragraph
- **THEN** it is an ordinary paragraph

### Requirement: The paragraph after the title and the subtitle is the abstract
stet SHALL treat as the abstract the block that directly follows the title, or the subtitle under the title, when that block is a plain paragraph and the title is the first block of the file. The abstract SHALL be handed to the style's `abstract`; the built-in styles set it under a label, "Abstract", that is not in the file. A list, a table, code, a quote or a figure in that place is not an abstract.

#### Scenario: A paragraph after the title
- **WHEN** the file is `# T`, then the paragraph `abs`, then the paragraph `body`
- **THEN** `abs` is the abstract
- **AND** `body` is an ordinary paragraph

#### Scenario: A paragraph after the subtitle
- **WHEN** the file is `# T`, then `*by me*`, then the paragraph `abs`
- **THEN** `*by me*` is the subtitle and `abs` is the abstract

#### Scenario: A byline that is not in italics
- **WHEN** the block after the title is a plain paragraph that holds a byline
- **THEN** that paragraph is the abstract

#### Scenario: Something else in the abstract's place
- **WHEN** the block after the title is a list, and a paragraph follows the list
- **THEN** the document has no abstract

#### Scenario: A heading right after the title
- **WHEN** the block after the title is `## H`, and a paragraph follows it
- **THEN** the document has no abstract

#### Scenario: No title
- **WHEN** the file starts with a paragraph and has no level-1 heading
- **THEN** the document has no abstract

### Requirement: Headings have two levels
stet SHALL show two levels of heading under the title. `##` (and a level-1 heading after the title) SHALL be a second-level heading, and `###` to `######` SHALL all be third-level headings. A heading inside a list item or a quote SHALL NOT be a heading: it is a bold paragraph there. The words `TODO` and `DONE` at the start of a markdown heading are part of its text.

#### Scenario: Deep headings
- **WHEN** the file has `## A`, `### B` and `##### C`
- **THEN** A is a second-level heading
- **AND** B and C are both third-level headings

#### Scenario: Closing hashes
- **WHEN** the file has `### Closed ###`
- **THEN** the heading's text is "Closed"

#### Scenario: A heading in a quote
- **WHEN** a quote holds the line `> ## Inside`
- **THEN** "Inside" is a bold paragraph of the quote, and no heading of the document

#### Scenario: TODO in a heading
- **WHEN** the file has `## TODO A heading still to do`
- **THEN** the heading's text is "TODO A heading still to do"

### Requirement: Headings and figures carry numbers for the style
stet SHALL give each heading its path as a number: a second-level heading the count of second-level headings so far, and a third-level heading that number and its own count under it, with 0 for a second level that was skipped. Each figure, a diagram included, SHALL have its ordinal among the figures, from 1. The numbers are handed to the style as `number`; the built-in styles do not print them.

#### Scenario: Paths of headings
- **WHEN** the file has the headings `## A`, `### a`, `## B`, `### b`, `### c` in that order
- **THEN** their numbers are 1, 1.1, 2, 2.1 and 2.2

#### Scenario: A level skipped
- **WHEN** the file has `### early` before any `##`, and then `## A`
- **THEN** `early` has the number 0.1 and `A` has the number 1

#### Scenario: Figures counted together
- **WHEN** the file has an image figure, then a mermaid diagram, then another image figure
- **THEN** their numbers are 1, 2 and 3

#### Scenario: A page in a built-in style
- **WHEN** the document is shown in `house` or `tufte`
- **THEN** no number is printed before a heading or a figure

### Requirement: Paragraphs keep their inline markup
stet SHALL show a paragraph with its bold, italic, struck-through and inline-code text and its links. A line break inside a paragraph SHALL read as a space; a hard break (a `\` at the end of the line) and a `<br>` SHALL start a new line. A bare URL (`http://`, `https://`, `ftp://`, `www.`) or email address SHALL be a link. Other inline HTML SHALL be shown as written, with no link made of a URL in it.

#### Scenario: Inline styles
- **WHEN** a paragraph has `**bold**`, `*italic*`, `~~struck~~`, `` `code` `` and `[link](https://example.com/a)`
- **THEN** each is shown in its style, and the link points to `https://example.com/a`

#### Scenario: A hard break
- **WHEN** a line of a paragraph ends with `\` and the paragraph goes on in the next line
- **THEN** the text after it starts a new line

#### Scenario: A bare URL
- **WHEN** a paragraph says `see https://x.y/z...`
- **THEN** `https://x.y/z` is a link, and the three full stops after it are not part of it

#### Scenario: A bare www address and an email address
- **WHEN** a paragraph says `www.example.com/path, me@example.org`
- **THEN** `www.example.com/path` links to `http://www.example.com/path`
- **AND** `me@example.org` links to `mailto:me@example.org`

#### Scenario: An inline tag
- **WHEN** a paragraph says `Logo <img src="https://x.y/z.png" width="30"> here.`
- **THEN** the tag is shown as written, and nothing in it is a link

#### Scenario: An image among text
- **WHEN** a paragraph has text and `![an *img*](x.png)` in the same paragraph
- **THEN** the image is not shown: its alt text, `an *img*`, stands in the paragraph as written

### Requirement: Lists and task lists
stet SHALL show a bulleted or a numbered list as one block, a numbered list starting at the number written for its first item, and an item holding its own paragraphs, lists, quotes and code. An item that starts with `[ ]` or `[x]` and has text after it on that line SHALL be a task, not done or done. A list with at least one task is a task list, in which the other items are marked as no task.

#### Scenario: A list that starts at three
- **WHEN** the file has a list whose first item is written `3.`
- **THEN** the items are numbered from 3

#### Scenario: A list inside an item
- **WHEN** an item of a numbered list has a bulleted list indented under it
- **THEN** the bulleted list is shown inside that item, in the same block

#### Scenario: Tasks
- **WHEN** a list has the items `- [x] A task that is done`, `- [ ] A task that is not` and `- An item that is no task`
- **THEN** the first is a task that is done, the second a task that is not done
- **AND** the third item is marked as no task

#### Scenario: A checkbox with nothing after it
- **WHEN** an item is `- [ ]` with no text after the brackets
- **THEN** the item is no task, and reads `[ ]`

### Requirement: A quote with an attribution is an epigraph
stet SHALL show a blockquote as a quote that holds its own blocks (paragraphs, lists, code), except a quote of two or more paragraphs whose last paragraph starts with `—`, `--` or `―` followed by a name: that one is an epigraph, with the name as its footer, without the dash. The marks `*`, `_` and a backtick are taken out of an epigraph's text and footer.

#### Scenario: An attributed quote
- **WHEN** the file has `> The epigraph is a quote that somebody is named for.`, an empty `>` line, and `> — Somebody Named`
- **THEN** the block is an epigraph with that text and the footer "Somebody Named"

#### Scenario: An attribution with two hyphens
- **WHEN** a quote's last paragraph is `> -- Someone *Famous*`
- **THEN** the block is an epigraph with the footer "Someone Famous"

#### Scenario: A quote with no attribution
- **WHEN** a quote has two paragraphs and then a list, and no paragraph starts with a dash
- **THEN** the block is a quote that shows the two paragraphs and the list

#### Scenario: A dash with no name
- **WHEN** a quote's last paragraph is only `—`
- **THEN** the block is a quote, not an epigraph

### Requirement: Tables
stet SHALL show a table with its header row, its rows and the alignment written for each column in the delimiter row (`:--` left, `--:` right, `:-:` centred). The header's cells are set in bold, and a cell keeps its inline markup.

#### Scenario: Aligned columns
- **WHEN** the delimiter row is `|---------|------:|:------:|`
- **THEN** the second column is set to the right and the third in the centre
- **AND** the first column is set as the style sets a column with no alignment

### Requirement: Code blocks
stet SHALL show a fenced code block and an indented code block as code, with its lines and their indentation as written. The word after the opening fence SHALL be handed to the style as the block's language, in lower case; a fence with no word and indented code have no language. A fence whose word is `mermaid`, in any case, is a diagram and not code.

#### Scenario: A fence with a language
- **WHEN** the file has a block fenced with ` ```rust `
- **THEN** the block is code with the language `rust`

#### Scenario: A fence with no language
- **WHEN** the file has a block fenced with ` ``` ` alone, with an indented line in it
- **THEN** the block is code with no language, and the line keeps its indentation

### Requirement: A thematic break is a rule
stet SHALL show a thematic break (`---`, `***` or `___` on a line of its own) at the top level of the document as a rule, a block of its own. A thematic break inside a list item or a quote SHALL NOT be shown.

#### Scenario: A rule between paragraphs
- **WHEN** the file has `---` between two paragraphs, with an empty line on each side
- **THEN** a rule block stands between the two paragraphs

### Requirement: Footnotes are numbered by first use
stet SHALL replace a footnote reference `[^id]` that has a definition `[^id]: text` with a superscript number. Notes SHALL be numbered from 1 in the order of their first reference, whatever the order of the definitions, and a reference to the same note again SHALL have the same number. A reference in a figure's caption or in an epigraph counts too. A reference with no definition, and one written `\[^id]`, SHALL stay as text.

#### Scenario: Definitions in another order
- **WHEN** a paragraph says `B[^b] then A[^a] and B[^b].` and the file defines `[^a]` before `[^b]`
- **THEN** the paragraph reads "B¹ then A² and B¹."
- **AND** note 1 is the text of `[^b]`

#### Scenario: A reference with no definition
- **WHEN** a paragraph says `text[^none]` and the file has no `[^none]:` line
- **THEN** the paragraph shows `[^none]` as written

#### Scenario: An escaped reference
- **WHEN** a paragraph says `An escaped \[^x] and a real[^x].` and the file defines `[^x]`
- **THEN** the paragraph reads "An escaped [^x] and a real¹."

### Requirement: Footnote definitions are taken out of the text
stet SHALL take a definition from a line that starts, with no indentation, with `[^id]:`, and SHALL NOT show that line in the document. The lines after it that are indented by two or more spaces belong to the definition. A definition's text keeps its inline markup. An indented line `[^id]: text` is not a definition and is shown as text.

#### Scenario: A definition between paragraphs
- **WHEN** a `[^one]: The first note, with *italic* in it.` line stands between two paragraphs
- **THEN** no block shows that line
- **AND** the note's text has "italic" in italics

#### Scenario: A definition in several lines
- **WHEN** the file has `[^x]: one` and, on the next line, `  two`
- **THEN** the note's text is "one two"

#### Scenario: An indented definition
- **WHEN** a line of the file is `  [^a]: not a definition`
- **THEN** it is shown as a paragraph with that text

### Requirement: The notes are listed at the end under "Notes"
stet SHALL add, after the last block of a document that references at least one footnote, a notes heading (the built-in styles draw the word "Notes") and one row for each referenced note, in the order of their numbers, each starting with its superscript number. A definition that is never referenced SHALL NOT be listed, and a document with no referenced note has no notes heading.

#### Scenario: Two notes
- **WHEN** the file references `[^one]` and then `[^two]`, and defines both
- **THEN** after the last block comes "Notes", then note ¹, then note ²

#### Scenario: No notes
- **WHEN** the file has no footnote reference with a definition
- **THEN** the page ends with the last block of the file, with no "Notes"

### Requirement: An image on its own line is a figure
stet SHALL make a figure of a paragraph that holds only an image, `![caption](path)`. The path SHALL be read from the file's folder, with `%xx` escapes decoded, and PNG, JPEG and SVG files SHALL be shown. The caption is the image's title (`![alt](path "title")`) when it has one and its alt text otherwise, with markup in the alt text kept as written; an image with neither has no caption. The figure SHALL NOT be drawn wider than the text column, nor wider than the image's own width.

#### Scenario: A figure with a caption
- **WHEN** the file has `![A slopegraph, with a caption beneath it.](kinds.svg)` on a line of its own and `kinds.svg` is beside the file
- **THEN** the block is a figure of that image with the caption "A slopegraph, with a caption beneath it."

#### Scenario: A figure with no caption
- **WHEN** the file has `![](kinds.svg)` on a line of its own
- **THEN** the block is a figure with no caption

#### Scenario: The size of an SVG
- **WHEN** an SVG figure's `<svg>` tag has no `width` and `height` but has `viewBox="0 0 320 200"`
- **THEN** the figure is 320 by 200 px before it is fitted to the column

### Requirement: An image that cannot be shown is an error in its place
stet SHALL show an error block in the figure's place when the image cannot be had, and the rest of the document SHALL be shown as usual. The message is `image not found: PATH` for a file that is not there, `unreadable image: PATH` for a file whose size cannot be read, and `remote image not fetched: URL` for an `http://` or `https://` image, which stet does not fetch. The built-in styles draw an error as `⚠` and the message.

#### Scenario: A missing file
- **WHEN** the file has `![gone](missing.png)` on a line of its own and there is no `missing.png`
- **THEN** the block shows `image not found: missing.png`

#### Scenario: A web image
- **WHEN** the file has `![A remote picture](https://example.com/picture.png)` on a line of its own
- **THEN** the block shows `remote image not fetched: https://example.com/picture.png`
- **AND** stet makes no request to the network

#### Scenario: The figures after an error
- **WHEN** the first of three figures is a web image, which is not fetched
- **THEN** its error block has no number
- **AND** the second and third figures keep the numbers 2 and 3

#### Scenario: A missing file is not counted
- **WHEN** the first of three figures names a file that is not there
- **THEN** its error block has no number
- **AND** the two figures after it have the numbers 1 and 2

### Requirement: A mermaid block is a diagram
stet SHALL draw a code block fenced as `mermaid` as a diagram and show it as a figure, no wider than a figure may be. A line `%% caption: TEXT` in the block SHALL give the diagram its caption; without one it has none. Flowcharts, sequence diagrams, pie charts and state diagrams are drawn.

#### Scenario: A diagram with a caption
- **WHEN** a mermaid block starts with `%% caption: A diagram with a caption.` and then holds a flowchart
- **THEN** the block is the drawn flowchart with the caption "A diagram with a caption."

#### Scenario: A diagram with no caption line
- **WHEN** a mermaid block holds `flowchart LR` and `A --> B` and no `%% caption:` line
- **THEN** the block is the drawn flowchart with no caption

#### Scenario: A wide diagram
- **WHEN** a flowchart is wider than the text column
- **THEN** it is scaled down to the widest a figure may be, and keeps its proportions

### Requirement: A diagram that cannot be drawn is an error in its place
stet SHALL show an error block that starts with `mermaid: ` in the place of a mermaid block that cannot be drawn: one with no diagram in it, an empty flowchart (`mermaid: empty flowchart`), or a flowchart with a shape left open (`mermaid: unclosed shape: ID`). A failure inside the diagram renderer SHALL be shown the same way, as `mermaid: the renderer panicked: …`, and stet SHALL keep running.

#### Scenario: A shape left open
- **WHEN** a mermaid block holds `flowchart TD` and the line ` A[`
- **THEN** the block shows `mermaid: unclosed shape: A[`
- **AND** the blocks before and after it are shown as usual

#### Scenario: Text that is no diagram
- **WHEN** a mermaid block holds `no diagram here`
- **THEN** the block shows an error that starts with `mermaid: `

### Requirement: A block that cannot be typeset shows its error
stet SHALL show, in the place of a block that Typst rejects, an error block with the message `typst: ` and what Typst said, and the other blocks SHALL be typeset as usual. If the error block itself cannot be typeset, stet says `render failed: MESSAGE` in the bar.

#### Scenario: One bad block
- **WHEN** one block of the document cannot be typeset and the others can
- **THEN** that block shows `typst: ` and the message
- **AND** every other block shows its image

### Requirement: A file that cannot be read is refused at the start
stet SHALL NOT open the page for a file that does not exist or is not UTF-8 text: it MUST refuse the file before it takes the terminal. An empty file is not refused: its page has no blocks.

#### Scenario: A file that is not there
- **WHEN** `stet missing.md` is run and there is no `missing.md`
- **THEN** no page is opened and the terminal is left as it was

#### Scenario: An empty file
- **WHEN** stet is run on a file of no bytes
- **THEN** stet starts, and the page has no blocks

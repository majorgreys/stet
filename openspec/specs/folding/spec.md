# folding Specification

## Purpose
Folding hides the body of a document so that its top layers can be read alone: the title, the subtitle, the abstract, the headings and the "Notes" line. The reader folds every section or one, by keys or by taps, and reviews the folded page as the open one. A fold hides blocks from the page only: their changes and notes still show on the heading that hides them.

## Requirements

### Requirement: A section is a head and the blocks under it
A section SHALL be a head and the blocks under it up to the next head. The heads are the title, every heading of any depth, and the "Notes" line above the endnotes. Folding a section MUST hide the blocks under its head and nothing else: the title, the subtitle, the abstract, every heading and the "Notes" line are never hidden.

#### Scenario: A heading's section ends at the next heading of any depth
- **WHEN** a `##` heading is followed by two paragraphs and then a `###` heading
- **THEN** the section of the `##` heading is the two paragraphs
- **AND** folding it leaves the `###` heading and the blocks under that heading on the page

#### Scenario: The title's section
- **WHEN** a document has a title, an abstract, a paragraph, and then its first heading
- **THEN** the paragraph is the title's section and folding it hides the paragraph
- **AND** the abstract stays on the page

#### Scenario: The endnotes are a section of their own
- **WHEN** a document ends in a heading with one paragraph, and has endnotes
- **THEN** the notes are the section of the "Notes" line, not of the last heading
- **AND** folding the last heading hides its paragraph and leaves the notes

#### Scenario: Blocks before the first head are in no section
- **WHEN** a document with no title starts with a paragraph and then has a heading with a paragraph under it
- **THEN** `zM` hides the paragraph under the heading and leaves the first paragraph on the page

### Requirement: stet starts with every section open
stet SHALL show every section open when it starts, and MUST NOT keep the folds from one run to the next.

#### Scenario: A file opened again
- **WHEN** the reader folds sections, quits, and opens the same file again
- **THEN** every section is open and no heading has a fold mark

### Requirement: zM folds every section
On the page, `z` then `M` SHALL fold every section, leaving the outline, and the bar SHALL say `outline: zR opens all`. It MUST forget the sections opened one at a time since the last `zM`.

#### Scenario: The outline of a layered document
- **WHEN** the reader presses `zM` on a document with a title, an abstract, body paragraphs, three headings with paragraphs and endnotes
- **THEN** the page shows the title, the abstract, the three headings and the "Notes" line, one after another with no gap for the hidden blocks
- **AND** the bar says `outline: zR opens all`

#### Scenario: zM again after opening one section
- **WHEN** the page is folded by `zM`, one section is opened with `Tab`, and the reader presses `zM` again
- **THEN** that section is folded again

#### Scenario: A page with nothing to fold
- **WHEN** the reader presses `zM` on a document that has no head with a block under it
- **THEN** nothing is hidden, the bar says `no sections to fold`, and the word `outline` is not lit

### Requirement: zR opens every section
On the page, `z` then `R` SHALL open every section, folded by `zM` or one at a time, and SHALL clear the bar's message.

#### Scenario: zR after zM
- **WHEN** the page is folded by `zM` and the reader presses `zR`
- **THEN** every block is on the page again and no heading has a fold mark
- **AND** the bar no longer says `outline: zR opens all`

#### Scenario: zR after single folds
- **WHEN** two sections were folded with `Tab` and the reader presses `zR`
- **THEN** both sections are open

### Requirement: za and Tab fold or open the selected block's section
On the page, `za` and `Tab` SHALL fold the section the selected block is in when it is open, and open it when it is folded, leaving the other sections as they are. The selected block may be the head or any block under it. A fold or opening that happens clears the bar's message.

#### Scenario: Tab on a selected heading
- **WHEN** the heading "One" is selected, with a paragraph under it, and the reader presses `Tab`
- **THEN** the paragraph is hidden and the blocks of the other sections stay
- **AND** `za` then shows the paragraph again

#### Scenario: Tab on a block under a heading
- **WHEN** a paragraph under the heading "One" is selected and the reader presses `Tab`
- **THEN** the section of "One" is folded and "One" is the selected block

#### Scenario: One section opened in the outline
- **WHEN** the page is folded by `zM` and the reader presses `Tab` on a folded heading
- **THEN** that heading's blocks are shown and every other section stays folded

#### Scenario: Tab while a note is typed
- **WHEN** the reader is typing a note and presses `Tab`
- **THEN** no section is folded or opened

### Requirement: za and Tab say why they did nothing
`za` and `Tab` SHALL fold nothing and say in the bar: `select a block first: tap it, or } {` when no block is selected; `no sections to fold` when a block is selected and the document has no head with a block under it; `no section here` otherwise, when the selected block is in no section or is a head with nothing under it.

#### Scenario: No selection
- **WHEN** no block is selected and the reader presses `Tab`
- **THEN** the bar says `select a block first: tap it, or } {` and nothing is folded

#### Scenario: The abstract
- **WHEN** the abstract is selected, the document has sections, and the reader presses `Tab`
- **THEN** the bar says `no section here` and nothing is folded

#### Scenario: A heading with nothing under it
- **WHEN** a heading directly followed by another heading is selected, other headings have blocks, and the reader presses `za`
- **THEN** the bar says `no section here`

#### Scenario: A document of paragraphs only
- **WHEN** a paragraph is selected in a document with no title and no heading, and the reader presses `Tab` or `za`
- **THEN** the bar says `no sections to fold`

### Requirement: Fold marks show while any section is folded
While at least one block is hidden by a fold, every head with a block under it SHALL have a mark in the page's left gutter, on its first line: `▸` when its section is folded, `▾` when it is open. A head with nothing under it, and any block that is not a head, MUST have no mark. With nothing folded there are no marks.

#### Scenario: Nothing folded
- **WHEN** every section is open
- **THEN** no heading has a mark

#### Scenario: One section folded
- **WHEN** the section of the heading "One" is folded and the heading "Two" has an open section with a paragraph
- **THEN** "One" has `▸` and "Two" has `▾`
- **AND** the title has `▾` if blocks lie between the abstract and the first heading, and the "Notes" line has `▾` if there are endnotes

#### Scenario: An empty section in a skeleton
- **WHEN** the page is folded by `zM` and a heading has nothing under it
- **THEN** that heading has no mark, while the headings with blocks have `▸`

#### Scenario: A heading of several lines
- **WHEN** a folded heading takes two lines of the pane
- **THEN** the mark is on its first line only
- **AND** when that line is scrolled off the top, no mark is drawn on the second

### Requirement: A selected heading's fold mark takes the selection bar's place
A fold mark SHALL be drawn dimmed. On a selected head, the mark SHALL be drawn in the style's accent colour, not dimmed, in the place of the selection bar on the head's first line; the selection bar `▌` is drawn on the head's other lines.

#### Scenario: A folded heading is selected
- **WHEN** the page is folded and the reader selects a heading that takes two lines
- **THEN** its first line has `▸` in the accent colour and its second line has `▌`
- **AND** the marks of the other headings stay dimmed

### Requirement: A tap on a fold mark folds or opens its section
A click or tap on any line of a head that has a fold mark, in a column left of the sixth column of the page (the gutter, the four columns after it, and the pane's margin left of the page), SHALL fold or open that head's section. It MUST NOT select the tapped head or quote it. Only when the fold hides the selected block does the selection change, to the head.

#### Scenario: A tap on the mark
- **WHEN** the page is folded, nothing is selected, and the reader taps the first column of the heading "One"
- **THEN** the section of "One" is opened and nothing is selected
- **AND** a tap on the fifth column of that line folds it again

#### Scenario: A tap on the mark of the selected heading
- **WHEN** a folded heading is selected and the reader taps its mark
- **THEN** its section is opened and nothing is sent to the agent

#### Scenario: A tap right of the zone
- **WHEN** the page is folded and the reader taps the sixth column of the heading "One"
- **THEN** "One" is selected and its section stays folded

#### Scenario: A page narrower than its pane
- **WHEN** the pane is 400 columns wide, so the page's gutter is column 50 (counting from 0), and the page is folded
- **THEN** a tap on a heading's line at column 20 or at column 54 folds or opens its section
- **AND** a tap at column 55 selects the heading

#### Scenario: A row with no mark
- **WHEN** the reader taps the first column of a heading while nothing is folded, or of the abstract while the page is folded
- **THEN** the block is selected and nothing is folded or opened

### Requirement: The word outline in the bar folds and opens the page
The word `outline` at the end of the bar SHALL be dimmed, and in the style's accent colour from a `zM` that folded the page until `zR`. On the phone the word is the `outline` button, typeset in the accent colour while lit, and a tap on it does the same (see the touch spec). On the Mac a click or tap in the last nine columns of the bar SHALL do what `zM` does when the word is not lit and what `zR` does when it is. Taps elsewhere on the bar do nothing.

#### Scenario: Two taps on outline
- **WHEN** every section is open and the reader taps `outline`
- **THEN** every section is folded, the word is lit and the bar says `outline: zR opens all`
- **AND** a second tap opens every section, dims the word and clears the message

#### Scenario: A tap left of the word
- **WHEN** the reader taps the bar ten columns from its right end
- **THEN** nothing is folded and nothing is selected

#### Scenario: The word stays lit while single sections are opened
- **WHEN** the page is folded by `zM` and the reader opens one section with `Tab`
- **THEN** the word `outline` stays lit, and a tap on it opens every section

#### Scenario: A page with nothing to fold
- **WHEN** the reader taps `outline` on a document with no head that has a block under it
- **THEN** the bar says `no sections to fold` and the word is not lit

#### Scenario: The button on the phone
- **WHEN** the page is shown on the phone, every section is open and the reader taps the `outline` button
- **THEN** every section is folded and the button is in the accent colour

### Requirement: A tap in the word's place does nothing while the word is not drawn
On the Mac a tap in the place of the word `outline` MUST do nothing while the word is not drawn: while a message has the whole bar, in a pane narrower than seven columns, and while a note or a search is being typed.

#### Scenario: A long message on a phone's bar
- **WHEN** stet says a message longer than the pane is wide on the phone
- **THEN** the message is over the page and the `outline` button is still in the bar, and a tap on it folds the page

#### Scenario: A long message on a narrow bar
- **WHEN** the pane is 44 columns wide on the Mac and the bar shows a message longer than 35 columns, which has the whole bar
- **THEN** a tap on the bar's right end folds nothing

#### Scenario: A message that leaves room
- **WHEN** the pane is 44 columns wide on the Mac and the bar says `outline: zR opens all`
- **THEN** the word `outline` is shown at the right end and a tap on it opens every section

#### Scenario: A search being typed
- **WHEN** the reader has pressed `/` and taps where the word would be
- **THEN** nothing is folded and the search is still being typed

### Requirement: A hidden block takes no place on the page
A block hidden by a fold SHALL take no line of the page and have no image placed, so the next shown block follows the head directly.

#### Scenario: The outline has no gaps
- **WHEN** a heading with a paragraph under it is folded
- **THEN** the next heading is drawn on the line after the folded heading's last line

### Requirement: A folded head carries the marks of the blocks it hides
The head of a folded section SHALL show, beside its own, the amber changed mark when any block it hides changed, and the blue noted mark when any block it hides has a review entry. The amber mark is down every line of the head; the blue mark is on its first line. When the section is opened, the marks are on the blocks themselves again. On the phone no head carries these marks, as no block does; its fold mark is still drawn, on the paper.

#### Scenario: An edit inside a folded section
- **WHEN** the page is folded and the file is saved with one word changed in a paragraph under the heading "One"
- **THEN** "One" has the amber mark in the right margin on each of its lines, and the page stays folded

#### Scenario: A note inside a folded section
- **WHEN** a paragraph with a note is hidden by folding its heading
- **THEN** the heading has the blue mark on its first line
- **AND** after `zR` the paragraph has the blue mark and the heading has none

#### Scenario: A changed endnote
- **WHEN** an endnote changed and the page is folded
- **THEN** the "Notes" line has the amber mark and the last heading does not

#### Scenario: A folded section on the phone
- **WHEN** the phone shows the page folded, and a paragraph under the heading "One" changed and another has a note
- **THEN** "One" has `▸` in the left margin and no amber or blue mark
- **AND** a tap on its `▸` opens the section

### Requirement: The selection is never hidden
When a fold hides the selected block, the head of its section SHALL become the selected block. `}` and `{` (and `]p`, `[p`) SHALL pass over hidden blocks, and stay where they are when no shown block lies that way.

#### Scenario: zM with a body block selected
- **WHEN** a paragraph under the heading "One" is selected and the reader presses `zM`
- **THEN** "One" is the selected block

#### Scenario: Stepping through the outline
- **WHEN** the page is folded and the heading "One" is selected
- **THEN** `}` selects the next heading, not a hidden paragraph of "One"
- **AND** `{` from "One" selects the abstract, passing over the hidden blocks of the title's section

#### Scenario: The end of the outline
- **WHEN** the page is folded, the "Notes" line is selected and the reader presses `}`
- **THEN** the "Notes" line stays selected

### Requirement: A search opens the section of its match
A search SHALL look in the blocks a fold hides as in the others. When the match is a hidden block, stet SHALL open that block's section, select the block and bring it on screen, and leave the other sections folded.

#### Scenario: A match in a folded section
- **WHEN** the page is folded by `zM` and the reader searches `/beta`, which is in a paragraph under the heading "Two"
- **THEN** the section of "Two" is opened and the paragraph is selected
- **AND** the section of "One" stays folded

### Requirement: Review works on a folded heading
A folded heading SHALL be selected, quoted (`y`, `Enter`, a tap on it when selected, right of the fold zone) and noted (`a`, `c`) like any block. What is sent to the agent MUST be the same as for the heading unfolded: the heading alone, without the blocks it hides.

#### Scenario: A folded heading quoted
- **WHEN** the page of `plan.md` is folded, the heading "One" is selected, and the reader presses `y`
- **THEN** the agent pane gets the quote `> One` under the `[review plan.md` line, as for the open heading
- **AND** the bar says `quoted to agent`

### Requirement: The block at the top of the pane keeps its place across a fold
When a section is folded or opened by `za`, `Tab`, a tap on a mark, or `zM`, the block at the top of the pane SHALL stay there, scrolled into by the same fraction, as far as the ends of the page allow. When that block is now hidden, the head of its section SHALL be at the top of the pane.

#### Scenario: A section above the reading place is folded
- **WHEN** the top of the pane is one line into the heading "Three" and a section above it is folded
- **THEN** the top of the pane is still one line into "Three"

#### Scenario: The block at the top is hidden
- **WHEN** the top of the pane is inside a paragraph under the heading "One" and the reader presses `zM`
- **THEN** "One" is at the top of the pane, or the outline is shown from its top when it is shorter than the pane

### Requirement: zR goes back to where zM was pressed
Opening every section (`zR` or a tap on the lit `outline`) SHALL put the page back at the block and line it was at when `zM` (or the tap on `outline`) folded it, provided that since then the reader has not scrolled the page, selected another block, or folded or opened a single section. Pressing `zM` again on the folded page, and a scroll that moves nothing, keep the place.

#### Scenario: zM and zR in the middle of a long document
- **WHEN** the reader is two pages down a long document, presses `zM`, and the outline, shorter than the pane, is shown from its top
- **THEN** `zR` shows the page with the same block at the top of the pane, at the same line of it, as before `zM`

#### Scenario: A body block was selected
- **WHEN** a paragraph is selected, the reader presses `zM` (its heading takes the selection) and then `zR`
- **THEN** the page is back where `zM` was pressed, and the heading is the selected block

### Requirement: A reader who moved in the outline is not taken back
When every section is opened after the reader scrolled, selected another block or toggled a section since `zM`, or with no `zM` before, stet SHALL keep the selected block on the line of the pane it is on, if it is on screen. Otherwise the block at the top of the pane stays at the top.

#### Scenario: A heading picked in the outline
- **WHEN** the page is folded, the reader selects the heading "Three" with `}` or a tap, it is on line 8 of the pane, and the reader presses `zR` or taps `outline`
- **THEN** "Three" is selected and still on line 8 of the pane, with its section open under it

#### Scenario: A scroll in the outline
- **WHEN** the outline is longer than the pane, the reader scrolls it so the heading "One" is at the top, with nothing selected, and presses `zR`
- **THEN** "One" is at the top of the pane

#### Scenario: A selection that is off screen
- **WHEN** the selected block is not on screen and the reader presses `zR`, with no place kept from `zM`
- **THEN** the block at the top of the pane stays at the top

### Requirement: Folds outlast a reload of the file
When the file changes on disk, a head whose block did not change SHALL keep its section folded or open as it was. A heading that is new or whose text changed follows the page's state: folded after `zM`, open otherwise. A block that comes into a folded section is hidden with it. Two headings of the same text fold apart.

#### Scenario: A paragraph added to a folded section
- **WHEN** the section of "Three" is folded and the file is saved with a new paragraph under "Three"
- **THEN** the new paragraph is hidden and "Three" keeps `▸`

#### Scenario: A reworded heading in the outline
- **WHEN** the page is folded by `zM`, the section of "One" is opened, and the file is saved with the text of "One" changed
- **THEN** the section of the reworded heading is folded

#### Scenario: Two headings with the same text
- **WHEN** a document has two headings "Notes on X", each with a paragraph, and the first is folded
- **THEN** the paragraph of the second stays on the page

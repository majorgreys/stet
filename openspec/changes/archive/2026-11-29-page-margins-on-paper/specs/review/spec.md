## MODIFIED Requirements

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

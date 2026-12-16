## ADDED Requirements

### Requirement: stet knows when its pane is on the phone
stet SHALL take its pane to be on the phone while the Rex client showing it (the `owner` of `rex block call -b $REX_BLOCK size`) is the iOS app, by that client's `info.platform` in `rex client list --json`. It SHALL ask when it starts, before it typesets, and again on every resize, since a pane moved to another device is resized for it. When Rex does not say, or stet has no `REX_BLOCK`, the pane is taken to be on the Mac.

#### Scenario: Opened on the phone
- **WHEN** stet starts in a pane shown by the iOS app
- **THEN** the first page it typesets is the phone's

#### Scenario: The reader picks up the phone
- **WHEN** a pane shown on the Mac is shown on the phone instead
- **THEN** the page is laid out and typeset for the phone, and back for the Mac when the Mac shows it again

#### Scenario: Rex does not answer
- **WHEN** `rex` fails, prints no JSON, or names no owner or no platform
- **THEN** the page is the Mac's

### Requirement: On the phone the margins are the page's paper
On the phone the columns beside the page SHALL be painted in the paper colour of the page's style and mode, so the page reads edge to edge. The selection bar and the fold marks SHALL be drawn on that paper, the fold marks and a block's stand-in text in the style's muted colour. Every line of the page above the bar is paper, below the last block too. On the Mac the columns beside the page keep the terminal's colours.

#### Scenario: A light page on the phone
- **WHEN** the page is shown on the phone in the house style's light mode
- **THEN** the column left of the page and the column right of it are the page's paper colour on every line of the page
- **AND** the bar below the page keeps the terminal's colours

#### Scenario: The selection on the phone
- **WHEN** a block is selected on the phone
- **THEN** the selection bar `▌` is drawn in the style's accent colour on the paper beside it

### Requirement: On the phone the page has no side margin of its own
On the phone the text column SHALL be the page's width when that is narrower than 38 times the body size: the paper columns beside the page are its only margin. The column's measure and a table's or a code block's wider room are as on the Mac.

#### Scenario: A page on the phone
- **WHEN** the page is 525 logical px wide on the phone and the body size is 18 px
- **THEN** a paragraph's column is 525 px wide, the page's whole width
- **AND** a table or a code block has the same column

## MODIFIED Requirements

### Requirement: The page is as wide as the pane
The page SHALL be the pane's columns less its gutter columns, and 297 columns at most: 3 gutter columns on the Mac (one left, two right), 2 on the phone (one each side). In a pane wider than the page and its gutters the page and its gutters SHALL be in the middle of the pane. A pane of fewer than 8 columns is treated as one of 8.

#### Scenario: An ordinary pane
- **WHEN** the pane is 95 columns wide on the Mac
- **THEN** the page is 92 columns wide and starts at the pane's left edge

#### Scenario: A pane on the phone
- **WHEN** the pane is 44 columns wide on the phone
- **THEN** the page is 42 columns wide, with one column of paper each side of it

#### Scenario: A very wide pane
- **WHEN** the pane is 400 columns wide on the Mac
- **THEN** the page is 297 columns wide
- **AND** 50 columns of the pane are left of the page and its gutters

### Requirement: The text column keeps a measure
The text column SHALL be at most 38 times the body size wide, centred on the page, and the page's side margins SHALL shrink before the column does: the column is the page's width less a margin (on the Mac) of 2.5% of it (10 px at least, 24 px at most) each side, when that is narrower. A code block or a table SHALL be given up to 56 times the body size when that is at least 4 times the body size wider than the text column.

#### Scenario: A wide page
- **WHEN** the page is 2376 logical px wide and the body size is 18 px
- **THEN** a paragraph is set in a column 684 px wide in the middle of the page
- **AND** a table or a code block may be 1008 px wide

#### Scenario: A narrow page
- **WHEN** the page is 400 logical px wide on the Mac and the body size is 18 px
- **THEN** a paragraph's column is 380 px wide, with 10 px of margin each side
- **AND** a table or a code block has the same column

### Requirement: A block is typeset again only when its look or its content changes
stet SHALL name a block's images by a key: a hash of the block as written and of what decides how it looks (the page's width, its side margin, the scale, the piece height, the type settings, the style, the row's number, and whether it is the abstract). A block whose key has images in the cache SHALL NOT be typeset. Blocks that are identical SHALL be typeset once.

#### Scenario: One paragraph is edited
- **WHEN** the file is saved with one paragraph changed, and every block had its images
- **THEN** only that paragraph is typeset again
- **AND** every other block keeps the images it had

#### Scenario: A section is added
- **WHEN** a heading is added above other headings
- **THEN** the headings after it whose number changed are typeset again
- **AND** the paragraphs under them are not

#### Scenario: A picture's file changes
- **WHEN** an image file named by the document has other bytes the next time the page is built (a reading of the document, a resize, a change of style)
- **THEN** its figure is typeset again
- **AND** a file whose bytes are the same is not, whatever its time

#### Scenario: The same width on both devices
- **WHEN** the page is as many logical px wide on the phone as it was on the Mac
- **THEN** the phone's blocks have other keys than the Mac's, and each device's images are reused only on that device

### Requirement: Images are cached on disk and never invalidated
stet SHALL write a block's images as `KEY-0.png`, `KEY-1.png`, … in the folder `tiles-rs` of stet's cache folder. It SHALL NOT delete or overwrite the images of another key, so a look that comes back (an edit undone, a size or a style used before, a new run of stet) typesets nothing. `KEY-0.png` appears only when all of a block's pieces are written.

#### Scenario: stet is started again on the same file
- **WHEN** stet opens a file it has shown before, in a pane of the same size, on the same device, in the same style
- **THEN** every block is shown from the cache and none is typeset

#### Scenario: An edit is undone
- **WHEN** a block is changed and then changed back to text it had before
- **THEN** the block is shown from the images made for that text and is not typeset again

#### Scenario: Images of an older stet
- **WHEN** the cache holds images made by a stet whose typesetting version (now `rs-6`) was another
- **THEN** they are not used, and the blocks are typeset again

### Requirement: The page is typeset again when the pane changes its width or its cells
On a resize stet SHALL ask the terminal for its size again and typeset the page for it when the page's width in pixels, its side margin, the scale or the piece height is no longer the same; a block the cache has images of at the new size is not typeset. A resize that changes none of them SHALL typeset nothing. The changed marks SHALL be kept.

#### Scenario: The pane is made narrower
- **WHEN** the pane is made narrower
- **THEN** every block is typeset for the new width, the blocks nearest the top of the screen first

#### Scenario: The pane is made as wide as it was before
- **WHEN** the pane goes back to a width it had earlier in this or another run, on the same device
- **THEN** the blocks are shown from the cache and none is typeset

#### Scenario: A tall pane is made a little shorter
- **WHEN** the pane's height changes and the piece height, held by `STET_BUDGET_ONE`, stays the same
- **THEN** no block is typeset

#### Scenario: The cell size changes
- **WHEN** the terminal reports cells of another size in pixels
- **THEN** stet deletes every image it sent to the terminal and typesets the page for the new cells

#### Scenario: The pane moves to the phone
- **WHEN** the pane is resized because the phone now shows it
- **THEN** the page is typeset for the phone's width and margins, and the changed marks are kept for when the Mac shows them

### Requirement: Changed blocks are marked in amber
After a reading of the changed file, every block that was not in the document before, by its text as written, SHALL have an amber `▎` in the right margin on each of its lines, and the bar SHALL say `1 block changed` or `N blocks changed`. On the phone the amber mark SHALL NOT be drawn; the bar still says how many blocks changed. The marks are of the last reading only: the next reading takes them away and sets its own. A reading with no new block says nothing.

#### Scenario: One block is edited
- **WHEN** the file is saved with one paragraph reworded
- **THEN** that paragraph has an amber `▎` down its right side and no other block has one
- **AND** the bar says `1 block changed`

#### Scenario: One block is edited, on the phone
- **WHEN** the file is saved with one paragraph reworded while the phone shows the pane
- **THEN** no block has an amber mark and the right margin is paper
- **AND** the bar says `1 block changed`

#### Scenario: The next save
- **WHEN** the file is then saved with another paragraph reworded
- **THEN** only that other paragraph is marked

#### Scenario: A block is taken out
- **WHEN** the file is saved with a block removed and nothing else changed
- **THEN** the block is gone from the page, no block is marked, and the bar's message does not change

#### Scenario: The pane is resized
- **WHEN** the pane is resized while blocks are marked
- **THEN** the same blocks are still marked

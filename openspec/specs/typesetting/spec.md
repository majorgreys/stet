# typesetting Specification

## Purpose
stet shows a markdown file as a typeset page in its pane: every block is an image made for the pane's width and cell size. This capability covers how the page is sized, when a block is typeset again and when its cached images are reused, how the page follows the file as it changes on disk, and how the images reach the terminal and leave it.

## Requirements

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

### Requirement: The page is typeset for the pane's pixels
stet SHALL typeset the page at the page's columns times the width of a cell in pixels, as the terminal reports it. When a cell is 24 px tall or taller the page SHALL be typeset at 2 physical px per logical px, and otherwise at 1.

#### Scenario: A dense display
- **WHEN** the pane is 95 columns of cells 16 px wide and 35 px tall
- **THEN** the page is 736 logical px wide and is drawn at scale 2, 1472 px across

#### Scenario: A coarse display
- **WHEN** the pane is 83 columns of cells 8 px wide and 16 px tall
- **THEN** the page is 640 logical px wide and is drawn at scale 1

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

### Requirement: Text stands in until the page can be typeset
Until the terminal reports a cell size that is not zero, stet SHALL show every block as its plain text, dimmed, typeset nothing, and ask for the cell size again every 100 ms. A block whose images are not made yet SHALL also be shown as its dimmed text, in the place its images will take.

#### Scenario: A new pane that reports no pixels
- **WHEN** stet starts in a pane whose size in pixels is reported as 0
- **THEN** the document is shown as dimmed text
- **AND** once a cell size is reported, the page is typeset without a key press

#### Scenario: A block still being typeset
- **WHEN** a block on screen has no images yet
- **THEN** its text is shown dimmed, inside the gutters and above the bar

### Requirement: A tall block is cut into pieces
A block's image taller than the piece height SHALL be cut into pieces of that height, the last one shorter. The piece height SHALL be the most whole rows of cells whose image, as wide as the page, is no more than `STET_BUDGET_ONE` decoded bytes (width × height × 4), and never shorter than one row of cells. On the Mac it is never taller than the pane either; on the phone it is not held to the pane, whose height the on-screen keyboard changes.

#### Scenario: The default budget
- **WHEN** `STET_BUDGET_ONE` is 9000000 and the pane is 95 columns by 62 rows of cells 16 × 35 px
- **THEN** no piece is taller than 1505 px, 43 rows of cells

#### Scenario: A short pane
- **WHEN** the same pane is 10 rows tall
- **THEN** no piece is taller than 350 px

#### Scenario: A budget smaller than one row of cells
- **WHEN** `STET_BUDGET_ONE` is 1
- **THEN** a piece is one row of cells tall

#### Scenario: The phone's pane
- **WHEN** `STET_BUDGET_ONE` is 9000000 and the pane is 44 columns by 36 rows of cells 25 × 55 px on the phone
- **THEN** no piece is taller than 2090 px, 38 rows of cells, whether the pane is 36 rows tall or 18 with the keyboard up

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

### Requirement: Scrolling, selecting and folding typeset nothing
Moving about the page SHALL NOT typeset any block: scrolling, moving the selection, folding and opening sections, searching, and sending a quote or a note reuse the images there are.

#### Scenario: A section is opened
- **WHEN** a folded section is opened
- **THEN** its blocks are shown from the images they had before the fold
- **AND** no block is typeset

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

#### Scenario: The keyboard on the phone
- **WHEN** the on-screen keyboard opens or closes on the phone and the pane's height changes with it
- **THEN** no block is typeset

#### Scenario: The cell size changes
- **WHEN** the terminal reports cells of another size in pixels
- **THEN** stet deletes every image it sent to the terminal and typesets the page for the new cells

#### Scenario: The pane moves to the phone
- **WHEN** the pane is resized because the phone now shows it
- **THEN** the page is typeset for the phone's width and margins, and the changed marks are kept for when the Mac shows them

### Requirement: Blocks near the screen are typeset first
stet SHALL send the blocks that need images to be typeset in order of their distance from the first block on screen, nearest first. When more than 24 blocks are to be typeset, the first 12 SHALL be typeset and shown before the rest. A new typesetting of the page (a resize, a change of the file or of the style) SHALL give up what is left of the one before it, and its late answers SHALL NOT be shown.

#### Scenario: A long document is opened
- **WHEN** stet opens a document of 40 blocks with none in the cache
- **THEN** the 12 blocks nearest the top of the screen have their images before the other 28 are typeset

#### Scenario: A resize during typesetting
- **WHEN** the pane is resized while blocks are still being typeset for the old size
- **THEN** the pages of the old size not yet drawn are not drawn
- **AND** a page of the old size that arrives late is not shown

### Requirement: The page follows the file on disk
stet SHALL read the file again when it changes on disk, with no key press: written in place, or replaced by a rename. Changes less than 100 ms apart are one change; a change to another file of the folder, or one that leaves the file's time and size as they were, is none.

#### Scenario: The agent saves the file
- **WHEN** the file is saved with one block changed
- **THEN** the page shows the new text without a key press

#### Scenario: A save by rename
- **WHEN** an editor writes `plan.md.tmp` and renames it onto `plan.md`
- **THEN** stet reads the new file once
- **AND** it still follows `plan.md` on the saves after that

#### Scenario: Another file in the folder
- **WHEN** another file in the document's folder is written
- **THEN** stet reads nothing again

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

### Requirement: A half-written file does not replace the page
A file that cannot be read (deleted, or not valid UTF-8), or that reads as empty where a document is shown, SHALL leave the page, the selection and the marks as they are, and the bar SHALL say `could not read FILE`, with the file's name. The next whole reading is shown as any other.

#### Scenario: The file is caught truncated
- **WHEN** the file is found empty while stet shows a document
- **THEN** the page stays as it is and the bar says `could not read plan.md`

#### Scenario: The file is caught cut inside a character
- **WHEN** the file ends in the middle of a UTF-8 character
- **THEN** the page stays as it is and the bar says `could not read plan.md`

#### Scenario: The file is whole again
- **WHEN** the file is then saved whole with one block changed
- **THEN** the page shows it, and only the changed block is marked

### Requirement: The start of a document does not mark the rest as new
When a reading is shorter than the document before it and is its start (its last block perhaps cut), stet SHALL show it, and SHALL mark the next reading against the last whole document, not against the shorter one. This holds for one reading only.

#### Scenario: A save caught half-way
- **WHEN** a document of four blocks is read as its first two blocks and the start of the third
- **AND** it is then read whole, with its fourth block reworded
- **THEN** after the second reading only the fourth block is marked, and the bar says `1 block changed`

#### Scenario: Blocks removed for good
- **WHEN** a document is saved without its last blocks, is read a second time, and a block is later added at its end
- **THEN** the added block is marked

### Requirement: An image is sent to the terminal once while it is held
stet SHALL send a piece to the terminal as a kitty graphics image (zlib-compressed RGBA) the first time it is drawn, and place it from then on with placeholder cells, so that scrolling over pieces the terminal holds sends text only. A piece deleted under the budget is sent again when it comes near the screen. A piece SHALL be padded with the page's background to the page's width and a whole number of rows of cells, so it is shown pixel for pixel.

#### Scenario: Scrolling over a block already shown
- **WHEN** the reader scrolls down a line and back
- **THEN** no image is sent again; only placeholder cells are rewritten

#### Scenario: A piece deleted under the budget comes back
- **WHEN** a piece was deleted from the terminal to keep under `STET_BUDGET_ALL` and the reader scrolls back to it
- **THEN** stet reads it from the cache folder and sends it again; nothing is typeset

#### Scenario: A piece that is not whole cells
- **WHEN** a piece is 790 × 710 px on a page 50 columns of 16 × 35 px cells
- **THEN** the image sent is 800 × 735 px, 21 rows of cells

### Requirement: The terminal holds the images near the screen, under a budget
A piece SHALL have its image sent to the terminal when it comes within one screen above or below the screen, and its image SHALL stay there when it moves further away, until the images held are over the budget: more than `STET_BUDGET_ALL` decoded bytes. stet SHALL then delete those furthest from the screen, by id, until they fit. Pieces near the screen are never deleted: if they alone are over the budget the bar says `images near the screen are over the budget`.

#### Scenario: Reading down a long block
- **WHEN** the reader scrolls through a block of 20 pieces with a budget of 7 pieces
- **THEN** the pieces on screen always have their images
- **AND** the pieces furthest behind are deleted from the terminal, the furthest first

#### Scenario: Scrolling back
- **WHEN** the reader scrolls back to a piece that was deleted
- **THEN** the piece is sent to the terminal again and no block is typeset

#### Scenario: The screen alone is over the budget
- **WHEN** the pieces within one screen of the screen are more than the budget
- **THEN** none of them is deleted
- **AND** the bar says `images near the screen are over the budget`

#### Scenario: A cached image cannot be read
- **WHEN** a piece's file in the cache cannot be read as an image
- **THEN** the block's text is shown in its place and the bar says `could not read an image`

### Requirement: stet leaves no image in the terminal
stet SHALL delete from the terminal the images of blocks that are no longer on the page as typeset (after an edit, a resize or a change of style), and on exit every image it sent.

#### Scenario: Quitting
- **WHEN** the reader quits stet
- **THEN** every image stet sent to the terminal is deleted by its id before the terminal is given back

### Requirement: A frame is shown whole
stet SHALL write each frame as one synchronized update (`ESC[?2026h` … `ESC[?2026l`), with the frame's image deletes inside it, so the terminal never shows a page half moved. stet SHALL NOT clear the whole screen (`ESC[2J`): on a resize it wipes the pane line by line.

#### Scenario: A scroll
- **WHEN** a scroll rewrites many lines of the pane
- **THEN** the bytes of the frame begin with `ESC[?2026h` and end with `ESC[?2026l`, once each

#### Scenario: A resize
- **WHEN** the pane is resized
- **THEN** stet writes no `ESC[2J`

### Requirement: stet knows when its pane is on the phone
stet SHALL take its pane to be on the phone while the Rex client showing it (the `owner` of `rex block call -b $REX_BLOCK size`) is the iOS app, by that client's `info.platform` in `rex client list --json`. It SHALL ask when it starts, before it typesets, and again on a resize that changes the pane's columns or its cells, as a move to another device does. When Rex does not say, or stet has no `REX_BLOCK`, the pane is taken to be on the Mac.

#### Scenario: Opened on the phone
- **WHEN** stet starts in a pane shown by the iOS app
- **THEN** the first page it typesets is the phone's

#### Scenario: The reader picks up the phone
- **WHEN** a pane shown on the Mac is shown on the phone instead
- **THEN** the page is laid out and typeset for the phone, and back for the Mac when the Mac shows it again

#### Scenario: Rex does not answer
- **WHEN** `rex` fails, prints no JSON, or names no owner or no platform
- **THEN** the page is the Mac's

#### Scenario: The keyboard opens
- **WHEN** the on-screen keyboard opens on the phone and the pane loses half its lines
- **THEN** stet does not ask Rex which device shows the pane

### Requirement: On the phone the margins are the page's paper
On the phone the columns beside the page SHALL be painted in the paper colour of the page's style and mode, so the page reads edge to edge. The selection bar and the fold marks SHALL be drawn on that paper, the fold marks and a block's stand-in text in the style's muted colour. The bar is on the style's surface (the touch spec). Every line of the page above the bar is paper, below the last block too. On the Mac the columns beside the page keep the terminal's colours.

#### Scenario: A light page on the phone
- **WHEN** the page is shown on the phone in the house style's light mode
- **THEN** the column left of the page and the column right of it are the page's paper colour on every line of the page
- **AND** the bar below the page is on the style's surface, its buttons typeset on it

#### Scenario: The selection on the phone
- **WHEN** a block is selected on the phone
- **THEN** the selection bar `▌` is drawn in the style's accent colour on the paper beside it

### Requirement: On the phone the page has no side margin of its own
On the phone the text column SHALL be the page's width when that is narrower than 38 times the body size: the paper columns beside the page are its only margin. The column's measure and a table's or a code block's wider room are as on the Mac.

#### Scenario: A page on the phone
- **WHEN** the page is 525 logical px wide on the phone and the body size is 18 px
- **THEN** a paragraph's column is 525 px wide, the page's whole width
- **AND** a table or a code block has the same column

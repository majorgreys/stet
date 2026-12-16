## MODIFIED Requirements

### Requirement: A tall block is cut into pieces
A block's image taller than the piece height SHALL be cut into pieces of that height, the last one shorter. The piece height SHALL be the most whole rows of cells whose image, as wide as the page, is no more than `STET_BUDGET_ONE` decoded bytes (width × height × 4), and 297 rows of cells at most, the most a placeholder image can show. It SHALL never be shorter than one row of cells. It SHALL NOT depend on the pane's height, on the Mac or on the phone.

#### Scenario: The default budget
- **WHEN** `STET_BUDGET_ONE` is 16000000 and the pane is 95 columns by 62 rows of cells 16 × 35 px
- **THEN** no piece is taller than 2695 px, 77 rows of cells

#### Scenario: A short pane
- **WHEN** the same pane is 10 rows tall
- **THEN** no piece is taller than 2695 px, the same as in the tall pane

#### Scenario: A narrow page
- **WHEN** `STET_BUDGET_ONE` is 16000000 and the pane is 20 columns by 24 rows of cells 8 × 16 px
- **THEN** no piece is taller than 4752 px, 297 rows of cells

#### Scenario: A budget smaller than one row of cells
- **WHEN** `STET_BUDGET_ONE` is 1
- **THEN** a piece is one row of cells tall

#### Scenario: The phone's pane
- **WHEN** `STET_BUDGET_ONE` is 16000000 and the pane is 44 columns by 36 rows of cells 25 × 55 px on the phone
- **THEN** no piece is taller than 3795 px, 69 rows of cells, whether the pane is 36 rows tall or 18 with the keyboard up

### Requirement: The page is typeset again when the pane changes its width or its cells
On a resize stet SHALL ask the terminal for its size again and typeset the page for it when the page's width in pixels, its side margin, the scale or the piece height is no longer the same; a block the cache has images of at the new size is not typeset. A resize that changes none of them SHALL typeset nothing, and a change of the pane's height alone changes none of them. The changed marks SHALL be kept.

#### Scenario: The pane is made narrower
- **WHEN** the pane is made narrower
- **THEN** every block is typeset for the new width, the blocks nearest the top of the screen first

#### Scenario: The pane is made as wide as it was before
- **WHEN** the pane goes back to a width it had earlier in this or another run, on the same device
- **THEN** the blocks are shown from the cache and none is typeset

#### Scenario: A tall pane is made a little shorter
- **WHEN** the pane's height changes and its width stays the same
- **THEN** no block is typeset

#### Scenario: The pane is made much shorter on the Mac
- **WHEN** the pane's height changes on the Mac from 62 rows to 10, or from 10 to 62, and its width stays the same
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

## ADDED Requirements

### Requirement: Each frame is shown whole
stet SHALL write each frame as one synchronized update: `CSI ? 2026 h` before anything of the frame, its image deletes and uploads included, and `CSI ? 2026 l` after the last of it. A terminal that honours the mode shows the frame at once, never part of it.

#### Scenario: A scroll step that sends images
- **WHEN** a scroll step deletes images, sends new ones and draws their cells
- **THEN** what stet writes for that frame starts with `CSI ? 2026 h` and ends with `CSI ? 2026 l`, with every delete and upload between them

#### Scenario: A frame that sends no image
- **WHEN** a frame only moves the text, or changes the bar
- **THEN** it is wrapped the same way

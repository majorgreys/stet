## MODIFIED Requirements

### Requirement: On the phone the margins are the page's paper
On the phone the columns beside the page SHALL be painted in the paper colour of the page's style and mode, so the page reads edge to edge. The selection bar and the fold marks SHALL be drawn on that paper, the fold marks and a block's stand-in text in the style's muted colour. The bar is on the style's surface (the touch spec). Every line of the page above the bar is paper, below the last block too. On the Mac the columns beside the page keep the terminal's colours.

#### Scenario: A light page on the phone
- **WHEN** the page is shown on the phone in the house style's light mode
- **THEN** the column left of the page and the column right of it are the page's paper colour on every line of the page
- **AND** the bar below the page is on the style's surface, its buttons typeset on it

#### Scenario: The selection on the phone
- **WHEN** a block is selected on the phone
- **THEN** the selection bar `▌` is drawn in the style's accent colour on the paper beside it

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

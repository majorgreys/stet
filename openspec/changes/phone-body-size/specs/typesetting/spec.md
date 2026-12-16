## ADDED Requirements

### Requirement: The phone's page is typeset at the phone's body size
While its pane is on the phone and `STET_SIZE` is not set, stet SHALL typeset the page at a body size of 26 px, and everything a style derives from the body size (headings, the abstract, code, notes, the bar's buttons) follows it. When the pane moves between the Mac and the phone the size SHALL change with the layout, and each device's blocks are typeset once and then come from the cache. On the Mac the page is typeset as before, to the pixel.

#### Scenario: A page on the phone
- **WHEN** a document is shown on the phone with no `STET_SIZE`
- **THEN** its paragraphs are set at 26 px, 52 device px at scale 2

#### Scenario: The reader picks up the phone
- **WHEN** a pane shown on the Mac at 18 px is shown on the phone instead
- **THEN** the page is typeset at 26 px, and at 18 px again when the Mac shows it

#### Scenario: Back on a device already seen
- **WHEN** the pane returns to a device that has shown this document at this width
- **THEN** its images come from the cache and nothing is typeset

#### Scenario: STET_SIZE on the phone
- **WHEN** stet is run with `STET_SIZE=20` in a pane the phone shows
- **THEN** the page is typeset at 20 px

#### Scenario: The bar at the phone's size
- **WHEN** the phone's bar is shown in a pane 44 columns wide
- **THEN** its five buttons `↑ ↓ quote note outline` are whole, each within its own columns

## MODIFIED Requirements

### Requirement: On the phone the page has no side margin of its own
On the phone the text column SHALL be the page's width when that is narrower than 38 times the body size: the paper columns beside the page are its only margin. The column's measure and a table's or a code block's wider room are as on the Mac.

#### Scenario: A page on the phone
- **WHEN** the page is 525 logical px wide on the phone and the body size is 26 px
- **THEN** a paragraph's column is 525 px wide, the page's whole width
- **AND** a table or a code block has the same column

### Requirement: Images are cached on disk and never invalidated
stet SHALL write a block's images as `KEY-0.png`, `KEY-1.png`, … in the folder `tiles-rs` of stet's cache folder. It SHALL NOT delete or overwrite the images of another key, so a look that comes back (an edit undone, a size or a style used before, a new run of stet) typesets nothing. `KEY-0.png` appears only when all of a block's pieces are written.

#### Scenario: stet is started again on the same file
- **WHEN** stet opens a file it has shown before, in a pane of the same size, on the same device, in the same style
- **THEN** every block is shown from the cache and none is typeset

#### Scenario: An edit is undone
- **WHEN** a block is changed and then changed back to text it had before
- **THEN** the block is shown from the images made for that text and is not typeset again

#### Scenario: Images of an older stet
- **WHEN** the cache holds images made by a stet whose typesetting version (now `rs-7`) was another
- **THEN** they are not used, and the blocks are typeset again

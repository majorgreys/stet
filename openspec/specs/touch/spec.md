# touch Specification

## Purpose

How stet is used by touch on the phone: the bar of buttons that stands for the keys and how it is typeset, messages over the page, the buttons for a line being typed, and when stet hides and shows the phone's on-screen keyboard.

## Requirements

### Requirement: On the phone the bar is one row of buttons, typeset in the style
On the phone the bar SHALL be the pane's last line, an image the style typesets in its fonts on its `surface` colour, set apart from the page's paper: six buttons, left to right `↑`, `↓`, `quote`, `note`, `outline` and `pdf`, parted by hairlines, the pane's columns shared among them with none left over. No key hints are shown.

#### Scenario: The phone's pane
- **WHEN** the pane is 44 columns by 36 lines on the phone and nothing is typed
- **THEN** the page has 35 lines and the bar shows `↑`, `↓`, `quote`, `note`, `outline` and `pdf` over columns of 7, 7, 7, 7, 8 and 8

#### Scenario: The Mac
- **WHEN** the same file is shown on the Mac
- **THEN** the bar is one line with the key hints and the word `outline`, as before

### Requirement: The bar is typeset once for each of its looks
The bar's image SHALL be typeset once for each style, mode, width and state (the page; the page with `outline` lit; a note typed; a search typed) and kept in the cache, so that scrolling, selecting, folding and typing typeset no bar. Until its image is made, the bar SHALL show the buttons' labels as text in their columns.

#### Scenario: Scrolling
- **WHEN** the bar's image is made and the reader scrolls through the page
- **THEN** no bar is typeset

#### Scenario: The first frame
- **WHEN** stet opens on the phone and the bar's image is not yet made
- **THEN** the bar shows `↑`, `↓`, `quote`, `note` and `outline` as text in their columns, and a tap on one works

### Requirement: A tap on a button does what its key does
A tap anywhere in a button's columns on the bar SHALL do what the button's key does on the page: `↑` as `{`, `↓` as `}`, `quote` as `⏎`, `note` as `a`, `outline` as a tap on the word `outline` (`zM`, or `zR` while the word is lit, which lights the button), and `pdf` as `p`.

#### Scenario: Stepping through the blocks
- **WHEN** no block is selected and the reader taps `↓`, then `↓` again, then `↑`
- **THEN** the block at the top of the pane is selected, then the next one, then the first again

#### Scenario: A quote by button
- **WHEN** a block is selected and the reader taps `quote`
- **THEN** the block is quoted to the agent and stet says `quoted to agent`

#### Scenario: A note with nothing selected
- **WHEN** no block is selected and the reader taps `note`
- **THEN** stet says `select a block first: tap it, or } {` and no prompt opens

#### Scenario: The outline
- **WHEN** every section is open and the reader taps `outline`, then taps it again
- **THEN** every section is folded and the button's word is in the accent colour, then every section is open and it is not

#### Scenario: A PDF by button
- **WHEN** the reader taps `pdf`
- **THEN** stet says `making pdf…` and the PDF opens on the phone

### Requirement: A message on the phone is an overlay over the page
On the phone a message SHALL show over the page's last line, dimmed on the page's paper, for as long as it would show on the Mac; the line's page is drawn again when it goes, and the bar's buttons SHALL be drawn and work while it shows.

#### Scenario: After a quote
- **WHEN** the reader taps `quote`
- **THEN** `quoted to agent` shows over the page's last line, the five buttons are still drawn, and a tap on `↓` at once selects the next block
- **AND** 3 seconds later the page's last line is the page again

### Requirement: A line being typed on the phone has cancel and send buttons
While a note or a search is typed on the phone, the bar's left columns SHALL show the line being typed, as text, and its right 18 columns a typeset image of two buttons: `cancel`, which does what Esc does, and `send` for a note or `find` for a search, which does what Enter does. A tap on the typed line does nothing.

#### Scenario: A note sent by button
- **WHEN** a block is selected, the reader taps `note`, types `why?` and taps `send`
- **THEN** the comment is sent to the agent as if Enter were pressed

#### Scenario: A search given up
- **WHEN** the reader presses `/`, types `cache` and taps `cancel`
- **THEN** the search line closes, nothing is searched, and the five buttons are back

#### Scenario: A long note
- **WHEN** the note typed is longer than the bar's left columns
- **THEN** the kind, the end of the text and the cursor stay in sight left of the buttons

### Requirement: A tap on the phone does not leave the keyboard up
On the phone, after a tap anywhere in the pane (the page, its margins or the bar) while no line is being typed, stet SHALL ask Rex to hide the keyboard of the client showing the pane (`rex -C CLIENT do client.keyboard.hide`). On the Mac stet SHALL NOT ask.

#### Scenario: A tap on a block
- **WHEN** the reader taps a block on the phone, and Rex brings up the keyboard for the tap
- **THEN** stet asks Rex to hide the keyboard, and the block is selected

#### Scenario: A tap that ends in a prompt
- **WHEN** a block is selected and the reader taps `note`
- **THEN** stet does not hide the keyboard

### Requirement: A line to type brings the keyboard up, and its end takes it down
On the phone, when a note's prompt or a search opens, by a key or a button, stet SHALL ask Rex to show the keyboard (`client.keyboard.show`); when it closes, sent, run or cancelled, stet SHALL ask Rex to hide it.

#### Scenario: A note by button
- **WHEN** a block is selected and the reader taps `note`
- **THEN** the prompt opens and stet asks Rex to show the keyboard
- **AND** when the reader taps `send`, stet asks Rex to hide it

### Requirement: Rex's keyboard never holds up the page
stet SHALL ask Rex to hide or show the keyboard without waiting for its answer, and a request Rex refuses or does not answer (the phone not connected, an app that does not offer the action) SHALL change nothing on the page or in the bar.

#### Scenario: The phone has gone to sleep
- **WHEN** the reader taps a block and Rex says the phone is waiting to reconnect
- **THEN** the block is selected and the bar says nothing about the keyboard

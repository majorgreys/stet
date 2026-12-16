## MODIFIED Requirements

### Requirement: On the phone the bar is one row of buttons, typeset in the style
On the phone the bar SHALL be the pane's last line, an image the style typesets in its fonts on its `surface` colour, set apart from the page's paper: six buttons, left to right `↑`, `↓`, `quote`, `note`, `outline` and `pdf`, parted by hairlines, the pane's columns shared among them with none left over. No key hints are shown.

#### Scenario: The phone's pane
- **WHEN** the pane is 44 columns by 36 lines on the phone and nothing is typed
- **THEN** the page has 35 lines and the bar shows `↑`, `↓`, `quote`, `note`, `outline` and `pdf` over columns of 7, 7, 7, 7, 8 and 8

#### Scenario: The Mac
- **WHEN** the same file is shown on the Mac
- **THEN** the bar is one line with the key hints and the word `outline`, as before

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

## ADDED Requirements

### Requirement: STET_BYTES says when each input was taken and each frame was written
stet SHALL write to `STET_BYTES` a line `input KIND T` when it takes an input from the terminal or sees the document or a style change on disk, and a line `at N T` after the line of frame N. T is the time in whole ms since the Unix epoch: for an input, when stet read it; for a frame, when its last byte was written to the terminal. KIND is `key`, `mouse` (a click or a tap), `wheel` (a scroll, a swipe on the phone), `resize`, `file` (a change on disk, timed when stet takes it) or `other`. The mouse only moving is no input and gets no line. T is the time the input was read, also when stet was busy with a frame and handled it later. The lines `frame`, `piece` and `total` are as before, and `total`'s counts do not count these lines.

#### Scenario: A key and its frame
- **WHEN** stet is run with `STET_BYTES` set and `j` is sent to it
- **THEN** the file has a line `input key T1`, then the frame's line, then `at N T2` with N that frame's number and T2 at least T1

#### Scenario: A swipe
- **WHEN** the page is swiped on the phone and stet takes three scroll events
- **THEN** the file has three `input wheel` lines, each with the time it was read

#### Scenario: Without STET_BYTES
- **WHEN** stet is run with no `STET_BYTES`
- **THEN** no time is taken for these lines and nothing is written

### Requirement: STET_MARK=1 paints a cell that steps with each answer to an input
With `STET_MARK=1` stet SHALL paint the cell at the top left of its pane as a solid block, in one of four colours (red `#ff0000`, green `#00ff00`, blue `#0000ff`, yellow `#ffff00`), and step to the next colour in each frame that is the first one drawn after an input, a change on disk among them. Frames drawn for another reason (an image made, a page typeset, a status that leaves the bar) SHALL keep the colour. The cell is text, not an image, is drawn over whatever the pane has there, and in a frame that steps it is written before the frame's images are sent, so it reaches the screen as stet's answer starts to arrive. `at` lines of frames that stepped the colour end with the colour's number: `at N T mark 0` to `mark 3`. Without the variable, or with any other value, no cell is painted and no `at` line ends in `mark`.

#### Scenario: A key steps the marker
- **WHEN** stet is run with `STET_MARK=1` and `STET_BYTES` set, shows red, and `C-d` is sent
- **THEN** the next frame paints the cell green, and its `at` line ends `mark 1`

#### Scenario: Images arriving do not step it
- **WHEN** a frame after that one draws an image that was just made
- **THEN** the cell stays green, and that frame's `at` line has no `mark`

#### Scenario: Four inputs
- **WHEN** four more inputs are taken, each followed by a frame
- **THEN** the cell is blue, yellow, red, then green

#### Scenario: Not set
- **WHEN** stet is run without `STET_MARK`
- **THEN** the pane's top left cell is as it always was

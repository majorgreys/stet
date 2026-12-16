## MODIFIED Requirements

### Requirement: The bar on the last line shows the key hints
The last line of the pane SHALL be the bar, and the page SHALL have the lines above it; on the phone the bar is a row of buttons (see the touch spec). With nothing else to show, the bar SHALL show, dimmed, the hints `}{ select  ⏎ quote  a note  zM outline  / search  q quit`. Where they do not all fit, it SHALL show only those that fit whole, from the first, and none cut short.

#### Scenario: A wide pane
- **WHEN** the pane is 65 columns wide or wider and the bar has nothing else to show
- **THEN** the bar starts with `}{ select  ⏎ quote  a note  zM outline  / search  q quit`

#### Scenario: A phone's pane
- **WHEN** the pane is 44 columns wide on the phone and the bar has nothing else to show
- **THEN** the bar shows no hints, only the five buttons

#### Scenario: A narrow pane on the Mac
- **WHEN** the pane is 44 columns wide on the Mac and the bar has nothing else to show
- **THEN** the bar's hints are `}{ select  ⏎ quote  a note` and no part of the fourth hint

### Requirement: A message takes the hints' place for three seconds
What stet has to say SHALL show in the bar in place of the key hints (on the phone, over the page's last line, the buttons staying in the bar), dimmed, on one line, with each run of spaces and newlines in it made one space. It SHALL stay for 3 seconds from when it was last said, and then the bar SHALL show, without a key press, the key hints, or a broken style's message while a style is broken. A line being typed SHALL show in place of both.

#### Scenario: A message goes after 3 seconds
- **WHEN** the bar shows `search wrapped` and 3 seconds pass with nothing said
- **THEN** the bar shows the key hints again

#### Scenario: A message said again
- **WHEN** a message is said, and said again 2 seconds later
- **THEN** it is still in the bar 4 seconds after the first time and gone 5 seconds after it

#### Scenario: A line being typed comes first
- **WHEN** the bar has a message and a note or a search is being typed
- **THEN** the bar shows the line being typed, not the message

### Requirement: The bar's text stands clear of the word outline
On the page, on the Mac, the bar SHALL end in the word `outline` in the pane's last seven columns, and the hints or a message SHALL stop at least two columns short of it. A message too long for that SHALL have the whole bar, with the word not drawn until the message goes, and SHALL be cut at the pane's last column if longer still. A pane narrower than seven columns SHALL show no word.

#### Scenario: A message that fits beside the word
- **WHEN** the pane is 40 columns wide and a message is 31 columns long
- **THEN** the bar shows the message, two spaces, and `outline`

#### Scenario: A message one column longer
- **WHEN** the pane is 40 columns wide and a message is 32 columns long
- **THEN** the bar shows the whole message and not the word `outline`

#### Scenario: A message longer than the pane
- **WHEN** the pane is 40 columns wide and a message is 60 columns long
- **THEN** the bar shows the message's first 40 columns

#### Scenario: A waiting key with no word
- **WHEN** a message has the whole bar and the reader presses `g`
- **THEN** `g` shows in the bar's last column, with the message stopping two columns short of the pane's edge

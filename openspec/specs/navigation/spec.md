# navigation Specification

## Purpose

Navigation is how the reader moves about a page in stet's pane: scrolling with keys and the wheel, choosing a block with keys or a tap, searching for text, and quitting. It also covers the bar on the pane's last line, which shows the key hints, what stet has to say, and the line being typed.

## Requirements

### Requirement: j, k and the arrow keys scroll two lines
On the page, `j` and the Down arrow SHALL scroll the page down by two lines of the pane, and `k` and the Up arrow SHALL scroll it up by two lines, whatever the size of a cell.

#### Scenario: j scrolls down
- **WHEN** the page is at its top, is longer than the pane, and the reader presses `j`
- **THEN** the page's third line is the first line of the pane

#### Scenario: Up arrow scrolls up
- **WHEN** the page is scrolled down four lines and the reader presses the Up arrow
- **THEN** the page is scrolled down two lines

### Requirement: The wheel scrolls three lines a notch, or one where cells are tall
On the page, one notch of the mouse wheel (or a swipe the terminal reports as one) SHALL scroll three lines in its direction. Where a cell is 48 pixels tall or taller, one notch SHALL scroll one line. Until the terminal has given its cell size, a notch SHALL scroll three lines.

#### Scenario: Wheel on a desktop pane
- **WHEN** a cell is 16×35 pixels and the wheel turns one notch down
- **THEN** the page scrolls down three lines

#### Scenario: Swipe on a phone's pane
- **WHEN** a cell is 25×55 pixels and the wheel turns one notch down
- **THEN** the page scrolls down one line

### Requirement: Half a page and a page are measured from the pane
`Ctrl-d` and `Ctrl-u` SHALL scroll down and up by half the page's lines, rounded, and at least one line. `Ctrl-f`, `space` and PageDown SHALL scroll down, and `Ctrl-b`, `b` and PageUp up, by 85% of the page's lines, rounded, and at least one line. The page's lines are the pane's lines less the bar's one.

#### Scenario: Half a page
- **WHEN** the pane is 21 lines tall and the reader presses `Ctrl-d` at the top of a long page
- **THEN** the page scrolls down 10 lines

#### Scenario: A page
- **WHEN** the pane is 21 lines tall and the reader presses `space` at the top of a long page
- **THEN** the page scrolls down 17 lines
- **AND** the last 3 lines that were on screen are still on screen

### Requirement: gg, G, ge, Home and End go to the ends of the page
`gg` and Home SHALL scroll to the top of the page. `G`, `ge` and End SHALL scroll to the bottom, where the page's last line is the last line above the bar.

#### Scenario: To the bottom and back
- **WHEN** the reader presses `G` on a page longer than the pane
- **THEN** the page's last line is on the line above the bar
- **AND** when the reader then presses `gg`, the page's first line is the first line of the pane

### Requirement: Scrolling stops at the ends of the page
No scroll SHALL move the page past its first line or leave the pane showing less of the page than fits. A page shorter than the pane SHALL NOT scroll.

#### Scenario: k at the top
- **WHEN** the page is at its top and the reader presses `k`
- **THEN** the page does not move

#### Scenario: A short page
- **WHEN** the page is 4 lines long in a pane with 15 lines for the page and the reader presses `j`
- **THEN** the page does not move

### Requirement: } and { select the next and the previous block
`}` and `]p` SHALL select the next block shown on the page after the selected one, and `{` and `[p` the one shown before it. With no block selected, each of them SHALL select the block at the top of the pane. At the last block shown `}` SHALL leave the selection where it is, and so SHALL `{` at the first.

#### Scenario: First press selects the block at the top of the pane
- **WHEN** no block is selected, the page is scrolled so that the second block is at the top of the pane, and the reader presses `}`
- **THEN** the second block is selected

#### Scenario: Next and previous
- **WHEN** the first block is selected and the reader presses `}` and then `{`
- **THEN** the second block is selected after `}`, and the first again after `{`

#### Scenario: The last block
- **WHEN** the last block is selected and the reader presses `}`
- **THEN** the last block stays selected

### Requirement: A block selected by key is brought on screen
When `}`, `{`, `]p` or `[p` selects a block, stet SHALL scroll no further than it takes to show it: a block that starts above the pane comes to the pane's top, and a block that ends below the page's last line comes to end on that line. A block taller than the pane SHALL be shown from its top.

#### Scenario: A block partly above the pane
- **WHEN** the block at the top of the pane has its first two lines scrolled off and `}` selects it
- **THEN** the page scrolls up so that the block's first line is the first line of the pane

#### Scenario: A block below the pane
- **WHEN** `}` selects a block that ends below the page's last line on screen
- **THEN** the page scrolls down until the block's last line is the last line above the bar

### Requirement: The selected block has a bar in the left gutter
stet SHALL mark the selected block with `▌` in the first column of the page, on every line of the block that is on screen, in the style's accent colour. A block that is not selected SHALL have no such mark. On the first line of a selected head that has a fold mark, the mark stands in the bar's place.

#### Scenario: A block of three lines is selected
- **WHEN** a block that takes three lines of the pane is selected
- **THEN** each of those three lines has `▌` in the page's first column, in the accent colour
- **AND** the lines of the next block have none

### Requirement: A tap or click on a block selects it
A tap SHALL be a press and a release of the left mouse button on the same line of the pane or the next one, whatever their columns. A tap on a line of a block that is not selected SHALL select that block and SHALL NOT scroll the page. A tap left of the sixth column of the page on a head that has a fold mark is not such a tap: it selects nothing. The line counts across the whole width of the pane, the margins beside a page narrower than the pane included.

#### Scenario: A tap on a block
- **WHEN** no block is selected and the reader taps a line of the second block
- **THEN** the second block is selected and the bar shows no message

#### Scenario: A tap on another block
- **WHEN** the second block is selected and the reader taps a line of the third block
- **THEN** the third block is selected

#### Scenario: A tap in the margin of a wide pane
- **WHEN** the pane is 400 columns wide, the page is in the middle of it, and the reader taps column 399 on a line of a block
- **THEN** that block is selected

### Requirement: Mouse events that are not a tap select nothing
A release with no press before it, a press and a release more than one line apart (a drag), the other mouse buttons, and the mouse only moving SHALL NOT change the selection. A tap below the last block of the page SHALL do nothing.

#### Scenario: A drag
- **WHEN** the left button goes down on line 2 and comes up on line 6
- **THEN** no block is selected

#### Scenario: A release sent twice
- **WHEN** the reader taps a block and the terminal sends the release a second time
- **THEN** the block is selected once and nothing else happens

#### Scenario: A tap below the page
- **WHEN** the page ends on line 7 of the pane and the reader taps line 9
- **THEN** the selection does not change

### Requirement: Esc on the page clears the selection
On the page, `Esc` SHALL leave no block selected.

#### Scenario: Esc with a block selected
- **WHEN** a block is selected and the reader presses `Esc`
- **THEN** no block is selected and its `▌` is gone

### Requirement: The first key of a two-key binding waits for the second
The first key of `gg`, `ge`, `ZZ`, `]p`, `[p`, `zM`, `zR` and `za` SHALL do nothing but wait, and SHALL show in the bar while it waits. A second key that completes a binding SHALL do what the binding does. Any other second key SHALL drop the waiting key; a key held with Ctrl then does what it does on the page (`Ctrl-c` quits, `Ctrl-d` scrolls), and any other key does nothing. A mouse press, release or wheel notch SHALL drop the waiting key and still do what the mouse asked.

#### Scenario: gg
- **WHEN** the reader presses `g`
- **THEN** the page does not move and `g` shows in the bar, in the column left of the word `outline`
- **AND** when the reader presses `g` again, the page scrolls to its top and the `g` is gone from the bar

#### Scenario: Not a binding
- **WHEN** the reader presses `g` and then `j`
- **THEN** the page does not move
- **AND** the next `j` scrolls two lines

#### Scenario: A Ctrl key after the first key
- **WHEN** the reader presses `g` and then `Ctrl-d`
- **THEN** the page scrolls down half a page and no key is waiting

#### Scenario: A click after the first key
- **WHEN** the reader presses `g` and then taps a block
- **THEN** the block is selected and a following `g` waits again

### Requirement: Keys with no binding do nothing
On the page, a key that has no binding, a key pressed with Alt, and the release of a key SHALL do nothing.

#### Scenario: An unbound key
- **WHEN** the reader presses `x` on the page
- **THEN** the page, the selection and the bar stay as they were

### Requirement: / and ? open a search line in the bar
`/` SHALL open a search forward and `?` a search backward. While the search is typed, the bar SHALL show `/` or `?`, the text typed and the cursor `▏`, not dimmed, without the key hints, any message or the word `outline`. A line longer than the bar SHALL keep its end and the cursor in sight.

#### Scenario: A forward search being typed
- **WHEN** the reader presses `/` and types `Tufte`
- **THEN** the bar shows `/Tufte▏`

#### Scenario: A backward search being typed
- **WHEN** the reader presses `?` and types `Tufte`
- **THEN** the bar shows `?Tufte▏`

#### Scenario: A message is taken off
- **WHEN** the bar shows a message and the reader presses `/`
- **THEN** the message is gone, and it is not back when the search is left

### Requirement: While a search is typed, keys are its text
While a search is typed, a character key SHALL be added to its text, `q`, `n` and `j` included; `Tab` and keys held with Ctrl or Alt add nothing. `Backspace` SHALL remove the last character, and on an empty line SHALL close the search. `Esc` SHALL close the search and keep the selection. `Enter` SHALL run it. `Ctrl-c` SHALL quit. Mouse presses, releases and the wheel SHALL do nothing.

#### Scenario: q is text
- **WHEN** the reader presses `/` and then `q`
- **THEN** stet does not quit and the bar shows `/q▏`

#### Scenario: Backspace on an empty search
- **WHEN** the reader types `/x`, presses `Backspace`, and presses `Backspace` again
- **THEN** the first leaves the bar at `/▏` and the second closes the search

#### Scenario: Esc leaves the search
- **WHEN** a block is selected, the reader types `/x` and presses `Esc`
- **THEN** the search is closed, nothing is searched for, and the same block is selected

#### Scenario: A tap while a search is typed
- **WHEN** a search is being typed and the reader taps a block or the word's place in the bar
- **THEN** the selection and the folds do not change and the search is still being typed

### Requirement: A search finds plain text and selects the block it is in
`Enter` SHALL look for the typed text, as plain text, in each block's text. Case SHALL NOT count unless the text typed has a capital letter. The first match in the search's direction SHALL be selected and brought on screen. With a block selected the search starts at the block after it (before it, backward); with none it starts at the block at the top of the pane (the one before that, backward).

#### Scenario: Lower case matches any case
- **WHEN** the blocks read `Title`, `alpha one`, `Beta two`, `gamma three`, none is selected, and the reader types `/beta` and `Enter`
- **THEN** the block `Beta two` is selected and the bar shows no message

#### Scenario: A capital makes case count
- **WHEN** the same page is searched with `/Alpha` and `Enter`
- **THEN** no block matches, though `alpha one` is there

#### Scenario: The match is off screen
- **WHEN** the reader searches for text in a block below the pane
- **THEN** the page scrolls until that block's last line is the last line above the bar

### Requirement: A search goes round the ends of the page and says so
A search that reaches the end of the page SHALL go on from the other end. When the match was found that way, the bar SHALL show `search wrapped`. When no block has the text, the bar SHALL show `not found: ` followed by the text, and the selection SHALL stay as it was.

#### Scenario: The only match is the selected block
- **WHEN** `Beta two` is selected as the one block with `beta` and the reader presses `n`
- **THEN** `Beta two` is still selected and the bar shows `search wrapped`

#### Scenario: Nothing found
- **WHEN** the reader searches for `/Alpha` on a page with no `Alpha`
- **THEN** the bar shows `not found: Alpha` and the selected block does not change

### Requirement: n and N repeat the last search
`n` SHALL search again for the last text in the last search's direction, and `N` against it. Before any search, each SHALL show `no search yet: / or ?`. `Enter` on an empty search line SHALL search for the last text in the direction of the key that opened the line, and that direction becomes the last; with no last text it SHALL do nothing.

#### Scenario: n and N after a forward search
- **WHEN** the reader has searched `/a` and the fourth block is selected, with matches in the second, third and fourth
- **THEN** `N` selects the third block, and `n` after it the fourth

#### Scenario: n before any search
- **WHEN** no search has been run and the reader presses `n`
- **THEN** the bar shows `no search yet: / or ?`

#### Scenario: An empty search turns the last one round
- **WHEN** the last search was `/a` and the reader presses `?` and `Enter`
- **THEN** stet searches for `a` backward
- **AND** `n` after it goes backward too

#### Scenario: An empty first search
- **WHEN** no search has been run and the reader presses `/` and `Enter`
- **THEN** nothing is selected and the bar shows no message

### Requirement: A paste goes into a search as one line, and does nothing on the page
Text pasted while a search is typed SHALL be added to its line with each run of newlines and tabs made one space and the other control characters, U+0000 to U+001F, U+007F and U+0080 to U+009F, left out; its newlines SHALL NOT run the search. Text pasted on the page SHALL do nothing: none of it is taken as keys.

#### Scenario: A paste into a search
- **WHEN** the reader presses `/` and pastes `Beta`, a newline, `two` and a newline
- **THEN** the search line reads `Beta two ` and the search has not run

#### Scenario: A paste with a C1 control into a search
- **WHEN** the reader presses `/` and pastes `Be`, U+009B, `ta`
- **THEN** the search line reads `Beta`

#### Scenario: A paste on the page
- **WHEN** no line is being typed and the text `y`, newline, `j}a why`, newline, `q` is pasted
- **THEN** stet does not quit, scroll, select, or send anything, and the bar shows no message

### Requirement: q, ZZ and Ctrl-c quit
On the page, `q`, `ZZ` and `Ctrl-c` SHALL end stet. While a search or a note is typed only `Ctrl-c` SHALL. On the way out stet SHALL leave the alternate screen, stop capturing the mouse and bracketed pastes, and show the cursor.

#### Scenario: q on the page
- **WHEN** the reader presses `q` on the page
- **THEN** stet ends and the terminal shows what it showed before stet

#### Scenario: Ctrl-c while typing
- **WHEN** a search is being typed and the reader presses `Ctrl-c`
- **THEN** stet ends

### Requirement: The bar on the last line shows the key hints
The last line of the pane SHALL be the bar, and the page SHALL have the lines above it; on the phone the bar is a row of buttons (see the touch spec). With nothing else to show, the bar SHALL show, dimmed, the hints `}{ select  ⏎ quote  a note  zM outline  / search  p pdf  q quit`. Where they do not all fit, it SHALL show only those that fit whole, from the first, and none cut short.

#### Scenario: A wide pane
- **WHEN** the pane is 72 columns wide or wider and the bar has nothing else to show
- **THEN** the bar starts with `}{ select  ⏎ quote  a note  zM outline  / search  p pdf  q quit`

#### Scenario: A phone's pane
- **WHEN** the pane is 44 columns wide on the phone and the bar has nothing else to show
- **THEN** the bar shows no hints, only the six buttons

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

### Requirement: The reading place and the selection outlive a new layout
When the page is laid out again, after the file changed or the pane or its cells changed size, the block at the top of the pane SHALL stay there with the same fraction of it scrolled past, as far as the ends of the page allow, and the selected block SHALL stay selected. Each is found by the block's id; where that block is gone, the block now in its place in the order takes over, and with no blocks left nothing is selected.

#### Scenario: A block is added above the reading place
- **WHEN** the pane's top is 30% of the way down block `b` and the file gains a new block above it
- **THEN** the pane's top is still 30% of the way down block `b`

#### Scenario: The selected block moves down
- **WHEN** the second block is selected and a new block is put before the first
- **THEN** the same block, now the third, is selected

#### Scenario: The selected block is deleted
- **WHEN** the third of four blocks is selected and the file is saved with only its first two blocks
- **THEN** the second block, now the last, is selected

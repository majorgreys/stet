## MODIFIED Requirements

### Requirement: The word outline in the bar folds and opens the page
The word `outline` at the end of the bar SHALL be dimmed, and in the style's accent colour from a `zM` that folded the page until `zR`. On the phone the word is the `outline` button, typeset in the accent colour while lit, and a tap on it does the same (see the touch spec). On the Mac a click or tap in the last nine columns of the bar SHALL do what `zM` does when the word is not lit and what `zR` does when it is. Taps elsewhere on the bar do nothing.

#### Scenario: Two taps on outline
- **WHEN** every section is open and the reader taps `outline`
- **THEN** every section is folded, the word is lit and the bar says `outline: zR opens all`
- **AND** a second tap opens every section, dims the word and clears the message

#### Scenario: A tap left of the word
- **WHEN** the reader taps the bar ten columns from its right end
- **THEN** nothing is folded and nothing is selected

#### Scenario: The word stays lit while single sections are opened
- **WHEN** the page is folded by `zM` and the reader opens one section with `Tab`
- **THEN** the word `outline` stays lit, and a tap on it opens every section

#### Scenario: A page with nothing to fold
- **WHEN** the reader taps `outline` on a document with no head that has a block under it
- **THEN** the bar says `no sections to fold` and the word is not lit

#### Scenario: The button on the phone
- **WHEN** the page is shown on the phone, every section is open and the reader taps the `outline` button
- **THEN** every section is folded and the button is in the accent colour

### Requirement: A tap in the word's place does nothing while the word is not drawn
On the Mac a tap in the place of the word `outline` MUST do nothing while the word is not drawn: while a message has the whole bar, in a pane narrower than seven columns, and while a note or a search is being typed.

#### Scenario: A long message on a phone's bar
- **WHEN** stet says a message longer than the pane is wide on the phone
- **THEN** the message is over the page and the `outline` button is still in the bar, and a tap on it folds the page

#### Scenario: A long message on a narrow bar
- **WHEN** the pane is 44 columns wide on the Mac and the bar shows a message longer than 35 columns, which has the whole bar
- **THEN** a tap on the bar's right end folds nothing

#### Scenario: A message that leaves room
- **WHEN** the pane is 44 columns wide on the Mac and the bar says `outline: zR opens all`
- **THEN** the word `outline` is shown at the right end and a tap on it opens every section

#### Scenario: A search being typed
- **WHEN** the reader has pressed `/` and taps where the word would be
- **THEN** nothing is folded and the search is still being typed

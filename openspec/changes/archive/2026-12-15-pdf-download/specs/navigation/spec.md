## MODIFIED Requirements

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

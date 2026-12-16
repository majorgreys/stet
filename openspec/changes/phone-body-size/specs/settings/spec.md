## MODIFIED Requirements

### Requirement: Nothing needs to be set
stet SHALL run with no `STET_*` variable set and no config file. The defaults are: the `house` style, the light page, a body size of 18 px on the Mac and 26 px on the phone, normal spacing, text that is not justified, an outline of 0.3 px, an image budget of 9000000 bytes for one image and 67108864 bytes for all, no agent pane, and no log, recording or frame file.

#### Scenario: No variables and no config file
- **WHEN** stet is run on a file with no `STET_*` variable set and no `config.toml`
- **THEN** the page is typeset in the `house` style, light, at 18 px, not compact, not justified, with a 0.3 px outline
- **AND** the budgets are 9000000 and 67108864 bytes
- **AND** no log, recording or frame file is written

#### Scenario: No variables, on the phone
- **WHEN** stet is run with no `STET_*` variable set in a pane the iOS app shows
- **THEN** the page is typeset at 26 px, and the other defaults are the Mac's

### Requirement: STET_SIZE sets the body size in px
stet SHALL take `STET_SIZE` as the body size in px, on the Mac and on the phone alike, a number that may have a fraction and spaces around it. Without it the body size is the device's default: 18 on the Mac, 26 on the phone. A value that is not a finite number keeps the device's default, with no message. An empty value, or one of spaces only, is 0.

#### Scenario: A size
- **WHEN** stet is run with `STET_SIZE=20`
- **THEN** the body size is 20 px, on the Mac and on the phone

#### Scenario: Not a number
- **WHEN** stet is run with `STET_SIZE=big`
- **THEN** the body size is 18 px on the Mac and 26 px on the phone, and nothing is said

#### Scenario: An empty value
- **WHEN** stet is run with `STET_SIZE` set to the empty string
- **THEN** the body size is 0 px, not the default

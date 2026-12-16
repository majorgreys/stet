## MODIFIED Requirements

### Requirement: Nothing needs to be set
stet SHALL run with no `STET_*` variable set and no config file. The defaults are: the `house` style, the light page, a body size of 18 px, normal spacing, text that is not justified, an outline of 0.3 px, an image budget of 16000000 bytes for one image and 125829120 bytes for all, no agent pane, and no log, recording or frame file.

#### Scenario: No variables and no config file
- **WHEN** stet is run on a file with no `STET_*` variable set and no `config.toml`
- **THEN** the page is typeset in the `house` style, light, at 18 px, not compact, not justified, with a 0.3 px outline
- **AND** the budgets are 16000000 and 125829120 bytes
- **AND** no log, recording or frame file is written

### Requirement: STET_BUDGET_ONE and STET_BUDGET_ALL set the image budgets in bytes
stet SHALL take `STET_BUDGET_ONE` as the most decoded bytes of one image sent to the terminal (default 16000000) and `STET_BUDGET_ALL` as the most decoded bytes of all the images kept in the terminal at once (default 125829120). Each is a whole number of bytes above 0, read once at startup, and may have spaces around it. Each is read on its own. An empty value is the same as none.

#### Scenario: Both are set
- **WHEN** stet is run with `STET_BUDGET_ONE=2000000` and `STET_BUDGET_ALL=16777216`
- **THEN** the budget for one image is 2000000 bytes and the budget for all is 16777216 bytes
- **AND** nothing is said

#### Scenario: One is set
- **WHEN** stet is run with `STET_BUDGET_ALL=5000000` and no `STET_BUDGET_ONE`
- **THEN** the budget for all is 5000000 bytes and the budget for one image is 16000000 bytes

#### Scenario: An empty value
- **WHEN** `STET_BUDGET_ONE` is set to the empty string or to spaces
- **THEN** the budget for one image is 16000000 bytes and nothing is said

### Requirement: A budget that is not bytes keeps its default and is said in the bar
stet SHALL keep the default for a budget whose value is not a whole number above 0 (`0`, `-1`, `1.5`, `1e6`, `16M`, a number too large to hold), and say so in the bar at startup as `NAME=VALUE is not bytes: using DEFAULT`. When both are bad the two messages are joined with `; `. The other budget is not affected. When the style chosen at startup has a message too (an unknown or broken style, an ignored `house.typ` or `tufte.typ`), that message takes the bar and the budget's is in the log only.

#### Scenario: Both are bad
- **WHEN** stet is run with `STET_BUDGET_ONE=0` and `STET_BUDGET_ALL=16M`
- **THEN** both budgets keep their defaults
- **AND** the bar says `STET_BUDGET_ONE=0 is not bytes: using 16000000; STET_BUDGET_ALL=16M is not bytes: using 125829120`

#### Scenario: One is bad
- **WHEN** stet is run with `STET_BUDGET_ONE=1.5` and `STET_BUDGET_ALL=5000000`
- **THEN** the budget for one image is 16000000 bytes and the budget for all is 5000000 bytes
- **AND** the bar has one message, for `STET_BUDGET_ONE`

#### Scenario: A bad budget and an unknown style
- **WHEN** stet is run with `STET_BUDGET_ONE=0`, `--style nope` and `STET_LOG` set, and there is no style `nope`
- **THEN** the bar says `no style nope: using house`
- **AND** the log has the line `status STET_BUDGET_ONE=0 is not bytes: using 16000000`

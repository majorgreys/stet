## MODIFIED Requirements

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

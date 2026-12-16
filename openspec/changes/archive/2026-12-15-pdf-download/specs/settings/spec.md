## ADDED Requirements

### Requirement: STET_PAPER chooses the paper of the Mac's PDF
`STET_PAPER=letter` or `STET_PAPER=a4` SHALL set the paper of a PDF made for the Mac. Unset, or with any other value, the paper SHALL be Letter where the locale's country is `US`, `CA` or `MX`, and A4 elsewhere. It SHALL NOT change a PDF made for the phone.

#### Scenario: A4 asked for
- **WHEN** `STET_PAPER=a4` and the locale is `en_US.UTF-8`
- **THEN** the Mac's PDF has A4 pages

#### Scenario: Unset
- **WHEN** `STET_PAPER` is unset and `LANG=en_GB.UTF-8`
- **THEN** the Mac's PDF has A4 pages

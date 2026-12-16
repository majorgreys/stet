# pdf Specification

## Purpose

TBD - created by archiving change pdf-download. Update Purpose after archive.

## Requirements

### Requirement: p makes a PDF of the document and opens it on the reader's device
On the page, `p` SHALL make a PDF of the whole document in the active style and open it, with `rex open`, on the device that shows the pane. The file SHALL be named after the document, with `.pdf` in place of its extension. Folded sections SHALL be open in the PDF. Text in the PDF SHALL be text, and diagrams and charts vector.

#### Scenario: On the Mac
- **WHEN** `plan.md` is shown on the Mac and the reader presses `p`
- **THEN** stet says `making pdf…`, then `plan.pdf` opens on the Mac and stet says `pdf opened`

#### Scenario: Folded sections
- **WHEN** every section is folded and the reader presses `p`
- **THEN** the PDF has every section's text

#### Scenario: Searching the PDF
- **WHEN** the PDF of a document with the word `margin` in a paragraph is opened
- **THEN** a search for `margin` in the PDF's viewer finds it

### Requirement: On the Mac the PDF is a print layout
A PDF made for the Mac SHALL have paper pages, US Letter or A4, with margins of an inch, dark text on white whatever the pane's mode, diagrams drawn on white, and each page's number at its foot. A heading SHALL NOT be the last thing on a page while something follows it.

#### Scenario: A dark pane
- **WHEN** the pane is in dark mode on the Mac and the reader presses `p`
- **THEN** the PDF's pages are white with dark text

#### Scenario: A long document
- **WHEN** the document fills more than one page
- **THEN** each page is the paper's size and has its number at the foot

### Requirement: On the phone the PDF is the page as stet shows it
A PDF made for the phone SHALL have pages as wide and as tall as the phone's pane, the text in a column as wide as the pane's page and at the size the pane shows it, and the pane's light or dark mode. It SHALL have no page numbers.

#### Scenario: The phone
- **WHEN** the pane is 44 columns by 36 lines on the phone, in dark mode, and the reader taps `pdf`
- **THEN** the PDF's pages are 550 px wide, dark, with body text of 26 px in a column of 525 px

### Requirement: The pane stays in use while a PDF is made
Making a PDF SHALL NOT hold up scrolling, selecting or typing. A second `p` while one is being made SHALL start nothing and say `making pdf…`.

#### Scenario: Scrolling meanwhile
- **WHEN** a PDF is being made and the reader presses `j`
- **THEN** the page scrolls at once

### Requirement: A PDF that cannot be made or opened is said in the bar
When the PDF cannot be typeset, written or opened, stet SHALL say `pdf: ` and the reason, and the pane SHALL go on as before.

#### Scenario: rex refuses
- **WHEN** `rex open` exits with an error
- **THEN** the bar shows `pdf: ` and what `rex` complained of

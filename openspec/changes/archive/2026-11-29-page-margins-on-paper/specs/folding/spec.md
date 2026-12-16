## MODIFIED Requirements

### Requirement: A folded head carries the marks of the blocks it hides
The head of a folded section SHALL show, beside its own, the amber changed mark when any block it hides changed, and the blue noted mark when any block it hides has a review entry. The amber mark is down every line of the head; the blue mark is on its first line. When the section is opened, the marks are on the blocks themselves again. On the phone no head carries these marks, as no block does; its fold mark is still drawn, on the paper.

#### Scenario: An edit inside a folded section
- **WHEN** the page is folded and the file is saved with one word changed in a paragraph under the heading "One"
- **THEN** "One" has the amber mark in the right margin on each of its lines, and the page stays folded

#### Scenario: A note inside a folded section
- **WHEN** a paragraph with a note is hidden by folding its heading
- **THEN** the heading has the blue mark on its first line
- **AND** after `zR` the paragraph has the blue mark and the heading has none

#### Scenario: A changed endnote
- **WHEN** an endnote changed and the page is folded
- **THEN** the "Notes" line has the amber mark and the last heading does not

#### Scenario: A folded section on the phone
- **WHEN** the phone shows the page folded, and a paragraph under the heading "One" changed and another has a note
- **THEN** "One" has `▸` in the left margin and no amber or blue mark
- **AND** a tap on its `▸` opens the section

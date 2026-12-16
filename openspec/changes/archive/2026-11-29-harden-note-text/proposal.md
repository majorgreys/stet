# Proposal

## Why

A note is sent to the agent's pane as typed input (`rex send`, then `rex send-key enter`), not inside a bracketed paste, so any control character in it reaches the agent's program as a key would. stet cleans the document's text before sending it, but not the note the reader typed or pasted: a paste keeps the C1 controls U+0080 to U+009F (U+009B is CSI in one character), and a tab in a heading or a file's name stays a tab in the note's tag, where the agent's prompt takes it as the Tab key. The clipboard can hold text copied from anywhere, and ARCHITECTURE.md already claims that everything sent is cleaned; the first specs, written from the code, recorded that it is not.

## What Changes

- A paste into the note prompt or the search line leaves out the C1 controls U+0080 to U+009F, as it already leaves out U+0000 to U+001F and U+007F.
- The note's text is cleaned like the document's text before it is sent, so no control character can reach the agent's pane by any path.
- The tag of a quote or a note has its white space made single spaces: a tab, or a run of spaces, in a heading or a file's name is one space.
- ARCHITECTURE.md's sentence on control characters becomes true as written.

Out of scope: what a paste does in the search line beyond the shared paste rule (the search stays inside stet); the quote's own text, which is already cleaned and sent inside a bracketed paste, where tabs and newlines are meant to stay.

Also out of scope: characters that are not controls but can mislead: the line and paragraph separators U+2028 and U+2029, the bidi and zero-width characters, the tag characters. None is a key to a terminal program, so none can submit the prompt or end a paste. Text made to look like a tag or a note (`]`, `"`) inside a heading or a block is out of scope too.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `review`: a paste into the prompt leaves out U+0080 to U+009F; the note's text is cleaned before it is sent (this replaces the requirement that it is sent as it stands); the tag has single spaces.
- `navigation`: a paste into a search leaves out U+0080 to U+009F, by the same rule.

## Impact

- `src/input.rs` (`pasted`), `src/review.rs` (the note's text and `tag`), and their tests.
- ARCHITECTURE.md (the control characters paragraph).
- No change to the review file's fields, the messages' shape, or any key; an entry's `text` is now the cleaned note.

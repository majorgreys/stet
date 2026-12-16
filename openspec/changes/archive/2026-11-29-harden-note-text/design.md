# Design

## Context

See proposal.md, Why. Today:

- `input::pasted` makes a paste one line for the prompt and the search: runs of `\r`, `\n` and `\t` become one space, and U+0000 to U+001F and U+007F are dropped. U+0080 to U+009F pass.
- `review::clean` drops U+0000 to U+0008, U+000B to U+001F, U+007F and U+0080 to U+009F, keeping tab and newline. It is applied to the block's text, the heading and the file's name, not to the note's text.
- A note goes out as `TAG KIND on "EXCERPT": TEXT` by `rex send`, then `rex send-key enter`. Only `\n` is replaced in that line. The excerpt is already one line with single spaces (`one_line`).
- A quote goes inside `ESC[200~` … `ESC[201~`, where tabs and newlines are meant to stay.

## Goals / Non-Goals

**Goals:** no control character, C0 or C1, and no tab, in the line a note sends; a paste never puts a C1 control into the prompt or the search.

**Non-Goals:** changing what a quote's paste holds; changing the review file's fields (an entry's `text` is the note as sent); the characters that are not controls (see proposal.md, out of scope).

## Decisions

1. **Clean at both ends.** `pasted` drops U+0080 to U+009F too, so the prompt never shows one. And the note's text goes through `clean` before it is sent, so no path into the prompt (a future key, a restored draft) can carry one out. Dropping only at the paste would leave the send trusting its input; dropping only at the send would leave invisible characters in the prompt that the reader cannot see or remove. The note is cleaned first, then the white space at its ends is taken off, then tested for empty; a note that is empty after that is not saved and not sent.
2. **The note line has no tab.** After cleaning, the note's whole line has `\n` and `\t` replaced by a space, as `\n` is today. Typed text cannot hold a tab (Tab changes the kind), a paste's tabs are already spaces, and the excerpt is one line; this closes the last path, the tag.
3. **The tag's white space is single spaces, for quotes and notes alike.** `tag` collapses each run of white space in the heading and the name into one space. One rule for both kinds is simpler than a note-only rule, and a heading's tab or double space was never meant to reach the agent; inside a quote's paste the change is invisible. White space is what `is_space` takes for it, as in the excerpt; white space at the ends is dropped. A newline in a file's name is now a space, not nothing; the `replace` that deleted it goes. The test for the block being the heading itself compares the two as they are now, before the collapse.
4. **The review file keeps the note as sent.** The entry's `text` is the note as sent. Its `heading` and `excerpt` stay the document's own text, as they are today; JSON escapes their C0 controls.

## Risks / Trade-offs

- [A reader's note loses a character they meant to paste, such as U+0085 (NEL)] → These are controls, not text; the paste rule already drops their C0 cousins.
- [A heading with deliberate double spaces is quoted with one] → The tag is a label for the agent; the quoted block itself keeps its spacing.
- [A no-break space in a heading is an ordinary space in the tag] → As in the excerpt already.
- [A file named with a newline was tagged with the newline gone, and is now tagged with a space] → One rule for all white space; such names are rare.

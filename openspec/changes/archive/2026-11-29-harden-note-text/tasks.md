# Tasks

## 1. A paste leaves out the C1 controls

- [x] 1.1 In `src/input.rs`, `pasted` drops U+0080 to U+009F as well as U+0000 to U+001F and U+007F; its comment says this is a deliberate difference from the TypeScript, as `clean`'s comment does. Add to the test `pasted_text_is_one_line` (or a new test beside it): `pasted("a\u{9b}201~b")` is `"a201~b"`, and `pasted("x\u{85}\u{9d}y")` is `"xy"`. In `src/app/keys.rs`, beside `a_paste_into_the_prompt_is_one_line`: a paste of `a\u{9b}201~b` into the prompt leaves `a201~b`, and a paste of `Be\u{9b}ta` into a search leaves `Beta`. `cargo test --release --lib input` and `cargo test --release --lib paste` pass. Commit.

## 2. A note reaches the agent cleaned

- [x] 2.1 In `src/review.rs`, the note's text goes through `clean` first, then the white space at its ends is taken off, then it is tested for empty, all before the entry is saved; the note's whole line has `\n` and `\t` made spaces before `rex send`; the review file's entry keeps the cleaned text. Test in `src/review.rs` (beside `note_is_one_line`): a note whose text is `why\u{9b}?` is sent as `…: why?`, and its entry's `text` is `why?`; a note whose text is `\u{9b} why\u{9b}? ` is sent ending `: why?` and saved with `text` `why?`; `submit` with the text `\u{9b}` returns `""`, makes no `rex` call and writes no file; `cargo test --release --lib review` passes. Commit.
- [x] 2.2 `tag` makes each run of white space (`is_space`) in the heading and the file's name one space and drops it at the ends, for quotes and notes; the `replace` that deleted a name's newlines goes; the heading is compared with the block's text before the collapse. Tests, with the row of heading `a\tb` and text `x`: the comment `why?` is sent as `[review plan.md § a b] comment on "x": why?`; its quote is `\x1b[200~[review plan.md § a b]\n> x\n\n\x1b[201~`. A quote of the row whose heading and text are both `a\tb` is `\x1b[200~[review plan.md]\n> a\tb\n\n\x1b[201~`. A `Review` of `my\tplan.md` tags `[review my plan.md § Plan]`; of `a\nb.md`, `[review a b.md § Plan]`. `cargo test --release --lib review` passes. Commit.
- [x] 2.3 ARCHITECTURE.md's paragraph that starts "**Control characters**", under Review, says what stet now does: the block's text, the heading, the file's name and the note are cleaned of C0 (but newline and tab) and C1 controls, a paste leaves them out too, a note's line has no newline or tab, and the tag's white space is single spaces. Commit with 2.2 or on its own.

## 3. Check

- [x] 3.1 `cargo test --release` passes in full, and `openspec validate harden-note-text --strict` passes.

## Workflow follow-up

- `openspec archive harden-note-text -y` once the tasks are done and committed, then commit the archive.

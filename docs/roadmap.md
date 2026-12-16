# stet roadmap

Where stet is going, and what is waiting to be picked up.

- What stet does today is in [openspec/specs](../openspec/specs/), one spec per capability.
- Work that is proposed or under way is in [openspec/changes](../openspec/changes/); finished changes are in its archive.
- This file is the direction and the backlog. An item here is a line and its reason. When it is picked up it becomes a change, and the line becomes a link.

This is the list of what is intended, not a promise of dates. To ask for something or report a fault, open an issue.

## Where stet is

stet 0.1.0 (16 December 2026) is the first public version. It reads and reviews a markdown file in a Rex pane, on the Mac and on the phone: the page typeset, folding by its layers, quotes and notes to the agent, changed blocks marked, styles a user or an agent can write, and a PDF to take away. [ADR 0001](adr/0001-a-page-is-rows-of-images.md) says why it is built as it is.

## The aims, in order

1. **Prove the phone away from home Wi-Fi.** Reading and answering an agent from the phone is what nothing else does, and it rests on one Wi-Fi run.
2. **Review at the level of words.** Which words the agent changed, selecting words, and the mark stet is named for: a key that rejects a change.
3. **Keep the reader's place** between opens.

## Under way

- **The phone over a slow link** ([measure-phone-remote](../openspec/changes/measure-phone-remote/proposal.md)). Reading on the phone over Wi-Fi is measured ([verify/phone/RESULTS.md](../verify/phone/RESULTS.md)): most keys show within a quarter of a second, and the two that send several images at once within half a second. Cellular and a throttled link are not measured yet, and the targets come after them.
- **One piece height on every device** ([one-piece-height](../openspec/changes/one-piece-height/proposal.md)). Today a change of the pane's height on the Mac can typeset the whole document again. Pieces get one height, taken from the image budget alone, and each frame is drawn as one synchronized update.

## Next

**Faster on the phone.** What the measurements point at ([verify/RESULTS.md](../verify/RESULTS.md), [probe/RESULTS.md](../probe/RESULTS.md)):

- Make and send the next image ahead of the scroll, off the UI thread. Today a new image is decoded, compressed and sent inside the frame that first draws it, so a scroll waits on it.
- Scan fonts off the UI thread. A large fonts folder stalls input when a style changes.
- A failed page is tried again. Today its error image is cached under the row's own key, so a one-off failure stays until the block changes.
- Prune the image cache on disk. Nothing removes the images of old styles, widths and versions.
- A redraw key (`Ctrl-l`): delete every image and send again those near the screen, for when the terminal has dropped one.

**Proofreaders' marks.** stet's marks (the selection, a changed block, a note, a question, a request to revise) redrawn after the marks a proofreader makes: the place marked in the text, the instruction in the margin.

- Which words the agent changed, not only which block.
- The stet mark itself, "let it stand": a key that rejects an agent's change and tells the agent to put back what was there.
- A question marked as a proofreader's query.
- Colour by who made the mark: the agent's changes in one, the reader's notes in another.
- On a wide pane, a note's opening words beside its block.
- Selecting words. The terminal cannot, since to it the page is images; stet can, because it typesets and knows where each word is. This comes first, as the marks need it.
- Reading notes back: the selected block's notes in an overlay, and a list of every note that jumps to its block.

**The reading place.**

- Remember the place, the folds and the selection per file, across runs. Every `stet open` starts at the top today.
- Jump back: a list of places, pushed before `gg`, `G`, a search or a jump from the outline, on `Ctrl-o` and `Ctrl-i`, and a back button on the phone.
- Search counts (`3 of 17`).
- Where the reader is: the section and a percentage.
- Hide the phone's bar, with a clear way back to it.
- Progress while a long document typesets.

**Easier to read on the phone.**

- The gaps between paragraphs are about a line high, so a screen holds little text.
- Inline code is set on a tinted box, which breaks up a line dense with paths and wraps them mid-path.
- Code blocks wrap at the body's size; they may want a smaller one.

## Later

**Writing with an agent.** The skill tells an agent to write a document from the top down: title, abstract, headings, then bodies. Still to do: the rest of the composition guide, checks of a draft against it, and two faults seen in use (an agent filling every section at once, and writing its guesses about a tool as fact).

## Maybe

Each of these waits for someone to want it.

- Org files.
- `e`: open the file in `$EDITOR` in the pane.
- Images from the web, fetched and cached, where there is an error row today.
- A `:` command line.
- A dark page when the terminal is dark, and the terminal's title set to the document. Both need support in Rex that has not been checked.
- Sharper text on the phone, if Typst's rasteriser gains hinting or another does better.
- No vendored crate. stet uses a small part of ratatui-image and carries four patches to it, all for things stet must control (an image's id, the cell size, the placement's columns and rows, zlib). Write that part in stet, about 250 lines, or offer the patches upstream.
- The phone checks in the iOS Simulator, so they run with nobody at the phone. This needs a Simulator build of Rex ([the evidence's open item](adr/0001-evidence.md)).

Small faults in styles, known and not yet fixed:

- After two saves of a style that takes over 2 s to try, a fixed save fails at once with `took too long`.
- A file a style imports from outside the styles folder is not watched.
- On a case-insensitive disk, `--style House` loads a user's `house.typ`, which should be ignored.
- The skill names `~/.config/stet/config.toml` even when `XDG_CONFIG_HOME` is set.
- The `house.typ is ignored` note is repeated on every save.

## Not planned

- **A text-only view.** The typeset page is the point of stet, and it works on the phone.
- **Terminals other than Rex.** The pages need Rex's images, and the review needs Rex's panes. [ADR 0001](adr/0001-a-page-is-rows-of-images.md) has the reasons.

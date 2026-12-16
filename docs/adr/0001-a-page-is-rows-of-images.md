# ADR 0001: A page is rows of images, one row a block

- **Status:** accepted (2026-12-16)
- **Date:** 2026-12-15
- **Evidence:** [0001-evidence.md](0001-evidence.md)

## Context

stet shows a markdown file an agent wrote, typeset, in a Rex pane on the Mac or the phone, and sends what the reader says about it back to the agent. The page is made in an unusual way: a list of blocks, each typeset on its own and shown as images the terminal places. That shape was set before this stet was built and has held since. [ARCHITECTURE.md](../../ARCHITECTURE.md) says how it works today; this says why, and what each choice was weighed against.

Other terminal readers take the other road. `tdf` and `bookokrat` show a PDF's pages, each page one picture scaled to the pane.

## Decision

### 1. A page is blocks, and each block is a row of its own

The markdown becomes a list of blocks (a paragraph, a list, a table, a code block, a figure, a heading), and each block is typeset as a page of its own, as wide as the pane's page and as tall as the block. The reader's page is those rows one under the other.

- **A block is what the reader acts on.** The selection is a block, a quote sent to the agent is a block, a note is on a block. With a row a block, a tap or a click is arithmetic over the rows' heights, and the quote is the block's source, word for word.
- **A block is what an agent changes.** When the file changes, only the blocks that changed are typeset again, and the reader sees which they are.
- **A block is what a fold hides.** A folded section is rows of no height. Folding typesets nothing.
- **A page break means nothing in a pane that scrolls.** The pane has no paper.

*Weighed against it: whole pages, as a PDF viewer shows them.* One compile of the whole document gives Typst's own page breaks, counters, footnotes and floats for free, and it is what `tdf` and `bookokrat` do. But every edit sets the whole document again, a selection has to be found inside a picture, and a fold moves every break after it. stet now makes a PDF as well (`p`), for paper and for sharing, and there the whole document is one compile; that is the use whole pages are right for.

*What it costs.* Rows are separate pages, so Typst's counters and footnotes do not cross them: stet numbers the rows itself and gathers the notes at the end. A block taller than one image may be is cut into pieces.

### 2. A row has two names: an id and a key

- **The id** is a hash of the block as written. The selection, the reading place, the marks, the folds and the entries of the review file go by it. They survive a resize, a change of style and a move from the Mac to the phone, since none of those changes what was written.
- **The key** is a hash of the block and of everything that decides how it looks: the page's width and scale, the type settings, the style's files and fonts, the row's number, and stet's own typesetting version. The image files on disk and the images the terminal holds go by it.

Because the key holds everything the image depends on, the cache on disk is never invalidated: a row whose key is known has its images, and a row whose anything changed has a new key. An unchanged block keeps its images through an edit elsewhere in the file.

*Weighed against it: one name.* By content alone, a resize would show stale images or need the cache cleared. By look alone, the selection and every note would be lost at each resize.

### 3. Images, not the terminal's own text

The stet before this one, written in TypeScript and never public, had a text view beside the typeset one. This stet has none. A terminal's text is one face in one size on a grid. A plan or a report an agent writes has headings, tables, figures, diagrams, code and footnotes, and it is read at length; type set in proportion, with a measure and margins chosen for reading, is the point of stet. As images the page is also the same on the Mac and on the phone, at each one's own size.

*What it costs.* The terminal cannot select or search the words of a picture, so stet does both itself, a block at a time. Images are large: a new screen on the phone is about 1 MB as sent ([verify/phone/RESULTS.md](../../verify/phone/RESULTS.md)).

### 4. Each image is sent once, and placed with placeholder cells

An image is sent to the terminal once, under an id. From then on stet writes placeholder cells, ordinary text that says "this part of that image here", so a scroll moves text only. [The evidence](0001-evidence.md) has what that was worth against sending images again on each scroll: 2.99 MB written for the same scroll instead of 7.09 MB, 9 uploads instead of 31.

Two budgets follow from what Rex holds, measured in [the evidence](0001-evidence.md) (B1 and B2) and [probe/RESULTS.md](../../probe/RESULTS.md):

- one image is at most 9,000,000 decoded bytes (Rex's own cap is 128 MiB; an earlier Rex dropped large images in silence), so a tall block is cut into pieces;
- the images alive in a pane stay under 64 MiB, half of the 128 MiB at which Rex drops the oldest, on the Mac and the iPhone alike. stet deletes those furthest from the screen first.

*Weighed against it: placing images directly at cells, sent again as they scroll into view.* It is what most terminals with kitty graphics support, and it needs nothing of the terminal but the base protocol. Its cost is the table in the evidence, and it is paid again on every scroll over a link to a phone.

### 5. Typst, compiled in

- **It is a Rust library.** The typesetter runs on a thread inside stet and stays warm. There is no second program to install, start or talk to; the TypeScript stet's render daemon was one.
- **A style is a file.** How each kind of row is drawn is a Typst function in a style file. A reader, or an agent asked for another look, writes a style without building stet.
- **It is fast enough to set a block as it changes,** and its layout is exact about what it drew, which the PDF and later work on selecting words depend on.

Typst's version is pinned, since the cache trusts that the same source gives the same picture.

*Weighed against it:* LaTeX or a browser engine would each be a large separate install and a process to manage; drawing the text with a font library alone would mean writing a typesetter for tables, code and figures.

*What it costs.* The binary is about 52 MB, most of it Typst and the fonts it and stet carry.

### 6. Only Rex

stet depends on Rex twice over. Placeholder cells need a terminal that draws them, on the Mac and on the phone. And the review path is Rex's: `rex send` puts a quote into the agent's pane, `stet open` makes its pane beside the agent's, and Rex says which device is showing the pane. One program that reads and answers an agent on the Mac and from a phone needs both.

*Weighed against it: any terminal with kitty graphics.* The pages would show in some. The review would not work in any, and the phone would have no reader at all. stet is for people who use Rex; the README says so first.

## Consequences

- **Better:** an edit sets only what changed; the selection and the notes outlive every change of size, style and device; a scroll sends no image twice; one binary with nothing to install beside it.
- **Lost:** Typst's own page breaks, counters and footnotes on the screen (the PDF has them); the terminal's own selection and search; any terminal but Rex.
- **New constraints:** whatever changes a row's picture must be in its key, and the typesetting version is raised when stet's own typesetting changes. Images stay within the two budgets. A style draws one row at a time and cannot know what is on the rows around it.
- **Measured since:** on the iPhone over Wi-Fi a key shows within a quarter of a second, bar the two that send several images at once (a jump to the end and an unfold, 0.4 to 0.5 s), and the page is whole as it shows ([verify/phone/RESULTS.md](../../verify/phone/RESULTS.md), 15 December 2026). The megabyte a new screen costs has not been measured on a slower link.

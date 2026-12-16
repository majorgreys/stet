# stet roadmap

This file is the why and the direction. What stet does is in [openspec/specs](../openspec/specs/), one spec per capability: cli, document, typesetting, navigation, folding, review, styles, settings. Work in flight is in [openspec/changes](../openspec/changes/); a milestone's work to come is one or more changes there.

> stet's public history begins with 0.1.0, as one commit. What came before it (the TypeScript stet, the spike in Rust, and private builds that had version numbers of their own) is not in this repository, so where a document names a commit or a file of theirs, it is not here to be read. The milestones below up to 5 were reached in those private builds.

## Why

stet reads and reviews what coding agents write: plans, reports and notes in markdown. It runs in a Rex pane beside the agent, on a desktop or a phone. The reader sees the document typeset like a page, selects a block, and sends it back to the agent as a quote, a comment, a question or a revise request.

The direction: one Rust binary that needs only `rex` (milestones 0 and 1); documents written with an agent from the top down, and shown in layers (milestone 3); a look that the user or an agent can write (milestone 4); shipped privately (milestone 5, done); reading on the phone as easy as at the Mac (milestone 6); marks drawn after a proofreader's, in the text as well as the margin (milestone 7); and composition with an agent (milestone 8).

## Milestone 0: the spike (done)

A working cut of stet in Rust and ratatui: the typeset view only, one binary. Done 2026-11-26. What was measured then is in [ADR 0001's evidence](adr/0001-evidence.md).

## Milestone 1: stet-rs replaces TypeScript stet (done)

The Rust binary is `stet`, and the TypeScript sources are gone. Released privately, 2026-11-28. Its behaviour is in the specs [cli](../openspec/specs/cli/spec.md), [document](../openspec/specs/document/spec.md), [typesetting](../openspec/specs/typesetting/spec.md), [navigation](../openspec/specs/navigation/spec.md), [review](../openspec/specs/review/spec.md) and [settings](../openspec/specs/settings/spec.md); its history is in git.

## Milestone 2: what the cut left out (moved)

The features of the TypeScript stet the spike dropped are in the backlog; the text-only view is dropped.

## Milestone 3: writing with an agent, presentation (done)

stet shows a document's layers (title, abstract, headings, body), so a document can be written with an agent from the top down. Built 2026-11-28, on `main`: the abstract set in under a small-caps label, folding by keys and taps, review on the folded page, the skill's "Starting a document", body line spacing of 1.4, and code at the serif's x-height. Its behaviour is in the specs [document](../openspec/specs/document/spec.md) and [folding](../openspec/specs/folding/spec.md); its history, and the check by hand in detached Rex blocks, are in git. The skill's two checks in a fresh agent session passed 29 Nov.

## Milestone 4: styles (done)

The look of the pages is a style, a Typst file, and the user or an agent can write one. Built 2026-11-29, on `main`: `house` as the default in the Modus Tinted colours, `tufte` as the pages stet had (the same to the pixel, by `tests/pixels.rs`), the user's own styles and fonts, `--style`, `STET_STYLE` and `config.toml`, a saved change shown in the open pane, and `stet style list`, `show NAME` and `path`. Its behaviour is in the specs [styles](../openspec/specs/styles/spec.md) and [settings](../openspec/specs/settings/spec.md); its history, and the check by hand in detached Rex blocks, are in git. A style restyles blocks and does not flow text across them: typesetting a whole section as one piece, for wide panes, is still open.

## Milestone 5: a private release (done)

Milestones 3 and 4 ship, with what came after them on `main`: Literata and ET Book built in, the outline on code and diagram labels, and a note that cannot carry a control character to the agent (`harden-note-text`). These are checks and a release, not changes. Tagged and released on GitHub, 2026-11-29.

- [x] Look at the page on glass, on the Mac: the abstract's inset and label, and the fold marks drawn beside the headings.
- [x] The taps on a real iPhone: `outline`, the fold mark, a heading's text. The width of the fold zone (5 columns) may change after it. Two things to judge there:
  - a tap counts when its release is one line from its press, so a press on the last line of the page released on the bar counts as a tap on the bar, and on `outline` it folds everything;
  - the fold zone is on every line of a heading that wraps, not only on the line with the mark.
- [x] The reading place after `zM` and `zR`, on glass: back where `zM` was pressed, and a heading picked in the outline still on its line after `zR`, seen 29 Nov.
- [x] Look at the house pages on glass, light and dark, on the Mac and on a phone.
- [x] A fresh agent session with the new skill installed (`stet skill setup --force`), asked to "make my headings sans and put a rule under the title": it should write a style file, open a document in it, and touch no built-in style. It edited the user's own style, opened a document in it and touched no built-in style.
- [x] Tag it and release it on GitHub (`bin/build-release`; `NOTICES.txt` current).

## Milestone 6: the phone's typeset view

Reading and reviewing in a stet pane on the phone should be as easy as at the Mac, without the change and note marks, which milestone 7 redesigns. It will be delivered as OpenSpec changes: first `page-margins-on-paper`, then one for easier reading. What follows comes from a phone screenshot (29 Nov, the cache report).

- [x] **On the phone, the margins are the page's paper** (`page-margins-on-paper`, archived in [openspec/changes/archive](../openspec/changes/archive/2026-11-29-page-margins-on-paper/proposal.md); the Mac is unchanged until milestone 7). Today the page does not fill the pane: a dark strip on each side (the three gutter columns, `GUTTERS`) holds the selection bar (left) and the change and note marks (right), and the page has an inner margin of its own (2.5% a side, 10 px at least). About an eighth of a phone's width holds no text, and the page reads as a card in a dark pane. Decided 29 Nov, for the phone only (where Rex says the pane's client is the iOS app):
  - the page runs edge to edge;
  - the edge columns are painted in the page's colour and are its margins;
  - the page drops its inner margin;
  - nothing is typeset again when the selection moves;
  - the margin shows the selection only: no change or note marks there until milestone 7;
  - one column of paper each side, so the phone's page is the pane less 2 columns (the Mac keeps one left, two right);
  - the phone is the client whose `info.platform` is `ios` (seen with the iPhone connected).

  Built 29 Nov (`VERSION` `rs-6`, house and tufte unchanged to the pixel on the Mac). Checked on glass 29 Nov with the cache report: on the iPhone (44 columns of 25×55 px) the page runs edge to edge on its paper with no seam, the selection bar is drawn in the accent on the paper, the keyboard's resize keeps the phone's layout, and a note sent from the phone is written to the review file with no blue mark drawn; on the Mac the same pane shows the blue mark, one gutter left and two right, in the terminal's colours. Not checked: dark mode and justified text on the phone.
- [x] **Touch controls on the phone** (`touch-controls-on-phone`, archived in [openspec/changes/archive](../openspec/changes/archive/2026-11-29-touch-controls-on-phone/proposal.md): stet hides the keyboard after a tap and shows it for a prompt; a bar of buttons, `↑ ↓ quote note outline`, and `cancel` and `send` while typing). Built 29 Nov: the buttons, the keyboard following the line typed, and the keyboard's resizes costing no `rex` run and no typesetting (the phone's pieces are the budget's height). stet can only show and hide the keyboard when Rex for iOS has **Remote Control** on (Settings › General); without it the requests are refused and dropped, and the buttons still work. Found on glass, 29 Nov:
  - A tap on the page brings up the on-screen keyboard: the Rex iOS app opens it on any tap in a terminal. Until Rex lets a program say when it wants the keyboard (the proposed OSC 523 in Rex's iOS feedback), stet could hide it after a tap and show it for a prompt (`client.keyboard.hide`, `client.keyboard.show`), or the reader can set Settings › Keyboard › Open Keyboard Manually, which holds for every terminal.
  - The bar is one line of words as targets (`}{ select ⏎ quote a note … outline`): made for keys, not a thumb. On the phone it should give way to buttons sized for touch: the previous and next block, quote, note, outline.

  Second look on glass, 29 Nov: two rows of cell buttons are too heavy (an empty line over each label, the terminal's colour between the buttons, monospace labels). Decided: **one row, typeset as an image** in the style's fonts, the buttons parted by hairlines; the plan is revised for it (tasks 6.1 to 7.1), and it is built (house's `bar`, asked of the render thread once per look; its labels as text until then). With it:
  - a message shows over the page's last line, on the paper, for the 3 s it shows on the Mac (`bookokrat`'s HUD keeps an error 5 s in another colour; stet has no kind of message to tell an error by), so the bar needs no line of its own for it: built;
  - where the reader is (the section, a percentage) stays out of the bar: in an image it would be typeset again as the page scrolls; it is in "The reading place" below;
  - one row is 55 px, about 18 pt, against Apple's 44 pt for a target: wide buttons make up for some of it; check on glass.

  Checked on glass, 29 Nov, with the cache report on the iPhone: `quote`, `note` (the keyboard up for the prompt) and `send` (down again) reached the agent; `outline` folds and unfolds the page, the word lit in the accent while folded; `quoted to agent` shows over the page's last line and goes after 3 s; a tap on the page leaves the keyboard down, though it flashes up first (Rex shows it on the touch, stet hides it after the release; Open Keyboard Manually in Rex for iOS avoids the flash); moving between the Mac and the phone typesets the phone's blocks once, and scrolling, the keyboard and the bar typeset nothing after; the Mac's pane is as before. Fixed on glass: the bar was on the page's paper and read as part of the page, so it is on the style's `surface`; and the end of the bar's render job logged a second `retypeset` and held up the rows' count. The 55 px row was not found too small. Not checked: dark mode on the phone.
- [ ] **Performance** (one or more changes, not yet named): from reading `tdf` and `bookokrat` beside stet, 29 Nov (both clones in `~/src`; nothing measured yet), and the backlog's items on speed and the caches, gathered here. In this order: measure; probe Rex; take the stalls off the UI thread; one piece height on every device; then the caches.
  - [x] **Measure first** (`measure-image-pipeline`, 29 Nov). `STET_BYTES` has a `piece` line per image made (decode, pad, encode with its zlib and base64, the sizes, made again), the frame's `write`, and a `total` at quit; `check.py times` sums a run. Measured on `sample/sample.md`: `C-d` ×12 to the end and `C-u` ×12 back, each after stet settled, then `q`, on the Mac (192×62 cells of 16×35 px) and on the iPhone (44×36 of 25×55, with an iOS screen recording of the scroll). Found:
    - **Making an image is cheap.**
      - Per image, the median and p90 are: on the Mac, decode 1.07 / 3.93 ms, pad 0.42 / 1.95 ms and encode 0.86 / 2.98 ms; on the phone, decode 0.48 / 1.35 ms, pad 0.15 / 0.53 ms and encode 0.44 / 1.04 ms.
      - Encoding is almost all zlib. Base64 takes under 1% of the time, and the rest of the encoder 1–2%.
      - Over the whole run, making and writing images took 190 ms on the Mac and 74 ms on the phone. Of that, decoding is 37% / 29%, zlib 24% / 26%, writing 24% / 34% and padding 14% / 10%.
    - **The worst frame is the first screen's.** The worst frame took 36 ms on the Mac, 32 ms of it making images. A scroll step made at most about 16 ms of images.
    - **The link to the phone is not slow at these sizes.** Every step that moved the page finished drawing on the phone within one 16 ms video frame, including those of 150–335 KB that sent 2–6 images. No image arrived after the rest of its step. The steps that sent images were no further apart than those that sent nothing. Writing to the pty took ≤ 2.3 ms at p90 on the phone.
    - **The time from key to screen is one frame on the Mac.** `verify/perf.sh` gives a median of 17 ms (p90 17 ms) over 18 keys.
    - **Images are seldom made again.** On the phone none were (31 made). On the Mac 8 of 40 were, on the way back up, because the page's 112 MB decoded is over the 64 MiB budget. Those 8 cost 37 ms over the run.
    - **Many images made are never sent.** In `verify.sh`'s shorter scroll, 11 of 26 images were made within a screen of the view and never drawn. Making ahead already happens, on the UI thread.
    - **Little time is unaccounted for on a shown pane.** On the Mac and the phone, the time no step accounts for is under 1 ms a frame. In `verify.sh`'s detached blocks it was 3–13 ms a frame: not explained, and not on a pane anyone sees.

    What the numbers point to:
    - **Keeping the encoded bytes saves little.** It saves the 8 images made again, 37 ms over a run, and only on a page larger than the budget.
    - **Shared memory and `t=f` would save a few ms an image.** Decode, pad and zlib are a few ms each, so neither is worth a change for speed alone. `t=f` would also have to pad the PNG on disk.
    - **Off the UI thread matters only for the first screen** (32 ms on the Mac), not for scrolling.
    - **The link and Rex are not the bottleneck** for a scroll of `sample.md`.

    So the next change is not about encoding. It should go on to the probes (cropped placements, synchronized output, the phone's store) and then to one piece height and the caches. Not measured: a page of large figures, a slow network, and the time from the key to the phone's screen (the recording has no key in it).
  - [x] **Probe Rex** (`probe-rex-images`, 30 Nov). `probe.sh crop file sync` on the Mac, read from screenshots, and `probe/phone-probe.py` and `phone-store.py` on the iPhone, answered by eye (Rex Mac 0.1.0-preview.37, iOS 0.1.1, Server & CLI 0.1.0-preview.25; `probe/RESULTS.md` section 5, logs in `probe/logs/2026-11-30/`). The two devices agree on every probe:
    - **The phone's limits are the server's.** One image may be 128 MiB decoded: 100 MB drew on the phone and 134,235,396 bytes answered `ENOMEM`. A pane's store holds 128 MiB and drops the oldest image (`ENOENT` at 68 × 2 MB and 17 × 8 MB), and the phone drew image 1 until then. So `STET_BUDGET_ONE` (9,000,000) and `STET_BUDGET_ALL` (64 MiB) are well under both devices' limits, and one value fits both.
    - **One upload per block is possible up to 128 MiB and 297 rows of cells** on both, by placeholders as now: a placeholder image already shows any of its rows. At the Mac's widest page (3072 px) 297 rows of 35 px is about 127 MB.
    - **A virtual placement ignores its source rectangle.** `a=p,U=1` with `x,y,w,h` answers `OK` and draws the whole image, fitted into its cells, on both. So a block taller than 297 rows cannot be one image scrolled by a crop under placeholders; it stays in pieces. A direct placement's crop works, and placing the same `p=` again moves it, but a direct placement gives up placeholders (line-by-line scrolling, `rex capture`).
    - **`t=f` and `t=t` work on both.** The server reads the file and sends the pixels to the phone. The measurement found they would save only a few ms an image.
    - **DEC 2026 works on both.** `CSI ? 2026 $ p` answers `2` (known, reset), and an image drawn row by row inside `CSI ? 2026 h` … `l` appears at once, on the Mac's screenshots and to the eye on the phone.

    Next change: **bigger pieces, one budget for both devices.** Cut a block into pieces only where it passes 297 rows or a per-image budget near the server's 128 MiB, and raise `STET_BUDGET_ALL` toward the 128 MiB store with a margin, since the store drops images silently. Measure it with `STET_BYTES` against the 29 Nov numbers, since a bigger piece costs more to make the first time. Wrapping a frame in DEC 2026 is a cheap addition there; nothing tore in the 29 Nov recording. Ruled out: budgets set per device (the limits are the server's), cropped virtual placements, and `t=f` for speed. A report on the virtual crop is drafted in `probe/rex-report-virtual-crop.md`, for the user to post.
  - **Prepare and send ahead, off the UI thread.** A new piece (up to 9 MB RGBA) is decoded, compressed and sent inside the frame that first draws it (`Images::show`), so a scroll on the phone waits on it. Both viewers render ahead on a thread (`tdf -p`; `bookokrat` prefetches a radius of pages). Encode on a worker and send the next piece in the scroll's direction while idle; the budget and `idle` then no longer equal what was drawn.
  - **One upload per block, scrolled by a source rectangle.** Both viewers send a page once and scroll by changing the kitty source rectangle (`x/y/w/h`) of a direct placement; stet cuts blocks into pieces under `STET_BUDGET_ONE` and draws placeholders. Probed 30 Nov (above): Rex ignores the source rectangle of a virtual placement, so under placeholders a block is one upload only up to 297 rows and 128 MiB.
  - **Keep the encoded bytes in memory** (zlib and base64, a few MB for dozens of pieces of text), so a piece sent again costs no CPU. The PNG on disk is already in the OS's cache; decoding and compressing are the cost.
  - **The PNG by its path** (kitty `t=f`, `f=100`): stet's pieces are PNG files already. Probe whether Rex takes it, on both devices.
  - **Shared memory (`t=s`) only on the Mac**: Rex forwards shared-memory images to remote clients uncompressed ("Kitty graphics: shared-memory images are forwarded to remote clients uncompressed", deferred in Rex's feedback), so on the phone it sends several times the bytes. On the Mac it saves encoding only; worth it only if the measurement says encoding is slow.
  - **A redraw key** (`Ctrl-l`, as `bookokrat`): delete every image and send those near the screen again. Rex drops images without a word and the phone's store is not measured; `tdf` sends a page again when the terminal says it is gone.
  - **Probe whether Rex honours synchronized output (DEC 2026)**, with the probes above; if image rows still tear while scrolling, report it to Rex. (From the backlog.)
  - **Fonts off the UI thread.** Every restyle scans the fonts folder, and the system's when a style needs it, on the UI thread, twice: a large fonts folder stalls input, and a scan over 2 s makes a good style `took too long`. Cache the font store by folder and stamp. (From the backlog's styles review.)
  - **One piece height on every device.** In a short pane every change of height typesets the whole document again: `split_h` is in the key and, below the budget's cap (about 43 rows of 16×35 px), follows the pane's height. `touch-controls-on-phone` takes the phone's from the budget alone, since the keyboard changes the pane's height; do the same on the Mac, so a pane's height never typesets anything. The Mac's blocks are then typeset once more, to the same pixels. (From the backlog's typesetting report.)
  - **The caches.** A failed page sticks: its error image is written under the row's own key, so a one-off failure (a rasteriser panic, a disk error) is never retried until the key changes; keep error images out of the cache, or under a key of their own. And nothing prunes `tiles-rs/`: every saved style, width, cell size, piece height and block version ever shown stays (`rs-6` has just written a whole new set). (Both from the backlog.)
  - Not worth borrowing: larger chunks (4096 now; `bookokrat` 128 KB, and Rex's limits are not known), a z-index swap of placements, an in-memory page cache and worker pool (the disk cache and the parallel typesetting cover them), search hits painted into the image (a new key per search), zoom by the terminal's scaling and a theme's tint (both soften the page).
- [ ] **The reading place** (a change, not yet named). From the same reading:
  - remember the place across runs: the anchor (row id and fraction), the folds and the selection, per file under `$STET_CACHE` (`bookokrat` keeps a bookmark per book, saved at most every 500 ms); `stet open` starts a new process each time, so today every open starts at the top;
  - jump back: a list of places, pushed before `gg`, `G`, a search or a jump from the outline, on `Ctrl-o` and `Ctrl-i`, and a back button on the phone after a jump (`bookokrat`'s jump list);
  - search counts: `3 of 17` (`tdf` shows the results' count);
  - where the reader is: the section and a percentage (`§ The key decides everything · 37%`), as `tdf` shows `3 / 20` and `bookokrat` the chapter and `N%`; as text (the message overlay on a jump, or cells beside the bar), since the bar is an image typeset once per look;
  - hide the bar (`tdf -f`, `bookokrat`'s zen mode): on the phone it typesets nothing now, since the pieces' height no longer follows the pane; the way back to it must be clear;
  - progress while typesetting: the blocks left (`pending` is counted, never shown), in the overlay, on first open and after a change of style.
- [x] **A PDF to take away** (`pdf-download`). Built 14 Dec: `p`, and a sixth button `pdf` on the phone's bar, make a PDF of the whole document with `typst-pdf` and open it on the device showing the pane by `rex open` (the iOS app shows it in its preview). On the Mac it is a print layout (Letter or A4 by `STET_PAPER` or the locale, an inch of margin, 15 px text, white paper, numbered pages); on the phone the pane as pages, at its size and in its mode. `dist/stet` grew 2.5 MB. Looked at by Tahir on 15 Dec, the first time a real `rex open` ran: on the Mac Preview opens it, from a light pane and a dark one alike (the print layout is always white); on the iPhone Rex's preview opens it fit to width, three pages for the sample, with its share button. The print size and the bare page number stay as they are. Not looked at: the phone's dark pages in the preview, and a page on paper.
- [ ] **Easier to read** (`phone-body-size` for the first two; the rest not yet named).
  - [x] The body is too small on the phone: 18 px is about 12 pt on an iPhone 15 Pro, some 60 characters a line. Built 14 Dec (`VERSION` `rs-7`): the phone's default is 26 px, about 17 pt and 40 characters a line; the Mac keeps 18; `STET_SIZE` sets both. The bar's buttons follow the size and fit 44 columns.
  - [x] A subtitle written over several lines kept the file's line ends as breaks. Built 14 Dec: they are spaces, and a hard break stays.
  - The paragraph gaps are about a line high, so a screen holds little text.
  - Inline code is set on a tinted box per run; in prose dense with paths and names it breaks up the line and wraps mid-path (`src/` / `app/rows.rs`).
  - Libertinus is light and small on the line; Literata (built in) is the candidate.

## Milestone 7: proofreaders' marks

stet's marks (the selection, a changed block, a note, a question, a request to revise) redrawn after the marks a proofreader makes, on the desktop and on the phone. A proofreader marks the place in the text and puts the instruction in the margin: so stet's marks belong in the text as well as beside it, and that changes how the phone's narrow margin is used. It starts as `/openspec-explore`, then becomes changes. Ideas to explore (29 Nov):

- the mark paired with its place in the text: which words the agent changed, not only which block;
- the stet mark itself ("let it stand"): a key that rejects an agent's change and tells the agent to put back what was there;
- queries: a question marked as a proofreader's query;
- colour by who made the mark: the agent's changes in one, the reader's notes in another;
- on a wide pane, the note's opening words beside the block, as a sidenote;
- **text selection**, its first step, since marks in the text need to know where the words are. The terminal cannot select the words: to it the page is placeholder cells. stet can, because it typesets: Typst's layout gives every glyph's box and its text, which stet could keep beside each block's images, under its key, and use to turn a point into a place in the text. Then a phrase can be quoted or commented on, not a whole block, in its exact words from the source, and copied with OSC 52. Start with a probe of Rex on both devices: pixel-precise mouse reports (mode 1016, as `bookokrat` uses; a cell of the phone is two or three letters wide), whether a drag on the phone reaches stet or scrolls the pane, whether an overlay image can be placed over placeholder cells (a highlight drawn in a second image, as typesetting a block again for each change of a drag is too slow), and OSC 52;
- reading notes back: the selected block's entries from `FILE.md.review.jsonl` in a small overlay, and a list of every note that jumps to its block and can delete one (as `bookokrat`'s annotation peek and comments viewer).

## Milestone 8: writing with an agent, composition

The rest of the Composition guide in the skill, and checks of a draft against it. It follows milestone 3 once that is proven in use.

## Backlog

An item becomes an OpenSpec change when it is picked up.

- [ ] Features of the TypeScript stet the spike dropped (each its own change if it is still wanted):
  - org files (`org.ts`): `org-files`;
  - `e`: open the file in `$EDITOR` in the pane: `open-in-editor`;
  - web images, fetched and cached instead of an error row: `web-images`;
  - the `:` command line and `:reload`: `command-line`.
  A text-only view is dropped: milestone 6 makes the typeset view work on the phone instead.
- [ ] Styles, from the final review of milestone 4:
  - A hung probe blocks a fixed style. After two saves of a style that takes over 2 s, the fixed save fails at once with `took too long`, and nothing tries again when the old threads end. Send `Msg::StyleChanged` when a left probe ends (`render/probe.rs`, `app.rs`), or at least say stet is still waiting on an earlier try. Each hung save also holds the pane for 2 s and leaves a thread busy.
  - A file a style imports from outside the styles folder is not watched, though the README says a saved import reloads the pane. Watch the folders of `Style.files` outside `styles/`, or narrow the README to "a file beside it".
  - On a case-insensitive disk, `--style House` loads a user's `styles/house.typ`, which should be ignored. Compare names with the built-ins without case, in `resolve` and `source` (`style.rs`).
  - The skill names `~/.config/stet/config.toml` even when `XDG_CONFIG_HOME` is set. Point it at the folder above `$(stet style path)`, or have `stet style path` name the config file.
  - The `house.typ is ignored` note is said again on every watched save. Say notes only when they differ from the last ones.
  - On a restyle, the old style's images are deleted before the frame's synchronized update begins. Nothing shows, but the commit's claim is wider than the code: queue the begin first, or reword it.
- [ ] Typesetting, from the report on when stet typesets again (29 Nov; its failed pages and short panes are in milestone 6's performance item):
  - The size-and-mtime stamp on a figure in `Typesetter::key` never takes effect. `prepare` has already replaced `src` with the virtual `/i-<sha1>` path, so the stat fails and the stamp is empty; the content hash does the work. `key_follows_a_figure_file` calls `key` on an unprepared row and so tests the dead path. Remove the stamp and test the prepared row.
- [ ] The skill's "Starting a document", from its first run (29 Nov):
  - It says to fill the sections "one at a time", and the agent wrote all five at once after the skeleton was approved. Say whether that means one after another or one per review round, and stop after each if it is the second.
  - The agent wrote its guesses about how stet works into the body (pages scaled down to fit a phone; pictures fetched as you scroll), and both were wrong. It flagged them, but they stayed in. Add: a claim about how a tool works is checked in its docs or code before it is written down.
  - In a report written whole (29 Nov), the title and most headings were claims, but four headings were still topics.
- [ ] Run the phone checks in the iOS Simulator (needs a Simulator build of Rex; see [the evidence's open item](adr/0001-evidence.md)).
- [ ] Upstream the ratatui-image patches (`Kitty::id()`, `SlicedProtocol::kitty_id()`, `Picker::set_font_size()`, zlib, `SlicedProtocol::kitty_encoding()`). Ask the owner before opening any issue or pull request upstream.
- [ ] Ask in the Rex Discord whether the Mac app should follow `rex focus` from the CLI. With it, `verify.sh` could run with nobody at the Mac.
- [ ] Sharper text on the phone, if Typst's rasterizer gains hinting or another one does better.
- [ ] **No vendored crate** (after the public release): stet uses only `Picker` and the sliced kitty protocol of ratatui-image, and its four patches are all things stet must control (an image's id, the cell size, `c=`/`r=`, zlib). Write the upload and the placeholder cells in stet (some 250 lines, `vendor/ratatui-image/src/protocol/kitty.rs` the reference) and drop `vendor/` and the dependency; or offer the four hooks upstream, where 13.x has not been checked for them. The pixel tests, `verify.sh` and a look on the phone prove it.
- [ ] From reading `tdf` and `bookokrat` (29 Nov), each needing Rex support nobody has checked: a dark page when the terminal is dark (OSC 10 and 11, as `tdf -t`; asked again on a move of device); the terminal's title set to the document; pixel-precise taps (mode 1016) for the image bar's buttons.
- [ ] The comparison of 29 Nov, to repeat after milestone 6: stet, `tdf` and `bookokrat` on the same report, on the phone. The PDF was made by a throwaway program that sets the report with stet's typesetter as on the phone (house light, Literata 18 px, a 525 px column, a cell of paper each side) and `typst compile` with `--font-path fonts`; it was in the session's scratchpad and is not kept. `tdf` builds only with `cargo +nightly-2026-09-15` (today's nightly fails on `pathfinder_simd`). Neither viewer is pixel-exact in Rex: both render to fit the whole page and let the terminal scale; `bookokrat` also tints the page with its theme (`I` turns it off) and its `Z` only scales, `e` renders again.

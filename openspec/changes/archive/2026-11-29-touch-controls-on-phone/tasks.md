# Tasks

Commits are named `touch-controls-on-phone N.M: …`, as earlier changes were, and carry no Co-Authored-By line.

## 1. Rex's keyboard, from a program

- [x] 1.1 With the phone awake and showing a terminal, run `rex -C IPHONE do client.keyboard.show` and then `rex -C IPHONE do client.keyboard.hide` from the Mac, and note in design.md whether each opens and closes the keyboard, and how long the keyboard takes to go after a tap and a `hide`; if either does nothing, stop and revise the proposal; no code, no commit of its own

## 2. The keyboard costs nothing

- [x] 2.1 On the phone, `page_size` takes the piece height from the budget alone; tests in `page.rs`: the phone's 44 × 36 pane of 25 × 55 px and the same pane 18 rows tall both give 2090 px (38 rows), the Mac's numbers unchanged; `cargo test` (with `--test pixels`) passes; commit
- [x] 2.2 `want_device` is set only by a resize that changes the columns and by a new cell size; app tests with the fake `Rex`: a resize of the height alone runs no `rex` and typesets nothing on the phone, a change of columns asks again, and the move from the Mac to the phone is still seen; `cargo test` passes; commit

## 3. The phone's bar

- [x] 3.1 `Device::bar_lines()` (1, 2) replaces `BAR` in `page_lines`, `draw::frame` and `keys::tap`; tests: on the phone a 36-line pane gives the page 34 lines and a tap on either of the last two lines is on the bar; the Mac's tests unchanged; `cargo test` passes; commit
- [x] 3.2 `draw::buttons(width, mode)` and the phone's `draw::bar`: the five buttons on the page and the two while typing, filled with the style's `surface`, labels in `text` on the second line, the lit `outline` in the accent, the status or the typed line dimmed on the first; `Ink` gains `surface` and `text`; `TestBackend` tests: the 44-column layout (five of 8, one apart; two of 21 and 22), a message over the buttons, a note being typed with `cancel` and `send`, a search with `find`, the gaps in the terminal's colours; the Mac's bar tests unchanged; `cargo test` passes; commit
- [x] 3.3 `keys::tap` on the phone presses the button under the column, on either line, and a gap does nothing; app tests for each scenario of the touch spec's buttons: `↓` `↓` `↑` stepping, `quote` on the first line, `note` with nothing selected, `outline` twice, a tap on `↓` while a message shows, `send` and `cancel` while typing; `cargo test` passes; commit

## 4. The keyboard follows the mode

- [x] 4.1 `device_of` returns the owner with the device, `App` keeps the phone's client, and `Review::keyboard(show)` runs `rex -C CLIENT do client.keyboard.show|hide` on a thread, its answer dropped; `App::handle` asks to show when a line to type opens, to hide when it closes and after a tap that leaves none open, on the phone only; tests with the fake `Rex` (waiting for the thread's call): a tap on a block asks to hide, `note` asks to show and `send` to hide, `/` then Esc show and hide, a tap on the Mac asks nothing, and a `rex` that fails (exit 4) leaves the selection made and the bar silent; `cargo test` passes; commit
- [x] 4.2 Update `ARCHITECTURE.md` (the phone's bar and buttons, the keyboard's requests, when the device is asked, the phone's piece height) and `docs/roadmap.md` (milestone 6's touch item: built, the checks on glass left); verify each documented claim against the code; commit

## 5. On glass, first look

Done 29 Nov in part: the device switched to the phone and back, the keyboard's resizes typeset nothing, and Rex took the keyboard's requests; the two lines of cell buttons were found too heavy, and the bar is now one row typeset in the style (group 6). The rest of the check is 7.1.

## 6. The bar as one typeset row

Tasks 3.1 to 3.3 built a bar of two lines of cell buttons; this group replaces it, keeping the buttons' actions and the keyboard.

- [x] 6.1 The bar back to one line on the phone (`Device::bar_lines` goes) and `draw::buttons` without gaps: five over all the columns (44: 8, 9, 9, 9, 9), two in the right 18 while typing; tests: a 36-line pane gives the page 35 lines, the layout's columns, a tap on each button's first and last column presses it, the Mac unchanged; `cargo test` passes; commit
- [x] 6.2 `bar(ctx, buttons)` in `house.typ` and `Typesetter::bar` (source and key); tests: the source names each button's width and the lit one, the key differs by state, width and style and is the same for the same look, a style that defines `bar` gets its own; `cargo test` and `--test pixels` (house and tufte's pages unchanged) pass; commit
- [x] 6.3 The bar's page through the render thread with the rows, kept by key, held by `Images` outside the budget, and drawn on the bar's line; the labels as cells on the paper until its image is there; tests: the first frame's labels and their taps, the image placed once made, no bar submitted again on scroll, fold or select, a bar that fails keeps the labels and logs; `cargo test` passes; commit
- [x] 6.4 A message as an overlay over the page's last line on the phone, for its 3 s; `Ink.surface` and the cell buttons' code go; tests (`TestBackend`): the line's text and colours while it shows, the page's line back after it, the bar untouched, the Mac's bar message unchanged; `cargo test` passes; commit
- [x] 6.5 Typing on the phone: the line typed as cells in the left columns, `cancel` and `send` or `find` as the bar's image in the right 18; tests: the layout, a long note keeps its end in sight left of the buttons, taps on `send` and `cancel` as in 3.3, a tap on the typed line does nothing; `cargo test` passes; commit
- [x] 6.6 Update `ARCHITECTURE.md` (the bar as a typeset page, the overlay, one bar line) and `docs/roadmap.md` (the touch item: the one-row bar built); verify each claim against the code; commit

## 7. On glass

- [x] 7.1 Open the cache report in a stet pane on the phone and check each scenario of the touch spec by hand: the bar's look on the paper beside the page's type, the buttons step, quote, note (keyboard up for the prompt, down after `send`), outline lit and unlit; a message over the page; a tap on the page leaves the keyboard down, and how long it shows first; the keyboard's resizes and scrolling typeset nothing (`STET_LOG`: no `retypeset` line after the first); then the same pane on the Mac is as before. Record the results in `docs/roadmap.md`, fix what fails in its own commit with a test where one can catch it; commit

## Workflow follow-up

- Archive the change once the checks on glass pass (`/openspec-archive-change touch-controls-on-phone`).

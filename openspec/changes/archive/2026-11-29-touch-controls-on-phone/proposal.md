# Proposal

## Why

On the phone, stet is read with a thumb, and two things are still built for keys (found on glass, 29 Nov, milestone 6 in `docs/roadmap.md`). A tap on the page brings up the on-screen keyboard, because the Rex iOS app opens it on any tap in a terminal; it covers half the page and there is nothing to type. And the bar is one line of 55 px cells whose targets are words (`}{ select  ⏎ quote  a note … outline`): only `outline` can be tapped, and the rest are keys the phone's keyboard does not have.

## What Changes

Decided with the user, 29 Nov. All of it applies only on the phone (as `page-margins-on-paper` decides it: the pane's owner is the iOS app); on the Mac nothing changes.

- **stet keeps the keyboard down while the page is read.** After a tap anywhere in the pane, while no line is being typed, stet asks Rex to hide the phone's keyboard (`client.keyboard.hide`). When a note's prompt or a search opens, stet asks Rex to show it (`client.keyboard.show`), and to hide it again when the prompt or search ends. A Rex that does not answer, or a phone that is not connected, changes nothing on the page.
- **The bar is one row of buttons, typeset in the style.** The bar keeps the pane's last line. It is an image the style typesets (a `bar` function in `house.typ`, so every style that imports house has it), in the style's fonts on the page's paper, five buttons parted by hairlines: `↑` (the previous block, as `{`), `↓` (the next, as `}`), `quote` (as `⏎`), `note` (as `a`), and `outline` (as the word `outline` now: `zM`, or `zR` while lit, when the word is in the accent). A tap anywhere in a button's columns presses it. The key hints are not shown. The bar's image is typeset once for each of its looks and cached, so scrolling and typing typeset nothing. (A first try of two lines of cell buttons was found too heavy on glass, 29 Nov.)
- **A message is an overlay.** What stet has to say shows over the page's last line, on the paper, for its 3 seconds; the bar's buttons stay drawn and working under it.
- **Typing has buttons too.** While a note or a search is typed, the bar's left columns show the line being typed, as text, and its right columns a small typeset image of two buttons: `cancel` (as Esc) and `send` for a note or `find` for a search (as Enter).
- **Showing and hiding the keyboard asks Rex nothing and typesets nothing.** stet asks Rex which device shows the pane only on a resize that changes the pane's columns or cells, which a move between devices does and the keyboard does not.
- **The piece height on the phone.** The keyboard makes the pane shorter or taller. Today on the phone the piece height follows the pane's height, so each time the keyboard opens or closes every block is typeset again. On the phone the piece height comes from `STET_BUDGET_ONE` alone, so a change of the pane's height typesets nothing.

## Capabilities

### New Capabilities

- `touch`: how stet is used by touch on the phone: the bar of buttons and how it is typeset, what each button does, messages as an overlay, the buttons for a line being typed, and when stet hides and shows the on-screen keyboard.

### Modified Capabilities

- `navigation`: "The bar on the last line shows the key hints", "A message takes the hints' place for three seconds" and "The bar's text stands clear of the word outline" (on the Mac; on the phone the bar is the buttons', and a message an overlay over the page); "The selected block has a bar in the left gutter" is unchanged.
- `folding`: "The word outline in the bar folds and opens the page" and "A tap in the word's place does nothing while the word is not drawn" (on the phone the word is a button, which a message does not hide).
- `typesetting`: "On the phone the margins are the page's paper" (the bar is on the paper too); "stet knows when its pane is on the phone" (asked again only when the columns or cells change); "A tall block is cut into pieces" (on the phone the piece height is not held to the pane's height) and its scenarios of a pane made shorter.

## Impact

- `src/draw.rs` (the bar: `bar`, `bar_text`, `outline_zone`, the buttons' layout, the message overlay), `src/styles/house.typ` (the `bar` function), `src/typeset.rs` (the bar's source and key), `src/app.rs`, `src/app/rows.rs` and `src/app/keys.rs` (the bar's image through the render thread, taps on the bar, the keyboard after a tap and around a prompt), `src/images.rs` (the bar's image on the bar's line), `src/page.rs` (`page_size` on the phone), `src/review.rs` and `src/rex.rs` (the phone's client id and the keyboard actions, run off the UI thread as the focus is).
- The phone's page images: their piece height changes once, so they are typeset once more; the Mac's are untouched (no `VERSION` change is needed, the piece height is in the key).

Out of scope:
- The Mac's bar, keys and taps: unchanged.
- Gestures (swipes between blocks, a long press) and a menu on the page.
- Rex's own setting Settings › Keyboard › Open Keyboard Manually, and Rex's proposed OSC 523 (a program saying when it wants the keyboard): stet works with or without the setting, and would move to OSC 523 if Rex ships it.
- Easier reading on the phone (paragraph gaps, inline code boxes): the other change of milestone 6.
- Where the reader is (the section, a percentage) in the bar: in an image it would be typeset again as the page scrolls; it is the roadmap's "reading place" item.
- The change and note marks on the phone: milestone 7.

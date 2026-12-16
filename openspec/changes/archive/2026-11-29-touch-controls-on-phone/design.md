# Design

## Context

See proposal.md for why. What the code does today:

- `BAR = 1` (`src/draw.rs`) is the bar's height everywhere: `App::page_lines`, `draw::frame`, the draw tests. `draw::bar` draws one line: the prompt or search being typed, else the status, else the hints that fit (`bar_text`, `hints`), and the word `outline` in the last 7 columns when `outline_zone(width, status)` leaves it room.
- `keys::tap` (`src/app/keys.rs`) takes a tap on the last line as one on the bar: in `outline_zone` it is `FoldAll` or `UnfoldAll`, elsewhere nothing. Taps on the page go to `View::hit`.
- `input::action` turns keys and mouse events into `Action`s (`SelectPrev`, `SelectNext`, `Quote`, `Note(kind)`, `Submit`, `Cancel`, `FoldAll`, `UnfoldAll`, `Press`, `Release`, …) and holds `Mode` (`Normal`, `Prompt`, `Search`). `App::act` does them.
- The device is `View::device()`, asked of Rex in `App::sized` when `want_device` is set, which every `Event::Resize` sets. `rex::device_of` reads the owner and its platform but keeps neither.
- `Review::focus` runs `focus_agent` on a thread of its own (`stet-focus`), using `rex -C CLIENT do ACTION`: the pattern the keyboard follows.
- `page_size` sets the piece height to `min(pane_h, fits)` in whole cells. On the phone (36 × 55 px = 1980 px, against 2142 px that `STET_BUDGET_ONE` fits for 1050 px wide pieces) the pane's height decides, so the keyboard (36 rows to 18) changes the `Settings` and typesets every block. The Mac's pane is taller than `fits`, so it is not affected.
- `rex -C IPHONE actions` lists `client.keyboard.show` and `client.keyboard.hide` (seen 29 Nov); with the phone asleep `rex -C IPHONE do …` exits 4 with `"iPhone" is waiting to reconnect`. Tried 29 Nov with the iPhone awake (task 1.1): `rex -C IPHONE do client.keyboard.show` opened the keyboard and `… hide` closed it, each `rex` run taking about 70 ms. The iOS app takes actions from a program only with **Settings › General › Remote Control** on; with it off `rex do` exits 1 with `Rex for iOS is not accepting actions. Turn on Remote Control in its Settings under General.`

## Goals / Non-Goals

**Goals:**
- One function lays out the phone's buttons for a width and a mode; the bar's image, its stand-in labels and the taps all use it, as `outline_zone` is shared now.
- The bar is the style's: its type and colours come from the style, as the page's do.
- The keyboard's requests come from one place, the change of mode or a tap, not from each action.
- On the phone, the keyboard costs no `rex` lookups and no typesetting.

**Non-Goals:**
- A bar of buttons on the Mac, or buttons that can be configured.
- Telling a hardware keyboard from the on-screen one: `client.keyboard.show` with a hardware keyboard attached is left to Rex.

## Decisions

### The bar stays one line, and its buttons are laid out by one function

The bar is the pane's last line on both devices (a first try gave the phone two lines of cell buttons, `Device::bar_lines`; on glass, 29 Nov, they were too heavy, and it goes). `draw::buttons(width, mode) -> Vec<(Range<u16>, Button)>`: on the page the five (`Prev`, `Next`, `Quote`, `Note`, `Outline`) sharing all the columns, the ones left over to the last from the right (44 columns: 8, 9, 9, 9, 9); while typing the two (`Cancel`, `Submit`) in the right 18 columns (9 and 9), the typed line in the rest. No column is a gap: the image draws the hairlines inside the buttons' columns. `keys::tap` on the phone looks the column up in `buttons` and returns the button's `Action` (`SelectPrev`, `SelectNext`, `Quote`, `Note(Comment)`, the outline's toggle, `Cancel`, `Submit`), which `act` does as it does the key's; the typed line takes no tap.

### The style typesets the bar, as one more page

`house.typ` gains `bar(ctx, buttons)`: a row of boxes on `ctx.colours.surface` (on glass, 29 Nov, the paper left the bar too like the page), each its width in px, its label centred in the body face at the size that fits the line (the lit one in `ctx.colours.accent`, the rest in `ctx.colours.text`), a hairline of `ctx.colours.rule` between them. A style that imports house has it; one that defines its own `bar` has that. `Typesetter::bar(buttons, lit, mode) -> (key, source)`: `#page(width: W, height: one cell, margin: 0pt, s.bar(ctx, …))` at the bar's width in logical px, each button's width from `buttons`' columns times the cell's width, so the image's buttons fall on the columns the taps use. Its key hashes the looks (`VERSION`, the style, the width, the scale), the labels, the widths and the lit one: one image per look, as the spec asks.

The bar's page goes to the render thread with the rows, in the same job and generation, so a restyle or a resize makes both; a look already in the cache is not submitted. `App` keeps the bar's pieces by key. `Images` holds the bar's image beside the rows' (sent once, by kitty id, never let go for the budget, since it is always on screen), and `draw::frame` places it on the bar's line with a `SlicedImage`, under no scroll. Until it is there, `draw::bar` writes the labels as cells in their columns on the surface, so the first frame's buttons work.

While typing, the bar is cells for the line being typed and the two buttons' image in the right columns, the same way: its own key and page (`Typesetter::bar` with the two). The typed line is never an image: it changes at every key.

*Alternatives:* drawing the bar in Rust with a font rasteriser (it would not be the style's type, and stet has no rasteriser but Typst's); the reading place in the image (it changes as the page scrolls, so the bar would be typeset as the reader scrolls: left for the roadmap's "reading place" item); the message in the image (a new image per message, typeset while the reader waits).

### A message is an overlay over the page's last line

On the phone, `draw::frame` writes the status over the page's last line, after the rows: the line's cells on the paper with the status in `muted`, as the bar's text is dimmed on the Mac. The placeholder cells under it are overwritten for that frame; when the status goes (`status_until`, 3 s as now) the next frame draws the rows again, and their images were never deleted, so nothing is sent again. The bar is not touched, so its buttons work under a message.

*Alternatives:* bookokrat's 2 s, and 5 s in another colour for an error: stet has no kind of message to tell an error by, and 3 s is the Mac's; a second line for messages (the first try).

### The keyboard follows the mode, after the action

`App::handle`, for each message that is a tap or a key, notes whether a line was being typed before and after it. On the phone: typing after and not before asks to show the keyboard; typing before and not after asks to hide it; a tap that leaves no line typed asks to hide it (the tap brought it up). One rule covers the keys, the buttons and Enter or Esc on the phone's own keyboard. The request is `Review::keyboard(client, show)`: `rex -C CLIENT do client.keyboard.show|hide`, its answer dropped (and logged when it is a refusal), sent from one thread per review that takes the requests from a channel in the order asked. A thread per request, as `focus` has, let a hide overtake the show after it (seen in the tests), leaving the keyboard down for a prompt. `CLIENT` is the pane's owner, which `device_of` now returns with the device (`(Device, Option<String>)`) and `App` keeps.

*Alternatives:* hide on the press rather than the release (stet only knows a tap at the release; a press can begin a scroll); ask from each action (several places, and Enter or Esc typed on the phone's keyboard would be missed).

### The device is asked again only when the columns or cells change

`want_device` is set by a resize whose columns differ from the last, and by a new cell size in `sized`; a resize of the height alone does not set it. A move between devices changes the columns (the Mac's 192, the phone's 44) or the cells (16 × 35, 25 × 55); the keyboard changes the lines only. So each tap's show and hide cost no `rex` lookups.

*Alternative:* ask on every resize on a thread. It would still run twice a tap, and a move would be seen a frame late.

### On the phone the piece height is the budget's

`page_size` on the phone takes `split_h = fits` in whole cells, not `min(pane_h, fits)`; on the Mac it is unchanged, so its keys and pixels are the same. A piece taller than the pane is drawn as pieces are when scrolled: `SlicedImage` shows the part on screen.

*Alternative:* the piece height of the tallest pane seen. It depends on history, so the same file could get other keys from one run to the next.

## Risks / Trade-offs

- [Remote Control is off in the reader's Rex for iOS, so every keyboard request is refused] → stet drops the refusal (the touch spec's "Rex's keyboard never holds up the page"), the buttons work without it, and the keyboard behaves as Rex's own settings say; ARCHITECTURE.md and the roadmap say that Remote Control is needed for stet to keep the keyboard down.
- [The keyboard flashes up and away on each tap: Rex shows it on the touch, stet hides it after the release, through a `rex` run] → measured on glass; with Settings › Keyboard › Open Keyboard Manually on, there is no flash, and stet's hide does nothing. The roadmap notes both.
- [A piece taller than the pane costs more decoded bytes on screen than one cut to the pane] → it is under `STET_BUDGET_ONE` by construction, and `STET_BUDGET_ALL` still bounds the images held; the image window is checked on glass with the keyboard up.
- [A move between devices with the same columns and cells is not seen] → no such pair today (and Rex sizes the pane per client); the next resize that changes the columns catches it.
- [The phone's images are typeset once more, their piece height being new] → once, then cached.

- [A style that does not import house and defines no `bar`] → its bar page fails to typeset; stet keeps the labels as cells (the stand-in of the first frame), and the error is logged, not said in the bar.
- [The bar is 55 px tall, about 18 pt, against Apple's 44 pt for a touch target] → the buttons are 8 or 9 columns wide (200–225 px); checked on glass, and the roadmap keeps it open.
- [A message overwrites the page's last line for 3 s] → the line under it is the page's, still there when the message goes; a reader can scroll to see it.

## Migration Plan

None. Back out by reverting the commits.

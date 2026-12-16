# Design

## Context

See proposal.md for why. What the code does today:

- `GUTTERS = 3` (`src/view.rs`) is a constant. `page_cols`, `page_left` and `page_size` (`src/page.rs`) take it off the pane's width; `View::page_cols` wraps the stand-in text to it; `draw::frame` sizes the page's `Rect` with it; `keys.rs` finds the fold zone from `page_left`. The left gutter is one column on every device, so images and stand-in text start at `page.x + 1` everywhere.
- `draw::marks` draws the selection bar and fold marks at `page.x`, the changed mark at `page.x + width - 2` and the noted mark at `page.x + width - 1`. No cell of the page gets a background: the gutters show the terminal's colour.
- `Typesetter::new` (`src/typeset.rs`) sets `pad = clamp(2.5% of w, 10, 24)` and the column `col = min(w - 2·pad, 38·base)`; `page()` centres the column with `side = (w - col) / 2`. The `looks` string, which every key hashes, holds `VERSION` (`rs-5`) and the `Settings` fields.
- `App::ask_cell` (`src/app.rs`) runs after each resize until the terminal gives a cell size, then builds `Settings` from `page_size` and typesets when they differ from the typesetter's.
- `rex::owner_of` (`src/rex.rs`) gives the client showing a block; `review.rs` uses it, through the `Rex` trait, to focus the agent's pane. `rex client list --json` gives each client's `info.platform`: `macos` for the Mac app (checked 29 Nov). The iOS app's is `ios` (seen 29 Nov, task 1.1).

## Goals / Non-Goals

**Goals:**
- One value, the device, decides the gutters, the page's columns, the page's own margin, the paper fill and which marks are drawn. Everything else stays as it is.
- The Mac's frame and its page images stay the same to the pixel and the cell.

**Non-Goals:**
- No setting or environment variable picks the device; Rex alone decides.
- No change to the bar, the tap zones' widths, or the review file.

## Decisions

### A `Device` value, asked of Rex at start and after each resize

`enum Device { Mac, Phone }` in `src/page.rs`, with `Device::gutters() -> (left, right)`: `(1, 2)` for the Mac, `(1, 1)` for the phone. `rex.rs` gains `device_of(rex, block) -> Device`: `owner_of`, then the client of that id in `rex client list --json`, `Phone` when its `info.platform` is `ios`, `Mac` otherwise and on any failure.

`App` holds the `device` and a `want_device` flag, set at start and on every `Event::Resize`. `ask_cell`, once it has a cell size, asks Rex when `want_device` is set (two `rex` runs, about 70 ms together), then sizes the page for the device. It asks synchronously: it runs once per resize, the typesetting it decides waits on it anyway, and asking first means a pane opened on the phone is never typeset for the Mac first. The `Rex` handle is the one `Review` already holds (`Arc<dyn Rex>`), with `REX_BLOCK`, so tests drive it with the existing fake.

*Alternatives:* ask on a thread and send a `Msg` (no wait, but a first typeset at the wrong width on the phone); poll the owner on a timer (a move of device is always a resize in Rex, since each client asks for its own size, so a timer adds nothing); read the cell size as a hint, a phone's cells being 25×55 (a Mac with a large font would be taken for a phone).

### The gutters follow the device

`GUTTERS` gives way to `Device::gutters()`. `page_cols(cols, device)`, `page_left(cols, device)` and `page_size(..., device)` take the device; `View` keeps it (`View::resize` takes it, and a change rewraps the stand-in text as a change of width does); `draw::frame` and `keys::tap` read it from the view. The left gutter stays one column on both, so nothing that counts from the page's left (images at `x = 1`, `FOLD_ZONE`) moves. On the Mac each function returns what it does today; the tests in `page.rs` keep their numbers and gain the phone's.

*Alternative:* keep three gutters on the phone, two of paper on the right (no threading, uneven margins). Decided with the user, 29 Nov: one column each side.

### The page's own margin is a setting

`Settings` gains `margin: bool`, true on the Mac. `Typesetter::new` takes `pad = 0` when it is false, so `col = min(w, 38·base)` and the page's `side` is 0 while the column fills the page. `margin` is in `looks`, so the phone's blocks have their own keys, and `VERSION` goes to `rs-6` because the key's shape changes: every Mac block is typeset once more, to the same pixels (`tests/pixels.rs` proves it). `ask_cell` sets `margin` from the device, so a move of device changes the `Settings` and typesets, as a change of width does.

*Alternative:* hand the typesetter the device itself. A flag names the one thing the image depends on; the typesetter does not need to know about phones.

### On the phone the page area is filled with paper

`draw::frame` takes the drawing colours as one value: the accent as now and, on the phone, the style's `page` and `muted` colours for the mode (`Colours`, kept by `App` beside `accent` and updated by `restyle`). On the phone, before the rows, every cell of the page's `Rect` (the gutters, the page, the lines below the last block; not the bar, nor the columns of a pane wider than the page) gets the paper background. Images cover their cells as before; the stand-in text and the fold marks are drawn in `muted` on the paper instead of `DIM`, which is the terminal's own idea of dim and need not suit a light page. The selection bar keeps the accent. `draw::marks` does not draw the changed or the noted mark on the phone; `View` keeps both, so the Mac shows them again.

*Alternative:* paint only the two gutter columns. The parts of the page an image does not cover (a block's last line, padded to whole cells; the lines below the document) would then show the terminal's colour between paper.

### What stays

The bar's `N blocks changed`, the review file and its read at start, the fold marks and their tap zone, the selection's moves: none depends on the device. A selection that moves only changes cells, as now.

## Risks / Trade-offs

- [The platform string is not `ios`] → it is one constant in `rex.rs`, and a test names the JSON it reads; task 1 checks it with the phone connected and records what Rex says.
- [An iPad reports `ios`] → it gets the phone's layout, which is what the proposal accepts; an iPad's pane is wide enough that the change is one column and a margin.
- [The terminal's cell colour does not match the image's paper exactly (colour management on iOS)] → the paper hex is the style's, the same the images are filled with; checked on glass in the last task. If a seam shows, it is a separate fix.
- [With `STET_JUSTIFY=1` the protruding punctuation (`overhang`) is cut at the image's edge when the page has no margin] → on the phone `ctx.justify` overhang meets the paper column, not a margin; checked on glass with justify on. If it is cut, `house.typ` turns `overhang` off when the page has no side (a typesetting change, under `rs-6` still).
- [A resize now costs two `rex` runs] → about 70 ms, once per resize, before a typeset that takes longer.
- [Every Mac block is typeset once after the upgrade, `rs-6`] → once, then cached as before.

## Migration Plan

None: the cache's old images are left, as for any `VERSION`. Back out by reverting the commits.

## Open Questions

- ~~The iOS app's `info.platform` string.~~ Seen 29 Nov with the iPhone connected: `{"kind": "app", "platform": "ios", "name": "Rex", "label": "iPhone"}`, and `rex block call size` named it the owner of a pane of 44×18 cells of 25×55 px.

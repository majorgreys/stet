# The Quiet Authority of Evidence

*Notes on displaying information in a terminal, set in the manner of Edward Tufte*

> The commonality between science and art is in trying to see profoundly — to develop strategies of seeing and showing.
>
> — Edward Tufte

A terminal is usually a grid of characters, but nothing in the protocol insists on it. Modern emulators accept images through the kitty graphics protocol,[^kitty] which means a program may paint every pixel of its pane and still live alongside your shell, your editor and your agents. This document is drawn that way: a native GPU renderer lays out the page, reads it back, and hands the frame to the terminal.

The layout borrows from Tufte's books without copying them. Body text sits in a single column about seventy characters wide that reflows to any pane, down to a phone.[^margin] Headings are italic and quiet; figures are captioned beneath; notes gather at the end.

## Data-ink

Tufte asks us to maximise the *data-ink ratio*: the share of a graphic's ink that presents data, rather than frames, grids or decoration. The slopegraph below has no axes, no gridlines and no legend, yet every number is legible and every change visible at a glance.[^slope]

![Current receipts of government as a percentage of gross domestic product, 1970 and 1979. Each line joins a country's two values.](slopegraph.svg)

Read it top to bottom and you see ranking; read it left to right and you see change. Sweden and the Netherlands climb steeply while Britain alone declines. Nothing more is needed.

## The best statistical graphic ever drawn

Charles Joseph Minard's 1869 map of Napoleon's Russian campaign plots six variables on a single plane: the army's size, its location in two dimensions, its direction, the temperature on the retreat, and the dates.[^minard]

![Minard's map of Napoleon's march on Moscow, 1812–1813. The width of the band is the size of the army: 422,000 men set out, 10,000 returned.](https://upload.wikimedia.org/wikipedia/commons/2/29/Minard.png)

## Diagrams as text

Diagrams written in Mermaid are rendered by Pele, a small dependency-free renderer, then rasterised with the same typeface as the text so that a figure reads as part of the page rather than a screenshot pasted into it.

```mermaid
%% caption: How this page is made. Markdown is split into blocks; diagrams and images become figures; notes move to the margin.
flowchart LR
  A[Markdown file] --> B{Block type}
  B -->|prose| C[Text column]
  B -->|footnote| D[Margin note]
  B -->|mermaid| E[Pele → SVG → PNG]
  B -->|image| F[Figure]
  C & D & E & F --> G[GPU frame]
  G --> H[Kitty graphics → Rex pane]
```

The path a single frame takes, from a keypress to the glass, is short enough to draw:

```mermaid
%% caption: One frame, end to end. Over a remote connection Rex relays the image to your laptop or phone.
sequenceDiagram
  participant K as Keyboard
  participant R as Rex
  participant V as Viewer
  participant G as GPU
  K->>R: key or scroll
  R->>V: escape sequence
  V->>G: lay out and draw
  G-->>V: pixels
  V->>R: kitty image (shared memory)
  R-->>K: frame on screen
```

## Small multiples, tables and code

When a comparison matters, keep it within the eyespan. A plain table, ruled lightly, often beats a chart:

| Transport        | Frames per second | Bytes on the pty |
|------------------|------------------:|-----------------:|
| Direct (base64)  |                 6 |        ~2 MB     |
| Temporary file   |               130 |        ~120 B    |
| Shared memory    |               143 |        ~100 B    |

And when the subject is a program, show the program:[^code]

```ts
const { svg } = render(`flowchart LR
  A[Markdown] --> B[Figure]`)
```

---

Above all else, show the data. *The rest is commentary.*

[^kitty]: The protocol was designed by Kovid Goyal for the kitty terminal and has since been adopted by Ghostty, WezTerm, Konsole and Rex.

[^margin]: Tufte's own books put notes in a wide margin. A terminal pane is rarely wide enough, so here they become endnotes.

[^slope]: After the slopegraph in *The Visual Display of Quantitative Information* (1983), p. 158. Values are as printed there.

[^minard]: Tufte calls it "probably the best statistical graphic ever drawn". Image: Wikimedia Commons, public domain.

[^code]: Code blocks keep a monospaced face and a faint wash, so they read as quotation rather than prose.

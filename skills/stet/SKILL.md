---
name: stet
description: Show a markdown plan, report or notes file to the user in a stet pane beside your own Rex pane, so they can read it typeset and send review quotes and comments back to you. Markdown only. Use when you have written or updated a markdown artifact the user should read or review (a plan, design doc, report, summary), when the user asks to "show", "open" or "review" a markdown (.md) file, when you receive a message starting with "[review FILE.md", and when the user asks you to write, draft or start a document, report, article or proposal, and when the user asks for a different look for stet's pages.
---

# stet: show markdown artifacts for review

`stet` shows a markdown file in a terminal pane, typeset as pages, and lets the
user send parts of it back to you. The typeset view is the only view, and
markdown is the only format it reads. It runs inside Rex panes only.

## Showing a file

Run this from your own pane once the file is written:

```sh
stet open path/to/plan.md            # split a stet pane to the right; keep focus here
stet open path/to/plan.md --focus    # same, and move focus to the stet pane
```

- `stet open` needs `REX_BLOCK`, which Rex sets in every pane. If it is unset, you
  are not in Rex: tell the user the file's path instead.
- There is one stet pane per agent pane. Running `stet open` again replaces it, so
  call it again after you rename the file or want to show a different one.
- stet reloads the file when it changes on disk, so you don't need to re-open after
  editing. Changed blocks get a mark in the right margin.
- Use `--focus` when the user is waiting to read the file now; leave it off when
  you're showing it in passing and still working.

Write for the reader: stet renders headings, lists, task lists, tables, code,
footnotes (as endnotes), mermaid diagrams and images. A first-line `# Title`
becomes the document title.

## Starting a document

When the user asks for a document as the thing they want ("start a doc on X",
"draft a proposal for Y"), work it out with them before you write prose:

1. Settle three things in the conversation, one question at a time: what the
   reader will do with the piece (look something up, carry out a task, or
   understand and decide); the question it answers, with your answer in one
   sentence; and whether that is one question or several.
2. Write the top layers only, and no body:
   - the title: your answer, as a claim and not a topic;
   - a byline, if there is one, as a line in italics under the title;
   - the abstract, one plain paragraph straight after: what the reader knows,
     what disturbs it, the question that raises, your answer and its reasons;
   - one `##` heading per reason (or per question, for several), each a full
     assertion: "Sidenotes fail on phones", not "Mobile".
3. Run `stet open` on it, say the skeleton is ready to review, and stop.
4. Revise the skeleton from the review messages until the user says it stands.
5. Then fill the sections one at a time. A new claim that turns up in a body
   goes up into a heading, or out.

For reference or how-to content, skip this and write the table or the steps.

A document that falls out of a task (a plan for work just asked for, a report
of what you found) gets no questions and no stop: write it whole, in the same
shape. If the user says to just write it, do that for any document.

stet sets the abstract apart and folds the body: tell the user `zM` shows the
top layers alone, `zR` opens them, and `Tab` opens one section.

## Writing a style

When the user asks for a different look for the pages (fonts, colours, numbering, rules), write a style: a Typst file that redefines parts of the built-in `house`.

1. Read `stet style show house` first. Its header lists the functions (one per kind of block), the values `colours`, `fonts`, `sizes`, `gaps`, `metrics` and `hairline`, and what `ctx` holds.
2. Write `$(stet style path)/NAME.typ`, starting `#import "house.typ": *`, and redefine only what was asked. Change a value before a function: `#let fonts = (heading: "Helvetica Neue")`, `#let colours = (light: (accent: "#005f5f"))`.
   stet carries Literata, ET Book (`"ETBembo"`), Libertinus Serif, New Computer Modern and DejaVu Sans Mono, so those work on any computer. For any other family give one of those after it, `(body: ("Iowan Old Style", "Literata"))`: the first family found is used.
3. To add to a function of house's, also `#import "house.typ" as house` and call that one inside yours: `#let title(ctx, body) = { house.title(ctx, body); line(length: 100%, stroke: 0.5pt + ctx.colours.rule) }`. A plain `title` there would call itself.
4. In a style `heading`, `list`, `table`, `figure` and `quote` are stet's functions; Typst's own are `std.heading` and so on. Every block is a page of its own, so Typst counters do not carry from one to the next: use the `number` stet passes.
5. Run `stet open --style NAME FILE` on a document that has the kinds of block the change touches. The pane follows each save of the style.
6. If the bar says `style NAME: LINE: MESSAGE`, the style is broken and the pages are house's: fix that line and save. A block that shows an error in place of its text is a function of the style failing for that block.
7. Tell the user how to make it the default: `style = "NAME"` in `~/.config/stet/config.toml`. Revise the style from their review.

Never edit the built-in styles, and never name a file `house.typ` or `tufte.typ`: stet ignores it.

## Review messages you will receive

When the user selects a block and quotes it, your prompt receives:

```
[review plan.md § Section heading]
> the quoted block, line by line
```

The user then types their own comment after it. Treat the quote as the part of
the file they mean.

Comments, questions and revision requests written inside stet, with `a` (comment, Tab for
question or revise) and `c` (revise), arrive as one line:

```
[review plan.md § Section heading] comment on "first 120 chars of the block…": the user's text
```

The kind is `comment`, `question` or `revise`. Answer questions; for `revise`,
edit the file (stet shows the change) and say briefly what you changed.

In both, a block that is under no heading, or is itself the heading, has the
tag without the section: `[review plan.md]`. The title counts as a heading.

Every review entry is also appended to `FILE.md.review.jsonl` next to the file,
one JSON object per line (`ts`, `file`, `kind`, `block`, `key`, `heading`,
`excerpt`, and for all but a quote `text`). The `kind` of a quote is `quote`.
Read it to catch up on review notes you didn't see in the conversation.

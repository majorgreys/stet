# A tour of stet

*This page came with stet. Nothing on it is yours, so try every key.*

stet shows a markdown file an agent wrote as a typeset page, and sends what you say about it back to the agent. This tour has one of each thing stet sets, and a key to try on each. Press `zM` to fold the page to its outline, and `zR` to open it again.[^layers]

## Move through the page as you would in vim

`j` and `k` scroll. `Ctrl-d` and `Ctrl-u` move half a page, `gg` goes to the top and `G` to the end. On a phone, swipe.

| Keys | What they do |
|---|---|
| `j` / `k` | scroll |
| `Ctrl-d` / `Ctrl-u` | half a page down or up |
| `gg` / `G` | the top, the end |
| `/` then `Enter` | search; `n` and `N` go on to the next match |
| `q` | quit |

## A block is what you select

`}` selects the next block and `{` the one before. A click or a tap selects the block under it. A bar in the left margin shows which block is selected. Try it on this list:

- [x] Select this list with `}`.
- [ ] Press `za` to fold this section, and `za` again to open it.
- [ ] Press `Esc` to clear the selection.

## One key sends a block to the agent

With an agent's pane beside this one, `Enter` puts the selected block into the agent's prompt, word for word, with the name of the file and the section above it. `a` writes a note on the block: a comment, a question or a request to revise. Every quote and note is also written to a file beside the document.

```sh
stet open plan.md     # an agent runs this, and stet opens beside it
stet skill setup      # teaches your agents to do that, and to read what comes back
```

This tour was opened with no agent, so there is nobody to answer. Open a plan from an agent's pane to see the reply: when the agent edits the file, stet shows the page again with the changed blocks marked.

## The page goes where your session goes

```mermaid
%% caption: The same page on the Mac and on the phone, and one way back to the agent.
flowchart LR
  A[Agent] -->|writes| F[plan.md]
  F --> S[stet]
  S -->|quote or note| A
  S --> M[Mac]
  S --> P[Phone]
```

Open this pane in Rex on a phone and the page is set again for its width, with a bar of buttons in place of the keys. The block you selected is still selected.

## Take it away as a PDF

`p` makes a PDF of the whole document and opens it on the device you are holding.

[^layers]: A page written in layers reads at three depths: the title, the headings, the body. An agent that has stet's skill writes its plans that way.

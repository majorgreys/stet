# Every Kind of Block

*A document for the pixel comparison, by nobody*

The abstract follows the title and the byline, and says in two sentences what the document is for. It is set unlike the paragraphs after it.

## A second-level heading

A paragraph with **bold**, *italic*, ***bold italic***, `inline code`, a [link](https://example.com/a), ~~struck text~~, a hard break\
after which the line starts again, and the path `src/render/a/deeply/nested/folder/of/modules/and/file_nam.rs` which is sixty characters long.[^one]

### A third-level heading

A plain paragraph under it, with a second note.[^two]

## TODO A heading still to do

## DONE A heading that is done

3. The list starts at three.
4. Its second item has a list inside:
   - a bullet
   - and another
5. The last item.

- [x] A task that is done
- [ ] A task that is not
- An item that is no task

> A quote has a first paragraph.
>
> And a second one, before a list:
>
> - one thing
> - another thing

> The epigraph is a quote that somebody is named for.
>
> — Somebody Named

```rust
fn main() {
    let n = 42; // a comment
    println!("the answer is {n}");
}
```

```
code with no language
    and an indented line
```

| Name    | Count | State  |
|---------|------:|:------:|
| alpha   |    12 | open   |
| beta    | 3,400 | closed |
| short   |     7 |

![A slopegraph, with a caption beneath it.](kinds.svg)

![](kinds.svg)

```mermaid
%% caption: A diagram with a caption.
flowchart LR
  A[Markdown] --> B{Kind}
  B -->|prose| C[Text]
  B -->|picture| D[Figure]
```

```mermaid
flowchart LR
  A[never closed
```

![A remote picture](https://example.com/picture.png)

---

The last paragraph, after the rule.

[^one]: The first note, with *italic* in it.

[^two]: The second note.

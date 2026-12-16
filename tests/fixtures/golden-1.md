# Release checklist for foo_bar

*A fixture for the Rust port · every block kind once*

Paragraph with **bold**, *italic*, `inline code`, ~~struck~~ text and a [link](https://example.com/docs).
The first claim has a note,[^a] and a soft line break sits just before this sentence.

A second paragraph cites the same note again[^a] and then a different one.[^second]

## Ordered work

3. The list starts at three.
4. The second item has `code` and **weight**.
5. The third item wraps
   onto a second source line.

### Tasks to do

- [x] Benchmark the old path
- [ ] Write the new path with *care*
- [ ] Ship it

| Name        | Count | Ratio  | Notes          |
|:------------|------:|:------:|----------------|
| alpha       |    12 |  0.50  | plain          |
| beta_gamma  | 1,024 |  0.25  | has `code`     |
| delta       |     3 |  1.00  | **bold** cell  |

```rust
fn main() {
    let total: u32 = (1..=10).sum();
    println!("{total}\t\"quoted\" \\ done");
}
```

```
plain code, no language
  indented line
```

> A callout with **emphasis** in it.
>
> Its second paragraph, with a note.[^second]

[^a]: The shared note, with *italics* and `code`.

[^second]: A note defined over
    two lines of source.

# Proposal

## Why

stet is a private repository (`majorgreys/stet`) with three releases. It is ready to be used by others, and the others are Rex's users: stet runs only in a Rex pane. Going public needs work that is not stet's behaviour:

- **Nothing shows what stet is.** The repository has no picture, and the phone, the part most worth showing, is not shown at all.
- **Nothing says why it is built as it is.** `ARCHITECTURE.md` describes the design (a markdown file as blocks, each block a row, each row images sent once) and ADR 0001 says why Rust and ratatui replaced TypeScript and OpenTUI. No document argues for the design itself against the other ways a terminal could show a typeset page.
- **The repository holds private details.** The author's local paths are in two probe logs and one spec; one commit carries an employer's address; the 151 commits have never been scanned.
- **A stranger cannot follow the README.** It does not say where Rex comes from, and its install line (`gh release download`) needs a logged-in `gh`.
- **Nothing shows that it builds.** There is no CI.

## What Changes

- **ADR 0002, "A page is rows of images"**: why stet cuts the document into blocks and typesets each as a row of its own, why a row has an id and a key, why images are sent once and placed with placeholders, why Typst, and what was weighed against each. The README gets a short "How it works" that leads to it and to `ARCHITECTURE.md`.
- **The README's first screen**: what stet is, a picture of the phone and one of the Mac (from 0.1.0), that it needs Rex with a link to Rex's docs for installing it (`https://www.superlogical.com/rex/docs`), and an install line that uses `curl`. A short "Contributing" section.
- **Scrub**: the local paths in the tree are replaced, and every commit and release binary is scanned.
- **CI**: one GitHub Actions workflow on macOS that runs `cargo test`.
- **The history is rewritten** before the repository is public, as the last step before it (Tahir, 14 Dec), and the docs' references to commits by hash are brought along.
- **The repository is made public**, by Tahir, and the install line is tried as a stranger would.
- **One post in Rex's Discord**, drafted here and posted by Tahir.

Out of scope:
- any change to what stet does: `phone-body-size` makes the phone readable and releases 0.1.0, and this change follows it;
- crates.io (`publish = false` stays), Homebrew, binaries for Linux or Intel Macs, terminals other than Rex;
- a launch outside Rex's channels, a website, a blog post;
- a process for contributions beyond the README's section: no templates, no code of conduct, no discussions;
- the report on the virtual crop (`probe/rex-report-virtual-crop.md`), which Tahir may post at the same time.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

None. stet's behaviour does not change (`skip_specs: true`). The edit to `openspec/specs/cli/spec.md` replaces a local path in a scenario with a neutral one and changes no requirement.

## Impact

- New: `docs/adr/0002-a-page-is-rows-of-images.md`, `docs/img/`, `.github/workflows/test.yml`.
- Changed: `README.md`, `ARCHITECTURE.md`, both `docs/adr/0001-*` files, `docs/roadmap.md`, `verify/README.md` (commit hashes), `probe/logs/2026-11-30/*.json`, `openspec/specs/cli/spec.md`.
- The repository's history, tags and releases: every commit hash changes, and local clones must be made again.
- GitHub: visibility, topics.
- Needs Tahir: the decisions of the rewrite, the pictures on the iPhone, the force-push, the visibility and the post.
- Depends on `phone-body-size` being merged and 0.1.0 built, and (until Tahir waived it for 0.1.0 on 16 Dec) on the phone meeting the targets that `measure-phone-remote` sets (Tahir, 14 Dec: reading on the phone away from the Mac is a priority of the first release). The version made public is the one that meets them, 0.1.0 or a later one.

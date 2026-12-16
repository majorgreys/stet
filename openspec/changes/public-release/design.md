# Design

## Context

- **What is there.** MIT `LICENSE`, `NOTICES.txt`, a long `README.md`, `ARCHITECTURE.md`, `docs/roadmap.md`, ADR 0001 and its supplement, nine OpenSpec specs and an archive of changes. GitHub has issues on, discussions off, no topics, and releases the three private releases, each with one binary for macOS on Apple Silicon.
- **What is private in the tree.** The author's home paths in `probe/logs/2026-11-30/phone-probe-on-phone.json`, `probe/logs/2026-11-30/phone-probe-on-mac.json` and `openspec/specs/cli/spec.md`.
- **What is private in the history.** All but one of the commits carry the author's own address, and one carries an employer's. Nothing else is known: no scan has been run.
- **Commits named by hash.** Ten places in `ARCHITECTURE.md`, the two ADR 0001 files, `docs/roadmap.md` and `verify/README.md` name a commit. A rewrite changes every hash; a squash removes the commits.
- **Where the reasons are today.** ADR 0001 has the move to Rust, ratatui and placeholders, with measurements. `ARCHITECTURE.md` has the design as it stands. The roadmap compares stet with `tdf` and `bookokrat`, which show PDF pages. The spike's design (`docs/spike-architecture.md`) is in the private history.
- **Rex.** The `rex` CLI's own skill gives `https://www.superlogical.com/rex/docs` as its docs. The roadmap records the versions stet was probed with (Mac 0.1.0-preview.37, iOS 0.1.1, Server & CLI 0.1.0-preview.25).

## Goals / Non-Goals

**Goals:**
- A Rex user who sees one post can tell what stet is from a picture, install it with one command and have it in a pane within minutes.
- A reader who wants to know why stet is built this way finds it in one document.
- Nothing private becomes public: no secret, no employer's address, no other person's details.

**Non-Goals:**
- Readers who do not use Rex.
- Keeping the old commit hashes, or the old clones working.
- Any promise about pull requests.

## Decisions

- **The reasons go in a second ADR, not in the README or `ARCHITECTURE.md`.** ADRs are where this repository records why; `ARCHITECTURE.md` says how it works now and is rewritten as that changes. ADR 0002 answers, each with what was weighed against it:
  - *why a page is blocks, each a row of its own*, and not whole pages as a PDF viewer shows them (`tdf`, `bookokrat`): a block is what the reader selects and sends to the agent, what an agent's edit changes, what a fold hides; only a changed block is typeset again; a page break means nothing in a pane that scrolls;
  - *why a row has an id and a key*: the id (the block as written) keeps the selection, the marks and the review file through a resize or a change of style; the key (the block and its look) lets the cache on disk never be invalidated;
  - *why images, and not the terminal's own text* (the text view of the TypeScript stet, dropped in ADR 0001): proportional type, tables, figures and diagrams, the same on the Mac and the phone;
  - *why each image is sent once and placed with placeholder cells*: scrolling moves text only (ADR 0001's measurements), and the budgets that follow from Rex's limits;
  - *why Typst, compiled in*: a typesetter that is a Rust library, with styles a user or an agent can write as files, and no install;
  - *why only Rex*: placeholders and the review path (`rex send`) both depend on it.

  The ADR is drafted from `ARCHITECTURE.md`, ADR 0001, the roadmap and the spike's design in the history. The reasons are Tahir's, so he reads the draft before it is merged and corrects what the sources got wrong. It is written before the rewrite, while the spike's design can still be read with `git show`.
- **The README leads with the phone.** The first picture is the typeset page on the iPhone with its bar of buttons, the second the Mac with an agent pane and stet beside it. Both are of 0.1.0, of a document that is stet's own (`sample/layered.md`, or this repository's roadmap), with no private path in Rex's title bar. They live in `docs/img/` as PNG. A recording is welcome and not needed.
- **Rex is linked, not explained.** The README names Rex, links to its docs for installing it and gives the versions stet was tested with (Tahir, 14 Dec). The task checks that the link opens for someone with no account, and picks the install page if the docs have one.
- **`curl` for the binary.** `curl -L -o ~/.local/bin/stet https://github.com/majorgreys/stet/releases/download/v0.1.0/stet`, then `chmod +x`. A file fetched with `curl` is not quarantined, as the README already says. *Instead of* `gh release download`, which needs a login.
- **CI runs the tests and nothing else.** One workflow, `macos-latest`, `cargo test --locked` and the vendored crate's own tests, on pushes to `main` and on pull requests. *Not* `verify/verify.sh` (it needs Rex), not the `--ignored` tests (the notices and the goldens' rewrite), not a release build. If a test needs something the runner lacks (a font, a tool), that test is fixed or marked, and the README says which tests CI runs.
- **The scan decides what the rewrite removes.** Every commit is scanned with a secret scanner and searched for home paths, hostnames, addresses and tokens; the three release binaries are searched too. The findings are sorted:
  - a secret: revoked first, then removed;
  - another person's name or address, an internal hostname or URL: removed;
  - the author's own home paths and project folder names: left, unless the rewrite is a squash, which drops them anyway.
- **The rewrite is last, done once, and prepared before it is pushed.** After `phone-body-size` and this change's other tasks are merged, the rewrite is made on a fresh clone, the tests are run on it, and Tahir is shown what it holds (the commit count, the authors, the scan run again). He approves the force-push. Then the docs' hashes are updated in one commit on top (or reworded to need none), tags are made again, and other clones are thrown away.
- **Three things about the rewrite are Tahir's and still open**; the task asks for them before it runs:
  - its shape: one squashed commit ("stet 0.1.0"), or the commits kept with authors and files rewritten (`git filter-repo`). A squash is simpler and removes everything at once, and loses the history ADR 0001 and the roadmap point into; keeping the commits keeps that record and needs every finding removed by rule;
  - the address the public commits carry: the author's own, or GitHub's noreply address;
  - the three private releases: deleted (the README then names 0.1.0 alone), or kept with their tags pointed at rewritten commits and their binaries, which hold a home path, left or removed.
- **Public is Tahir's switch.** Nothing here changes the visibility or posts anything. After the switch the README's install line is run from a shell with no GitHub credentials (`env -i`, or another machine).
- **Issues are open; pull requests are not promised.** The README says so in three lines, with how to run the tests.

## Risks / Trade-offs

- **A private detail is missed.** → Two passes (a scanner and a search), the tree and the history and the binaries, run again on the rewritten clone before the push; the switch comes only after.
- **The rewrite breaks a link.** The archive of OpenSpec changes and the roadmap name commits and files in the history. → Every seven-hex reference is listed before the rewrite and checked after it; with a squash each is reworded.
- **The pictures go stale.** → They are of the released binary and named for the version; the roadmap's release steps get a line to retake them when the page's look changes.
- **Rex's docs or builds are not open to all.** → The task checks the link without an account; if a reader needs an invitation, the README and the post say so in their first lines.
- **CI fails on a clean runner** for reasons of the runner. → Found before the repository is public, since Actions runs on private repositories too.
- **Issues arrive and nobody answers.** → Accepted; the README says what to expect.

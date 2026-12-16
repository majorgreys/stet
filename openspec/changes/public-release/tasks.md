# Tasks

Commits are titled `public-release X.Y: …` and end with the Co-Authored-By line of the agent that helped write them. Tasks 1–4 may be done in any order and before `phone-body-size` is finished, except 3.1's pictures. Tasks 5–7 come last, in order.

## 1. Why it is built this way

- [x] 1.1 `docs/adr/0002-a-page-is-rows-of-images.md`, in ADR 0001's form (status, date, context, decision, consequences), answering the six questions of this change's design, each with what was weighed against it. Its sources are `ARCHITECTURE.md`, ADR 0001 and its supplement, `docs/roadmap.md`, and the spike's design in the private history. It names no commit by hash. Test: every claim of a number or a limit is one the supplement, `probe/RESULTS.md` or the roadmap records, with a link. Its status is "proposed". Commit.
- [x] 1.2 Tahir reads the ADR in stet and sends back what is wrong or missing; the corrections are made and the status becomes "accepted". `ARCHITECTURE.md` links to it from "The big picture", and the README gets "How it works": one paragraph (file → blocks → rows → images sent once → quotes to the agent) with links to the ADRs and `ARCHITECTURE.md`. Commit.
- [x] 1.3 Tahir decided (16 December 2026) that the choice of Rust is not what a reader needs: the ADR on the rewrite is removed, "A page is rows of images" becomes ADR 0001 (`docs/adr/0001-a-page-is-rows-of-images.md`), and the old supplement is cut down to what that ADR rests on (`docs/adr/0001-evidence.md`: sent once against sent again, Rex's limits, Rex's behaviour). Where 1.1, 1.2, the proposal and the design say "ADR 0002", they mean this one. Test: no link in the README, `ARCHITECTURE.md`, the roadmap or `verify/README.md` points at a file that is gone. Commit.

## 2. Scrub the tree

- [x] 2.1 The home paths in `probe/logs/2026-11-30/phone-probe-on-phone.json`, `phone-probe-on-mac.json` and `openspec/specs/cli/spec.md` become neutral ones (`/Users/you/…`), with the logs still valid JSON and the scenario still meaning the same. Test: `git grep -n -e /Users/ -e lotus.yt -e datadoghq` over the tree prints only what is meant to be public (the licence's name is not a path); `python3 -m json.tool` reads both logs; `openspec validate --specs` passes if the CLI is there. Commit.
- [x] 2.2 Scan every commit and the three releases' binaries, and write the findings down for Tahir, sorted as the design sorts them (a secret; another person or an internal host; the author's own paths). The scanner (`gitleaks detect --log-opts=--all`, or the like) and a search of `git log -p --all` for home paths, hostnames, addresses and token shapes; `strings` on each release's `stet`. Nothing is removed in this task. The list goes to Tahir in the conversation, not into the repository. A secret found is revoked by Tahir at once.

## 3. The README and the repository

- [x] 3.1 (Done 16 Dec, with the demo plan in place of `sample/layered.md`; GitHub serves both files and its rendering of the README has both.) After 0.1.0 is built: Tahir takes the two pictures (the iPhone: `sample/layered.md` typeset, the bar of buttons showing; the Mac: an agent pane with stet beside it and a block selected), with no private path in a title bar. They go in `docs/img/` as `phone-0.1.0.png` and `mac-0.1.0.png`, the phone's scaled to no more than 1200 px high. Test: both show in GitHub's rendering of the README on a branch. Commit.
- [x] 3.2 (Done.) The README's first screen, in this order: what stet is (as now), the two pictures, "stet needs Rex" with the link to Rex's docs for installing it and the versions tested, the install line with `curl` for v0.1.0. The notes under the install line keep what still holds. A "Contributing" section before the licence: issues welcome, pull requests may wait or be declined, `cargo test`, and what `verify/verify.sh` needs. Test: the Rex link opens in a browser with no login (and the task says so if it does not); every relative link in the README resolves (`ls` each). Commit.
- [x] 3.3 (The first run on GitHub, of the pushed `stet 0.1.0`, passed both commands.) `.github/workflows/test.yml`: `macos-latest`, the stable toolchain, a cargo cache, `cargo test --locked` and the vendored crate's own (`-p ratatui-image --no-default-features --features crossterm --lib`), on pushes to `main` and on pull requests. Test: the workflow passes on a pushed branch of the private repository. A test that fails only on the runner is fixed or marked, with a line in the README's "Tests". The README gets the workflow's badge. Commit.
- [x] 3.4 (Set 16 Dec on the repository as made again; see 5.4.) `gh repo edit majorgreys/stet --add-topic rex --add-topic terminal --add-topic markdown --add-topic typst --add-topic tui --add-topic code-review`, after Tahir says yes. Test: `gh repo view --json repositoryTopics`.

## 4. The post

- [x] 4.1 A draft for Rex's Discord, given to Tahir in the conversation: one sentence on what stet is, the phone's picture, the install line, the link, and that it needs Rex. Not committed, and not posted by the agent.

## 5. The rewrite

- [x] 5.1 (Decided 15 Dec: one squashed commit, the public version 0.1.0 with what came before renamed and not numbered; GitHub's noreply address; the three private releases and their tags deleted; the commit says an agent helped write it.) Tahir decides, with 2.2's findings before him: the rewrite's shape (one squashed commit, or the commits kept and rewritten), the address the commits carry, and what becomes of the three private releases and their binaries.
- [x] 5.2 (Done 16 Dec on a scratchpad clone: one commit "stet 0.1.0" of 240 files, 2.7 MiB packed, one noreply address as author and committer, no tags; `cargo test --locked` passes from a clean build; gitleaks finds nothing in the commit or the tree; no document names a commit by hash. The clone is made again from the final tree before the push.) List every reference to a commit by hash (`git grep -n -E '`[0-9a-f]{7,}`'`, and the OpenSpec archive) with what it points to. With `phone-body-size` and tasks 1–4 merged, make the rewrite on a fresh clone in the scratchpad, as 5.1 decided. On it: `cargo test --locked` passes; `git log --format='%ae %ce' | sort -u` gives the one address; 2.2's scan, run again, finds nothing of its first two kinds. Show Tahir the result.
- [x] 5.3 (16 Dec: `main` on GitHub is the one commit; the three releases and their tags are deleted; there was no other branch; no reference needed a new hash; CI passed. The old history stays on Tahir's machine as `private/…` branches and tags.) Tahir approves; the rewritten `main` is force-pushed, the tags made again or deleted as 5.1 decided, and stale branches removed on GitHub. One commit on top updates each listed reference to its new hash, or rewords it to need none. Test: a fresh clone of the repository passes `cargo test --locked`; `gh release list` is as decided; CI passes on the new `main`. Other clones are thrown away and made again.
- [x] 5.4 (16 Dec) A force-push leaves the old commits on GitHub, open by their hashes, and the repository's Activity page lists those hashes; on a public repository anyone can read it. So the repository was deleted and made again under the same name, private: `main` and the tag `v0.1.0` pushed, the release made again with the same binary, the description corrected (no text view) and the topics set. Test: the old head of `main` and the commit that carried a private address do not open by hash; the Activity page has one entry, the creation of `main`; CI passes; the binary downloaded from the release prints `stet 0.1.0`.

## 6. Public

- [x] 5.9 The gate: the change `pdf-download` is applied and archived, so the release has the PDF key and button.
- [ ] 6.0 The gate: the latest dated run in `verify/phone/RESULTS.md` meets the targets written at its top, on every link measured. If it does not, this change waits.
- [ ] 6.1 Tahir makes `majorgreys/stet` public. Then, from a shell with no GitHub credentials (`env -i HOME=$(mktemp -d) PATH=/usr/bin:/bin sh`), the README's install line fetches the binary and `stet --version` prints `stet 0.1.0`; the README's pictures and links show on github.com signed out.

## 7. Announce

- [ ] 7.1 Tahir posts 4.1's draft in Rex's Discord. `docs/roadmap.md` records the public release and its date. Commit.

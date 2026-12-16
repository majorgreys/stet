#!/usr/bin/env python3
"""The two documents verify/phone.sh shows beside verify.sh's plan.md.

  make_docs.py DIR

writes DIR/report.md, a long plain report (about 3,000 words: prose, lists and
inline code under headings, as an agent's plan has), and DIR/figures.md, a page
heavy in figures (eight mermaid diagrams and four SVG charts, written beside it).

Both are made from a fixed seed, so every run measures the same pages, and
every paragraph differs from every other, so no block's images stand in for
another's. The words mean nothing; the page they set is an ordinary one.
"""
import random
import sys
from pathlib import Path

WORDS = """the a of to and in that is for it with as on was by this be are from or an at which
not have had but one all were when we there can more if no out so what up into than them
store session index cache page block image frame queue reader writer worker budget pane
migrate render typeset scroll select review quote note agent prompt change marker margin
column measure piece height width budget phone desktop terminal remote link latency byte
table schema query version record backup restore release branch commit test failure retry
before after during between under over first second last next whole partial single each
keeps moves sends reads writes waits holds drops splits joins checks shows hides opens closes
small large slow fast cold warm plain exact early late steady rough clear narrow""".split()

NOUNS = "store session index cache page block image frame queue reader writer worker pane".split()
CODE = ["sessions.json", "store.migrate()", "PRAGMA user_version", "--dry-run", "src/store.rs",
        "STET_BUDGET_ONE", "rex send", "SELECT count(*)", "write_all", "Cargo.lock", "idle"]


def sentence(rng, lo=8, hi=22):
    n = rng.randint(lo, hi)
    words = [rng.choice(WORDS) for _ in range(n)]
    if rng.random() < 0.35:
        words[rng.randrange(1, n)] = "`%s`" % rng.choice(CODE)
    if rng.random() < 0.15:
        i = rng.randrange(1, n)
        words[i] = "**%s**" % words[i].strip("`")
    text = " ".join(words)
    return text[0].upper() + text[1:] + "."


def paragraph(rng):
    return " ".join(sentence(rng) for _ in range(rng.randint(3, 6)))


def title(rng, n=3):
    words = [rng.choice(NOUNS)] + [rng.choice(WORDS) for _ in range(n)]
    return " ".join(words).capitalize()


def report(rng):
    out = ["# %s" % title(rng, 4), "", "*%s*" % sentence(rng, 8, 12), "", paragraph(rng), ""]
    words = 0
    section = 0
    while words < 3000:
        section += 1
        out += ["## %s" % title(rng), ""]
        for _ in range(rng.randint(2, 4)):
            kind = rng.random()
            if kind < 0.6:
                out += [paragraph(rng), ""]
            elif kind < 0.85:
                out += ["- %s" % sentence(rng, 6, 16) for _ in range(rng.randint(3, 6))] + [""]
            else:
                out += ["%d. %s" % (i + 1, sentence(rng, 6, 14)) for i in range(rng.randint(3, 5))] + [""]
        if section % 3 == 0:
            out += ["### %s" % title(rng, 2), "", paragraph(rng), ""]
        words = sum(len(line.split()) for line in out)
    return "\n".join(out)


def flowchart(rng, n, direction):
    ids = [chr(ord("A") + i) for i in range(n)]
    lines = ["flowchart %s" % direction]
    for i, node in enumerate(ids):
        label = "%s %s" % (rng.choice(NOUNS), rng.choice(WORDS))
        shape = ("[%s]", "{%s}", "[(%s)]")[i % 3] % label
        if i == 0:
            lines.append("  %s%s" % (node, shape))
        else:
            lines.append("  %s --> %s%s" % (ids[rng.randrange(0, i)], node, shape))
    return lines


def sequence(rng, n):
    who = ["Reader", "Phone", "Rex", "Stet", "Agent"]
    lines = ["sequenceDiagram"] + ["  participant %s" % w for w in who]
    for _ in range(n):
        a, b = rng.sample(who, 2)
        lines.append("  %s->>%s: %s %s" % (a, b, rng.choice(WORDS), rng.choice(NOUNS)))
    return lines


def chart(rng, bars):
    """An SVG bar chart, 640 x 360: flat colour and fine lines, as figures have."""
    w, h, pad = 640, 360, 40
    parts = ['<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 %d %d" width="%d" height="%d">' % (w, h, w, h),
             '<rect width="%d" height="%d" fill="#fbfaf6"/>' % (w, h)]
    for i in range(6):
        y = pad + i * (h - 2 * pad) / 5
        parts.append('<line x1="%d" y1="%.1f" x2="%d" y2="%.1f" stroke="#c9c4b8" stroke-width="1"/>' % (pad, y, w - pad, y))
    step = (w - 2 * pad) / bars
    for i in range(bars):
        height = rng.randint(30, h - 2 * pad)
        colour = ("#3d6b8c", "#a5402d", "#5d7a3a", "#8a6d1f")[i % 4]
        parts.append('<rect x="%.1f" y="%d" width="%.1f" height="%d" fill="%s"/>'
                     % (pad + i * step + step * 0.15, h - pad - height, step * 0.7, height, colour))
    parts.append("</svg>")
    return "\n".join(parts)


def figures(rng, out):
    md = ["# %s" % title(rng, 4), "", paragraph(rng), ""]
    diagrams = [flowchart(rng, 6, "LR"), flowchart(rng, 9, "TD"), sequence(rng, 6), flowchart(rng, 12, "LR"),
                flowchart(rng, 7, "TD"), sequence(rng, 9), flowchart(rng, 14, "TD"), flowchart(rng, 8, "LR")]
    charts = 0
    for i, lines in enumerate(diagrams):
        md += ["## %s" % title(rng), "", sentence(rng), "", "```mermaid",
               "%%%% caption: %s" % sentence(rng, 6, 12)] + lines + ["```", ""]
        if i % 2 == 1:
            charts += 1
            name = "chart-%d.svg" % charts
            (out / name).write_text(chart(rng, 6 + 3 * charts))
            md += ["![%s](%s)" % (sentence(rng, 6, 12), name), "", paragraph(rng), ""]
    return "\n".join(md)


def main():
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    out = Path(sys.argv[1])
    out.mkdir(parents=True, exist_ok=True)
    (out / "report.md").write_text(report(random.Random(20261214)) + "\n")
    (out / "figures.md").write_text(figures(random.Random(20261215), out) + "\n")


if __name__ == "__main__":
    main()

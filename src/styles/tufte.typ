// tufte.typ: the look stet had before it had styles. House's typography, in the
// colours of a Tufte handout: an off-white page, near-black text, one earthy accent.
#import "house.typ": *

#let colours = (
  light: (
    page: "#fffff8",
    text: "#111111",
    muted: "#6b6b63",
    line: "#2b2b2b",
    surface: "#f3f2e8",
    accent: "#8a3324",
    rule: "#e4e2d8",
    keyword: "#8f96ed",
    call: "#e679b4",
    string: "#1eb787",
    number: "#dba924",
    comment: "#5d5d5d",
  ),
  dark: (
    page: "#151515",
    text: "#dddddd",
    muted: "#8f8f88",
    line: "#cfcfcf",
    surface: "#222220",
    accent: "#e0a080",
    rule: "#333331",
    keyword: "#8f96ed",
    call: "#e679b4",
    string: "#1eb787",
    number: "#dba924",
    comment: "#808080",
  ),
)

// the code and the diagrams as stet drew them, without the outline
#let hairline = (code: false, diagram: false)

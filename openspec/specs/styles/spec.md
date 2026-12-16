# styles Specification

## Purpose

A style says how stet's pages look: the colours, the fonts, the sizes, the gaps, and how each kind of block is drawn. It is a Typst file. This capability covers which style a pane uses, the two built-in styles, the user's own styles and fonts, what stet does with a style that is unknown or broken, and how an open pane follows a saved change.

## Requirements

### Requirement: The style is chosen by flag, environment, config file, then house
stet SHALL use the style named by the first of these that gives a name that is not empty: `--style NAME`, the environment variable `STET_STYLE` as it was when the pane started, `style = "NAME"` in `config.toml` of the config folder, and else `house`.

#### Scenario: The flag goes before the environment and the config file
- **WHEN** a pane is started with `--style tufte`, `STET_STYLE` is `nope` and `config.toml` has `style = "house"`
- **THEN** the pages are drawn in `tufte`

#### Scenario: The config file decides when nothing else names a style
- **WHEN** no `--style` is given, `STET_STYLE` is unset and `config.toml` has `style = "tufte"`
- **THEN** the pages are drawn in `tufte`

#### Scenario: An empty value counts as unset
- **WHEN** `--style` and `STET_STYLE` are both the empty string and `config.toml` has `style = "tufte"`
- **THEN** the pages are drawn in `tufte`

#### Scenario: Nothing names a style
- **WHEN** there is no `--style`, no `STET_STYLE` and no `config.toml`
- **THEN** the pages are drawn in `house`

### Requirement: The config folder is under XDG_CONFIG_HOME or ~/.config
stet SHALL take its config folder as `$XDG_CONFIG_HOME/stet` when `XDG_CONFIG_HOME` is an absolute path, and else as `~/.config/stet`. The user's styles are in its `styles` folder, the user's fonts in its `fonts` folder, and the config file is its `config.toml`.

#### Scenario: XDG_CONFIG_HOME is set
- **WHEN** `XDG_CONFIG_HOME` is `/x`
- **THEN** styles are looked for in `/x/stet/styles`, fonts in `/x/stet/fonts`, and the config file is `/x/stet/config.toml`

#### Scenario: XDG_CONFIG_HOME is empty or relative
- **WHEN** `XDG_CONFIG_HOME` is unset, empty or not an absolute path
- **THEN** the config folder is `~/.config/stet`

### Requirement: house and tufte are built in
stet SHALL carry two styles in its binary: `house`, the default, and `tufte`. Both give a light and a dark set of twelve colours (`page text muted line surface accent rule keyword call string number comment`), and the page's mode chooses the set. `tufte` imports house and redefines only `colours` and `hairline`, so its blocks have the sizes of house's.

#### Scenario: house's colours
- **WHEN** a page is drawn in `house`
- **THEN** the light page is `#fbf7f0` with text `#000000` and accent `#a0132f`
- **AND** the dark page is `#0d0e1c` with text `#ffffff` and accent `#b6a0ff`

#### Scenario: tufte's colours
- **WHEN** a page is drawn in `tufte`
- **THEN** the light page is `#fffff8` with accent `#8a3324`
- **AND** the dark page is `#151515` with accent `#e0a080`

#### Scenario: The same document in both
- **WHEN** one document is drawn in `house` and in `tufte` at the same settings
- **THEN** each block's image has the same size in both

### Requirement: house sets its sizes as factors of the text's size
`house` SHALL set the body's line height at 1.4 times the body size (`sizes.line`; 1.35 when the page is compact, `sizes.line-compact`), and code at 0.78 of the size of the text it is in (`sizes.code`), each rounded to whole px.

#### Scenario: The default body size
- **WHEN** a page is drawn in `house` at a body size of 18 px, not compact
- **THEN** the body's lines are 25 px high
- **AND** a code block's text is 14 px

### Requirement: A style's colours reach the code, the diagrams and the pane
stet SHALL take the colours of code tokens and of mermaid diagrams from the active style's colours for the page's mode, and SHALL draw the selection bar, a selected heading's fold mark and the lit `outline` in the bar in the style's `accent` for that mode.

#### Scenario: A style with another accent
- **WHEN** a pane is opened in a style whose `colours` give `accent: "#123456"` for both modes
- **THEN** the selection bar is drawn in `#123456`

#### Scenario: The style changes while the pane is open
- **WHEN** the pane goes from `house` to `tufte`
- **THEN** the selection bar takes tufte's accent

### Requirement: A user's style is NAME.typ in the styles folder
stet SHALL find a style that is neither `house` nor `tufte` as the file `NAME.typ` in the styles folder. A name is letters, digits, `-` and `_` only, so a name is never a path.

#### Scenario: A style of the user's
- **WHEN** `styles/mine.typ` holds `#import "house.typ": *` and a `colours` with a new light accent, and the pane is started with `--style mine`
- **THEN** the pages are drawn in `mine`, with that accent, and the bar says nothing of the style

#### Scenario: A name that is a path
- **WHEN** the style named is `../x`, `a/b` or `house.typ`
- **THEN** no file is read for it, and it is treated as a name that is no style

### Requirement: A name that is no style gives house and a message
When the style named is not built in and is no file of the styles folder, stet SHALL draw the pages in `house` and say `no style NAME: using house` in the bar, as a message and not as a lasting error.

#### Scenario: An unknown name
- **WHEN** a pane is started with `--style nope` and there is no `styles/nope.typ`
- **THEN** the pages are house's and the bar says `no style nope: using house`
- **AND** after the status has timed out the bar shows its key hints again

#### Scenario: The style's file is taken away while the pane is open
- **WHEN** a pane shows the user's style `mine` and `styles/mine.typ` is deleted
- **THEN** the pages are typeset again in `house` and the bar says `no style mine: using house`
- **AND** when the file is put back as it was, the pages are in `mine` again

### Requirement: house.typ and tufte.typ always mean the built-in styles
stet SHALL never read a file named `house.typ` or `tufte.typ` from the styles folder: the names `house` and `tufte`, and `"house.typ"` and `"tufte.typ"` in a style's `import`, always mean the built-in files. stet SHALL say `styles/NAME.typ is ignored: NAME is built in` in the bar when it has nothing else to say of the style.

#### Scenario: A user file named house.typ
- **WHEN** the styles folder holds a `house.typ` of the user's and the pane uses `house`
- **THEN** the pages are the built-in house's
- **AND** the bar says `styles/house.typ is ignored: house is built in`

#### Scenario: A user style imports house beside such a file
- **WHEN** `styles/mine.typ` starts `#import "house.typ": *` and the styles folder also holds a `house.typ` of the user's
- **THEN** `mine` gets the built-in house's values and functions

#### Scenario: There is something else to say
- **WHEN** the styles folder holds a `house.typ` of the user's and the style named is unknown
- **THEN** the bar says `no style NAME: using house` and nothing of the ignored file

### Requirement: A style's values are laid over house's key by key
A style MAY redefine the values `colours`, `fonts`, `sizes`, `gaps`, `metrics` and `hairline`. stet SHALL lay each over house's value key by key, so a key the style leaves out keeps house's value, and SHALL give the result to every function of the style, the ones it inherits from house included.

#### Scenario: One colour of one mode
- **WHEN** a style has `#let colours = (light: (accent: "#123456"))`
- **THEN** the light accent is `#123456`, every other light colour is house's, and all the dark colours are house's

#### Scenario: A redefined value reaches inherited functions
- **WHEN** a style redefines only the light `text` colour
- **THEN** the title and the headings, which house's functions draw, are in that colour

#### Scenario: A font for the headings only
- **WHEN** a style has `#let fonts = (heading: "DejaVu Sans Mono")`
- **THEN** the title and the headings are set in that family, and paragraphs are drawn as in house

#### Scenario: A family without metrics
- **WHEN** a style names a family for which `metrics` has no entry, such as `New Computer Modern`
- **THEN** the family is measured by Typst and the text sets in line boxes of the same height as house's

### Requirement: A redefined function draws every block of its kind
Each kind of block is drawn by one function of the style, which takes `ctx` first (`title`, `heading`, `paragraph`, `list`, `task-list`, `quote`, `code`, `table`, `figure`, `diagram`, `note` and the rest listed in the header of the house style). stet SHALL call the active style's function wherever that kind is drawn, also inside another block and where house draws one kind through another.

#### Scenario: A new paragraph
- **WHEN** a style redefines `paragraph`
- **THEN** the abstract, and the paragraphs inside list items, quotes and table cells, are drawn by it

#### Scenario: A new figure
- **WHEN** a style redefines `figure`
- **THEN** a mermaid diagram, which house's `diagram` draws through `figure`, is drawn by it

#### Scenario: A new task-list
- **WHEN** a style redefines `task-list`
- **THEN** a list with no tasks in it is drawn by it too

#### Scenario: Adding to a function of house's
- **WHEN** a style imports house a second time with `#import "house.typ" as house` and its `title` calls `house.title(ctx, body)` and then draws a line
- **THEN** the title is house's with the line under it, and the other blocks are drawn as in house

### Requirement: The style's files are those it read when it was loaded
stet SHALL draw every page from the bytes of the style's files as they were when the style was loaded. A file in the style's folder that the style did not read when it was loaded SHALL NOT be read for a page: the block that asks for it shows an error that names the file.

#### Scenario: A file read at the top of the style
- **WHEN** a style imports `lib.typ` beside it at the top of its file
- **THEN** the pages are drawn with it, also if the files on disk are spoilt before a page is typeset

#### Scenario: A file read only for some pages
- **WHEN** a style's `heading` imports `extra.typ` only when `ctx.dark` is true, and the pane is dark
- **THEN** the headings show an error saying `extra.typ` `was not read when the style was loaded`
- **AND** the other blocks are drawn in the style

### Requirement: A style that cannot draw anything is not used
stet SHALL try a style when it loads it. If the style's file cannot be read or does not compile (a syntax error, a missing import, a value of the wrong type), a colour is not `#` and six hex digits, no kind of block can be drawn with it, or a try runs over 2 seconds, the style is broken: stet SHALL draw the pages in `house`. stet SHALL NOT exit over a style.

#### Scenario: A syntax error
- **WHEN** line 3 of `styles/mine.typ` has an unclosed delimiter
- **THEN** the pages are house's and the bar's message starts `style mine: 3: `

#### Scenario: A colour that is not #rrggbb
- **WHEN** a style gives `accent: "red"`, `"#fff"` or `"#12345g"`
- **THEN** the style is broken with the message `colour accent is not #rrggbb: "red"` (or the value given)

#### Scenario: A value of the wrong type
- **WHEN** `styles/bad.typ` has `#let fonts = (heading: 3)`
- **THEN** the bar says `style bad: panicked with: fonts.heading must be a string or an array of strings`

#### Scenario: A style that draws no kind of block
- **WHEN** a style does not import house and defines only `setup`
- **THEN** the style is broken and the pages are house's

#### Scenario: A style that imports a package
- **WHEN** `styles/mine.typ` imports a Typst package (`@preview/…`) at its top
- **THEN** the style is broken: the pages are house's and the bar has a message that starts `style mine: `

#### Scenario: A style that takes too long
- **WHEN** trying a style is not over after 2 seconds
- **THEN** the style is broken with the message `took too long`

### Requirement: The bar says where and why a style is broken
For a broken style stet SHALL say `style NAME: LINE: MESSAGE` in the bar, where LINE is the line of the style's own file and MESSAGE is Typst's on one line; `style NAME: FILE:LINE: MESSAGE` when the error is in a file the style imports, FILE relative to the style's folder; and `style NAME: MESSAGE` when no line of the user's files is known. A line of the built-in files is never shown.

#### Scenario: An error in the style's own file
- **WHEN** `styles/mine.typ` has a syntax error on line 3
- **THEN** the bar's message starts `style mine: 3: ` and has no line break in it

#### Scenario: An error in an imported file
- **WHEN** `styles/mine.typ` imports `lib/rules.typ`, which has a syntax error on line 2
- **THEN** the bar's message starts `style mine: lib/rules.typ:2: `

#### Scenario: A missing import
- **WHEN** line 1 of `styles/gone.typ` imports `nowhere.typ`, which does not exist
- **THEN** the bar's message starts `style gone: 1: `

### Requirement: A broken style's message stays until the style is mended
stet SHALL keep a broken style's message in the bar for as long as the style is broken. Another status shows over it for its 3 seconds and then gives the bar back. The message SHALL go as soon as a style that is not broken is in use.

#### Scenario: The message outlasts a status
- **WHEN** a style is broken and 4 seconds pass
- **THEN** the bar still shows the style's message
- **AND** a later status such as `search wrapped` shows in its place and, once it has timed out, the style's message is back

#### Scenario: Broken another way
- **WHEN** a broken style is saved with a different error
- **THEN** the bar shows the new error

#### Scenario: Mended
- **WHEN** the broken style's file is fixed and saved
- **THEN** the pages are typeset in that style, with no restart, and the message leaves the bar at once

#### Scenario: Another style is chosen
- **WHEN** the style in use is broken and the choice changes to `tufte`
- **THEN** the pages are tufte's and the message leaves the bar

### Requirement: A function that fails for some blocks does not break the style
A style in which at least one kind of block can be drawn SHALL be used. A block whose function fails, or makes more than one page of the block, shows the error in place of its text, and the other blocks are drawn in the style.

#### Scenario: One function fails
- **WHEN** a style's `heading` fails for every heading and nothing else in the style does
- **THEN** the style is used and is not reported as broken in the bar

#### Scenario: A function that breaks the page
- **WHEN** a style's `rule` is `pagebreak()`
- **THEN** the style is used and is not reported as broken in the bar

### Requirement: An open pane follows the config folder
While a pane runs, stet SHALL watch its config folder. When anything under `styles` or `fonts`, or `config.toml`, is saved, added or deleted, stet SHALL choose and load the style again without a key press, and typeset the pages again only if the style, its files or its fonts are not what they were. Other files of the config folder are not followed.

#### Scenario: A style is saved with a change
- **WHEN** the style in use is saved with new content
- **THEN** the pages are typeset again in the new state of the style

#### Scenario: A save that changes nothing
- **WHEN** the style's file is saved with the same content
- **THEN** nothing is typeset again

#### Scenario: A file the style imports is saved
- **WHEN** a file the style imports is saved with a change
- **THEN** the pages are typeset again

#### Scenario: The config file names another style
- **WHEN** a pane started without `--style` and without `STET_STYLE` shows `house`, and `config.toml` is saved with `style = "tufte"`
- **THEN** the pages are typeset again in `tufte`

#### Scenario: The flag still decides
- **WHEN** a pane was started with `--style house` and `config.toml` is saved with `style = "tufte"`
- **THEN** the pages stay house's

#### Scenario: The variable still goes first
- **WHEN** a pane was started with `STET_STYLE=house` and no `--style`, and `config.toml` is saved with `style = "tufte"`
- **THEN** the pages stay house's

#### Scenario: A half-written save
- **WHEN** the style in use is caught empty or cut off in the middle
- **THEN** the pages are house's and the bar says `style NAME: …`
- **AND** the next whole save brings the style back, and the bar no longer shows the message

#### Scenario: Another file in the config folder
- **WHEN** `notes.txt` is written beside `config.toml`
- **THEN** the style is not loaded again

### Requirement: Each state of a style has its own images
stet SHALL name a block's images by the style's files and fonts among the rest, so no image made in one state of a style is shown in another, and a style that is back in an earlier state gets the image names it had then.

#### Scenario: Back to an earlier state
- **WHEN** a style is saved broken, the pages go to house, and the style is then saved as it was before
- **THEN** every block has the image name it had before the style broke

#### Scenario: Another style
- **WHEN** the pane goes from `house` to `tufte`
- **THEN** every block gets a new image name, and the selection and the marks stay on the same blocks

### Requirement: The config folder watch starts with the pane
stet SHALL start the watch when the pane starts, on the config folder as it is then. A `styles` or `fonts` folder that is a link to a folder elsewhere SHALL be followed there. If the config folder does not exist when the pane starts, that pane watches nothing and stet does not make the folder.

#### Scenario: The styles folder is a link
- **WHEN** `styles` is a symbolic link to a folder elsewhere and a style is saved in that folder
- **THEN** the open pane loads the style again

#### Scenario: No config folder
- **WHEN** a pane starts and the config folder does not exist
- **THEN** styles made afterwards are not followed by that pane; a new pane follows them

### Requirement: stet carries five font families
stet SHALL have these families for a style to name on any computer, with no file and no installed font: `Libertinus Serif`, `DejaVu Sans Mono`, `New Computer Modern`, `Literata`, and ET Book under the family name `ETBembo`. house sets body and headings in `Libertinus Serif` and code in `DejaVu Sans Mono`.

#### Scenario: A style names Literata or ETBembo
- **WHEN** a style sets `fonts` to `Literata` or `ETBembo`, and there is no fonts folder
- **THEN** the text is set in that family, bold and italic included, and no `font not found` line is logged

### Requirement: Fonts in the fonts folder and the system's fonts can be named
A user's style MAY name a family of a font file in the `fonts` folder of the config folder. stet SHALL load the system's installed fonts when the style names a family that is neither carried by stet nor in the fonts folder, and when a block to typeset has a character outside the ranges stet's own fonts cover. A change in the fonts folder counts as a change of the style.

#### Scenario: A font in the folder
- **WHEN** a font file for a family is in the fonts folder and a style names that family
- **THEN** the family is found without the system's fonts

#### Scenario: A family stet does not carry
- **WHEN** a style names a family that is neither carried nor in the fonts folder
- **THEN** its pages are typeset with the system's fonts loaded as well

#### Scenario: A style that names only carried families
- **WHEN** a style names no family beyond those stet carries
- **THEN** the system's fonts are not loaded for the style

#### Scenario: A document with Chinese text
- **WHEN** a paragraph to typeset has Chinese text and the style is `house`
- **THEN** the page is typeset with the system's fonts loaded as well

#### Scenario: A file is added to the fonts folder
- **WHEN** a file is added to the fonts folder while a pane shows a user's style
- **THEN** the style counts as changed and the pages are typeset again

### Requirement: An unknown family falls back
When a style names a family that no font is found for, stet SHALL still use the style: Typst sets the text in the next family the style names, or in a face it has.

#### Scenario: A family nobody has
- **WHEN** a style has `#let fonts = (heading: "No Such Face")`
- **THEN** the style is not broken and the headings are drawn in another face

### Requirement: Text takes a hairline outline of embolden px
When the page's `embolden` setting is above 0, house's functions SHALL draw text with an outline of that many px in the text's own colour, in both built-in styles. When it is 0 no outline is drawn.

#### Scenario: The default
- **WHEN** `embolden` is 0.3 and a paragraph is drawn in `house` or in `tufte`
- **THEN** its glyphs have an outline of 0.3 px in their fill colour

#### Scenario: Off
- **WHEN** `embolden` is 0
- **THEN** text, code and diagram labels have no outline in any style

### Requirement: hairline says whether code and diagram labels take the outline
The style's value `hairline = (code: …, diagram: …)` SHALL decide, when `embolden` is above 0, whether code is outlined, each token in its own colour, and whether a mermaid diagram's labels are outlined, each in its own fill or in the text colour where it names none. `house` has both true and `tufte` has both false.

#### Scenario: Code in house
- **WHEN** a code block is drawn in `house` with `embolden` above 0
- **THEN** each token has an outline in that token's colour

#### Scenario: Code in tufte
- **WHEN** a code block is drawn in `tufte`
- **THEN** the code has no outline

#### Scenario: A diagram in house
- **WHEN** a mermaid diagram is drawn in `house` with `embolden` above 0
- **THEN** each label has an outline of `embolden` px of the page in the label's fill colour

#### Scenario: A style turns one off
- **WHEN** a style that starts from house has `#let hairline = (diagram: false)`
- **THEN** diagram labels have no outline and code still has

#### Scenario: A value that is not true or false
- **WHEN** a style has `#let hairline = (code: 1)`
- **THEN** the style is broken

### Requirement: A diagram's labels are in the style's body fonts
stet SHALL draw a mermaid diagram's labels in the families of the style's `fonts.body`, in the order the style gives them.

#### Scenario: house
- **WHEN** a diagram is drawn in `house`
- **THEN** its labels name the family `Libertinus Serif`

#### Scenario: A style with two body families
- **WHEN** a style has `#let fonts = (body: ("Literata", "Libertinus Serif"))`
- **THEN** the diagram's labels name `Literata, Libertinus Serif`

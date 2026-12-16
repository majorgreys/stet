# Spec Delta

## RENAMED Requirements

- FROM: `### Requirement: STET_BYTES names a file that gets one line per frame`
- TO: `### Requirement: STET_BYTES names a file that gets a line per frame`

## MODIFIED Requirements

### Requirement: STET_BYTES names a file that gets a line per frame
stet SHALL write a line per frame it draws to the file `STET_BYTES` names, started afresh when stet takes the terminal: `frame N bytes B transmits T ms M write W made K again A`: its number from 1, bytes written, images sent, time in ms, time writing to the terminal in µs, images made, and those of them made again. Bytes written between frames count to the later one. Without the variable, with an empty value, or when the file cannot be made, nothing is written.

#### Scenario: Frames are counted
- **WHEN** stet is run with `STET_BYTES=/tmp/stet.bytes` and draws its first frame
- **THEN** `/tmp/stet.bytes` has a line that starts `frame 1 bytes `

#### Scenario: A frame says its write time and the images it made
- **WHEN** stet is run with `STET_BYTES` set and draws a frame that makes two images
- **THEN** the frame's line ends `write W made 2 again A`, W a whole number and A at most 2

## ADDED Requirements

### Requirement: STET_BYTES gets a line for every image made
stet SHALL write `piece NAME ID bytes D sent S decode Td pad Tp encode Te zlib Tz base64 Tb again G` to `STET_BYTES` for each image it makes, before the line of the frame that makes it. NAME is the piece (`KEY-N`, the bar's too), ID its kitty id, D its decoded bytes (w × h × 4), S its transmission's bytes, times in µs (`zlib` and `base64` are part of `encode`), G 1 when NAME was made before at the same width and cell size, else 0.

#### Scenario: An image is made before it is drawn
- **WHEN** a piece comes within a screen of the screen and its image is made, and a later frame draws it
- **THEN** its `piece` line comes before the line of the frame that made it, and the frame that draws it counts it in `transmits`, under the same ID

#### Scenario: A piece deleted and made again
- **WHEN** a piece's image is deleted to keep under `STET_BUDGET_ALL`, and the reader scrolls back to it
- **THEN** its second `piece` line says `again 1`, under a new ID

#### Scenario: A new cell size is not again
- **WHEN** the cell size changes and the pieces on the screen are made anew
- **THEN** their `piece` lines say `again 0`

#### Scenario: A frame that makes nothing
- **WHEN** a frame makes no image
- **THEN** no `piece` line comes before its line, and it ends `made 0 again 0`

### Requirement: STET_BYTES ends with a total when stet is quit
stet SHALL write `total frames F made P sent T unsent U again A decode Td pad Tp encode Te zlib Tz base64 Tb write Tw` as the file's last line when it is quit. F is the frames, P the images made, T the images sent, U those deleted without being sent, A those made again; each time is summed over the `piece` lines, and `write` over the `frame` lines, in µs. A stet that is killed or ends in a panic writes no total.

#### Scenario: stet is quit
- **WHEN** stet is run with `STET_BYTES` set, scrolls, and is quit with `q`
- **THEN** the file's last line starts `total frames `, its `frames` is the number of `frame` lines, its `made` the number of `piece` lines, and its `sent` the sum of the frames' `transmits`

#### Scenario: stet is killed
- **WHEN** stet is run with `STET_BYTES` set and is killed
- **THEN** the file has no `total` line

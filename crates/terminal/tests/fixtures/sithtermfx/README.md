# Terminal fixtures

These capture and expected output pairs come from the Apache-2.0 licensed SithTermFX repository at tag `v1.2.7`, commit `8b02de38b7c6396f1af2558b0b00477cfb9a2871`. The original files live under `sithtermfx-core/src/test/resources/testData/`. The test harness performs the same newline normalization as the Java fixture harness.

The replay matrix compares full screen text, final cursor, alternate-screen
state, cursor and keypad modes, keypad Up bytes and protocol replies for all
16 upstream vttest captures and both Midnight Commander captures. It also
compares the Xterm Midnight Commander color samples from `EmulatorTest`.
The pinned Java core runs both Xterm and VT100. Rust feeds the corresponding
profiles as a single buffer, in seven-byte blocks and one byte at a time.
The character-set capture includes DEL (`0x7f`) cells in the Java result.
The Rust comparison expects blanks at those positions because its VT parser
discards DEL as a control byte. The upstream fixtures retain their original bytes.

The supplemental identity case also compares Xterm, all six DEC VT profiles,
Sun CDE, SCO ANSI, and DEC CTERM on the same synthetic stream. It checks DEC
graphics, cursor position and report, device identities for primary and
secondary queries, and independent cursor and keypad modes. Secondary device
queries with a nonzero parameter produce no reply in this case.

`sco-sun-keys.tsv` compares SCO ANSI and Sun CDE function and navigation keys
with the pinned key encoder. It checks Shift, Control, and Alt, plus Home
and End after the host enables or resets application keypad mode. Rows
contain the terminal name, keypad state, key, modifier flags, and reply hex.

`legacy-keypad-arrows.tsv` records all Shift, Control, and Alt combinations
for the four keypad arrows on HP, TeleVideo, and Wyse. Its two sets identify
profiles with ANSI keypad bytes and profiles with native keypad bytes.
Alt adds an escape byte. Shift and Control leave the underlying sequence
intact on all three platform variants of the Java encoder.

`legacy-navigation-keys.tsv` captures the eight HP, TeleVideo, and Wyse
profiles at startup. It covers ordinary arrows, Home, End, Insert, Delete,
Page Up, Page Down, Enter, Tab, Backspace, and F1–F24. Each row has a terminal
name, a key, and eight comma-separated values in Shift/Alt/Control bit-mask
order. A dash represents an unbound key. Windows and Linux share one
column. A fourth column overrides it for macOS when the bytes differ.
The Java fixture regenerates these rows from a fresh encoder for each chord
with `-Ddec.reference.record=true`. Escape and keypad input are outside this
capture.

The ANSI keypad replay covers the four keypad arrows and all eight Shift,
Control, and Alt combinations across the ten ANSI profiles. It exercises
both keypad modes with both ordinary cursor modes. The Java check uses the
three platform encoder configurations. The Rust check exercises the parser
and also covers eight-bit CSI and SS3 where the profile supports them.

The ANSI Home and End replay distinguishes the factory keymap from an
explicit DECKPAM or DECKPNM selection. It verifies every Shift, Control,
and Alt combination before and after the selection. The Java test also
replays the actual escape sequences through the pinned emulator. The Rust
test exercises the same mode transitions with both control widths where
supported.

The ANSI navigation and function-key matrix checks ordinary arrows, Insert,
Delete, Page Up, Page Down and F1–F12. It covers both cursor modes and every
Shift, Control, and Alt combination. Java checks the three platform encoder
configurations with fresh encoders for each chord. The native Rust checks
cover the host's exact horizontal-arrow bindings and supported eight-bit
controls.

`ansi-unknown-charset.tsv` records fallback from an unknown single-byte
94-character set designation to ASCII in G0 through G3. Each row gives
the case name, affected slot, input hex and visible text captured from the
pinned Java core. The Java test uses the upstream VtEmulatorTest's
Shift Out setting for the G1 cases and restores that property afterward.
The G0/G1 cases cover all ten ANSI profiles. G2/G3 cover the eight profiles
with four graphic sets. The Rust test checks whole and partitioned input,
including whether the other designated slots retain their mapping.

`ansi-newline-keys.tsv` covers Return and Backspace across all ten ANSI
profiles. Each row has an incremental host sequence in hex (or a dash for
startup), followed by Return and Backspace bytes in Shift/Alt/Control
bit-mask order. ANSI mode 20 changes Return from CR to CR LF. DEC mode 1039
controls the Alt prefix for Return, and Alt+Backspace always sends ESC DEL.

The raw `dec-tabs.bin` stream covers horizontal tabulation on all ten ANSI
parser profiles. It checks styled blank suffixes, preservation
of text and styled spaces on a repeated tab, custom and cleared tab stops,
the last-column fallback, cursor position reports, and pending right-margin
wrap. `dec-tabs.expected.txt` records glyphs, inverse and underline flags,
the final cursor, and the reply bytes. Rust feeds the input whole, in
seven-byte blocks and one byte at a time. The capture does not use VT420/520
horizontal scrolling margins, which the Rust profiles support separately.

`dec-tab-clear-parameters.bin` checks Tab Clear with leading empty fields,
an explicit zero before a later mode, an omitted mode, an unsupported mode,
and all fields empty. The pinned Java core's tab destinations, underlined
padding and cursor reports distinguish clearing all stops, clearing the
current stop and keeping the existing stops.

`ansi-tab-stop-resize.tsv` covers the first column hidden by a width
reduction and the virtual cursor immediately after a full line. Each row
contains the case name, initial, intermediate and final widths, setup
bytes in hex, and one-based tab destinations at the last two widths.
The intermediate grid has six rows so a height-only resize is also
covered. A tab still stops within the visible grid. Widening reveals a
stop saved at the first hidden column and restores defaults in newly
visible columns. Clear All also clears a pending virtual stop.
Replay with `DecTabReferenceReplayTest#tabStopsTrackTheFirstHiddenColumnAcrossResize`
against the pinned Java core.

`ansi-osc-title.tsv` records each OSC body and the resulting title. The
cases cover canonical selectors, signed and zero-padded numbers, a title
followed by a second argument, invalid numbers and a missing title field.
Run `DecTabReferenceReplayTest#oscTitleUsesItsNumericCommand` against the
pinned Java core. The Rust title tests feed the same cases across three
chunk sizes and verify strict filtering with Windows-1252 separately.

`ansi-osc-hyperlink.tsv` records each OSC terminator, command body and
the link target expected on the following cell. The cases cover signed
and zero-padded selectors, URI semicolons, ignored commands and explicit
link closure. Run `DecTabReferenceReplayTest#oscHyperlinksUseTheirNumericCommand`
against the pinned Java core. Rust replays the stream at three chunk
sizes and tests strict VT220 link filtering separately.

`dec-csi-tab-movement.bin` checks incoming `CSI I` and `CSI Z` at ordinary
columns with custom stops and at a pending wrap. The ten ANSI profiles
leave the cursor in place for those sequences. A horizontal tab byte still
moves to the custom stop and writes underlined spaces. A separate Rust
test covers CSI tab movement with its horizontal margin extension active.

`dec-soft-reset-tabs.bin` clears the default tab stops, sets custom stops
at columns 4 and 12, and checks that horizontal tab uses them after a soft
reset. The capture compares the two printed cells and the cursor report.

`dec-soft-reset-state.bin` and `dec-hard-reset-state.bin` reset from the
alternate page. Both return home on a cleared primary page and retain the
saved cursor, its inverse rendition, and the customized tab stops. Only
the soft reset preserves primary scrollback. A separate Rust test covers
its explicit horizontal margins and DECSCL settings.

`dec-backward-motion.bin` covers Backspace and `CSI Ps D` on the ten ANSI
profiles. Immediately after filling a row, the first step moves from the
virtual cursor to the last column. Further steps count from that column.
The capture checks the cursor reports and characters overwritten after
each move. Rust replays the input whole, in seven-byte blocks and one byte
at a time.

`xterm-reverse-wrap.tsv` records 17 byte-stream exchanges with Fedora
ARM64 XTerm 411 at 12 columns by 5 rows. Each row has a case name, hex input
and hex replies. It covers mode 45, pending wrap, Backspace and Cursor
Left across automatically wrapped rows, hard row boundaries, vertical
margins, autowrap, and reset and mode reporting. The Java harness
separately records its unconditional Backspace across a hard row boundary
for this comparison. Rust's Xterm profile follows the native XTerm
reference for mode 45.
[XTerm control sequences](https://invisible-island.net/xterm/ctlseqs/ctlseqs.html)

`xterm-extended-reverse-wrap.tsv` records 20 streams from native Fedora
ARM64 XTerm 411 at the same grid size. It covers mode 1045 across hard
line boundaries and the vertical and horizontal margins, autowrap
gating, counts from a pending wrap, independent mode 45 and 1045
reports, and private mode save and restore through both resets.

`xterm-private-mode-save.tsv` covers 90 exchanges with Fedora ARM64
XTerm 411 at the same grid size. Each row has a case name, hex input and
hex replies. The cases cover selective XTSAVE and XTRESTORE, ordinary
mode values through resets, alternate-page aliases, cursor save and
restore, mouse tracking and coordinate formats, and bracketed paste
nesting. The replay sets the configured cursor blink preference to the
reference default and initializes mode 1039 before its cases.

`xterm-sgr-stack.tsv` records 22 input and reply pairs from Fedora ARM64
XTerm 411 at the same grid size. Its VT220 and VT420 settings produced
the same replies. Each row gives the case, hex input and hex replies.
The cases cover full and selective rendition saves, color selectors,
the push and pop aliases, resets, alternate-screen changes and stack
overflow. The device status strings observe the rendition after each pop.

`xterm-sgr-report.tsv` records 35 input and reply pairs from Fedora ARM64
XTerm 411 at the same grid size with VT420 conformance. Each row gives
the case, hex input and hex replies. The cases cover common graphic
rendition, Xterm's origin and clipping rules, blank and wide cells,
alternate pages, and the difference between basic bold colors and
the literal indices selected by extended SGR.

`xterm-double-underline.tsv` records 25 streams from native Fedora ARM64
XTerm 411 at the same grid size with VT420 conformance. The cases compare
SGR 4 and SGR 21, selected-field restores, cursor save and presentation
reports, both terminal resets and rectangular rendition replies.

`xterm-rectangle-attributes.tsv` records XTerm 411 on Fedora ARM64 at
VT420 conformance in a 12-by-5 grid. Each row gives the case, hex input
and hex replies. These cases distinguish stream and rectangle extent,
conceal and its reset, independent underline attributes, and palette
indices retained when a cell's bold attribute changes.

`xterm-rectangle-cells.tsv` records XTerm 411 on Fedora ARM64 in a
12-by-5 UTF-8 grid at VT420 conformance. Its columns are the case,
hex input, UTF-8 cell contents in hex and hex replies. The reference
reads individual cell checksums, treating a blank or wide continuation
as a space. One reply writes the default foreground as `3-1` alongside
an explicit background. The fixture normalizes that invalid selector
to the default foreground in the initial SGR 0. Checks cover origin
margins, fill defaults and graphic sets, overlapping and clipped copies,
protection, rendition and wide characters across both rectangle edges.

`xterm-rectangle-extent.tsv` records XTerm 411 at VT420 conformance in
a 12-by-5 UTF-8 grid. The hex replies cover initialized and undrawn
cells, origin margins, wide-glyph halves, omitted rendition parameters,
and the DECSACE status value across resets and alternate screens.
The general soft-reset tests retain the pinned Java screen and mouse
contract. The extent itself follows the Xterm reply on both resets.

`xterm-column-edits.tsv` records 36 native Fedora ARM64 XTerm 411 cases
at VT420 conformance in a 12-by-5 UTF-8 grid. The columns are case, hex
input, UTF-8 cell contents in hex and hex replies. Each case reads
individual cell checksums and treats blank cells and wide continuations
as spaces. The cases cover DECIC and DECDC defaults and counts, cursor
and scrolling margins, origin-relative cursor reports, erased colors,
wide glyphs cut by the edit, and pending wrap.

`xterm-horizontal-index.tsv` records 35 native Fedora ARM64 XTerm 411
cases at VT420 conformance in the same grid and format. The cases show
how DECBI and DECFI move the cursor on either side of the scrolling
margins, when they shift columns, and how they handle pending wrap,
reverse wrap, origin mode, colors and wide glyphs.

`decst8c-tab-stops.tsv` contains native Fedora ARM64 XTerm 411 cursor
reports at 26 columns by 5 rows with the reference set to VT520 or
VT420. Each row gives the reference profile, case, hex input and hex
replies. The streams cover cleared and custom stops, cursor retention,
parameter forms, alternate pages and VT100 conformance. The VT420
streams also check the Rust Xterm profile. The separate VT520 resize
case uses DEC's conformance rule that values 62 through 65 select the
native level on a VT520.
[DECST8C reference](https://vt100.net/dec/ek-vt520-rm.pdf#page=303) ·
[DECSCL reference](https://vt100.net/dec/ek-vt520-rm.pdf#page=276)

`dec-tab-state.tsv` records tab stop state exchanges at the same grid
size from native Fedora ARM64 XTerm 411. The VT320, VT420 and VT520
captures matched byte for byte. The VT220 capture records its earlier
conformance behavior. A hyphen represents an empty reply in these
presentation-state fixtures. The Rust replay checks DEC tab stop reports,
restores, malformed and cancelled payloads, and subsequent tab motion.
A separate test round trips the complete 1,024-column grid in UTF-8 C1
mode and exercises the strict filter and payload limit.
[DECTABSR reference](https://vt100.net/dec/ek-vt520-rm.pdf#page=311) ·
[DECRSPS reference](https://vt100.net/dec/ek-vt520-rm.pdf#page=270)

`dec-cursor-state.tsv` records cursor information reports and restores
from the same native XTerm build and grid. The VT320, VT420 and VT520
captures matched byte for byte with the G0–G3 sets explicitly initialized
to ASCII. The replay covers position, rendition, protection, pending
wrap, origin mode, single and locking shifts, and cancelled or partial
restores. The VT220 capture records its earlier conformance behavior.
A DEC-specific Rust test verifies the default supplemental sets,
Latin-1's 96-character designation, concealment, UTF-8 C1 framing and
strict escape filtering.
[Cursor information report](https://vt100.net/mirror/mds-199909/cd3/term/vt510rmb.pdf#page=150) ·
[VT300 rendition flags](https://vt100.net/dec/ek-vt3xx-hr-002.pdf#page=58)

`dec-cursor-left-right-parameters.bin` checks CUF (`CSI C`) and CUB (`CSI D`)
with omitted, explicit zero, and leading-empty counts. The ten ANSI profiles
use the first numeric count, including when several counts are supplied. The
capture checks cursor reports and overwrites after moving from a pending wrap.

`dec-relative-position.bin` checks incoming HPR (`CSI a`) and VPR (`CSI e`)
at ordinary positions and at a pending wrap. The ten ANSI profiles keep
their position for those sequences and still move for CUF (`CSI C`) and
CUD (`CSI B`). A separate Rust test checks HPR and VPR while its horizontal
margin extension is active.

`dec-vertical-motion.bin` checks the pending wrap after a full row followed
by line feed, vertical tab, form feed, index, or reverse index. The next
character wraps from the new row. With automatic newline enabled, line
feed also returns to the first column, and the character stays on that row.
The capture checks the screen and reports after each operation.

`dec-cursor-up-down-wrap.bin` checks that CUU (`CSI A`) and CUD (`CSI B`)
keep a pending wrap. The reports and the next printable character cover
both autowrap settings. `dec-cursor-up-down-bounds.bin` checks that each
command clamps at the corresponding physical screen edge with origin mode
off, or the corresponding scroll margin with origin mode on. VPA sets the
cursor outside the region to exercise the directional clamp. The capture
also checks omitted, explicit zero, and leading-empty counts. Rust retains
its existing cursor movement rules while horizontal margins are active.

`dec-origin-mode-cursor.bin` toggles DECOM (`CSI ? 6 h` and `CSI ? 6 l`)
at a pending wrap and at ordinary columns. The ten ANSI profiles retain the
cursor in both cases. The fixture checks cursor reports, the next printable
character's wrap, and CUP coordinates under each origin setting.

`dec-origin-mode-write.bin` leaves the cursor above or below a partial
scrolling region when DECOM is set. A report immediately after the mode
change still returns the physical position. The top margin applies after
any pending wrap when printing above the region. A write below the
region keeps its physical row. The capture checks both autowrap
settings, a line feed before printing, the resulting cells and their
rendition.

`ansi-explicit-line-wrap.tsv` covers the soft-wrap metadata after vertical
cursor movement. Each row records a case name, input bytes in hex, the
soft-wrap flags for a 16 × 5 grid, and the screen, rendition and cursor
capture in hex. The cases include cursor reports before a write, explicit
line steps, Index and Reverse Index, a pending wrap, tab padding in origin
mode, and Kitty placements with and without cursor movement. Rust runs the
text and tab cases on all ten ANSI profiles and the Kitty cases on Xterm.
The pinned Java replay uses the same streams and enables Kitty on its test
display. Regenerate the capture with
`-Dtest=DecTabReferenceReplayTest#writesAfterExplicitMotionRetirePreviousSoftWraps`
and `-Ddec.reference.record=true`.

`ansi-display-alignment.tsv` covers DECCOLM and DECALN at 16, 80 and 132
columns with five rows. Each row gives the case name, width, input bytes in
hex and the Java capture in hex. The capture records cursor positions,
terminal replies, visible cells, rendition, soft-wrap flags and scrollback.
DECCOLM covers both modes, their margin reset, the pending cursor wrap and
the current grid size. DECALN covers the fill pattern, the next print after
a pending wrap, rendition, history and the primary page after leaving the
alternate page. Rust replays each case on all ten ANSI profiles with one-byte
chunks, seven-byte chunks and the complete stream. Regenerate the capture
with `-Dtest=DecTabReferenceReplayTest#screenAlignmentAndColumnModeMatchTheReference`
and `-Ddec.reference.record=true`.

`dec-absolute-row.bin` compares CUP and VPA with origin mode active. CUP
uses the scrolling region's origin. VPA uses the physical row and preserves
the column, including the pending wrap after a full-width line. The capture
checks all three printed markers and the final cursor.

`dec-absolute-column.bin` checks CHA, HPA, CNL, and CPL with origin mode
active. The reference applies the top margin to the current row, or the row
after a line step, and limits the result to the bottom margin. The capture
checks the four moves, the bottom limit, and a physical column address
after origin mode is disabled.

`ansi-supplementary-cursor.tsv` records eight UTF-8 input streams and
the corresponding cursor replies on the ten ANSI profiles. Cursor
addressing and backward motion skip the second cell of a supplementary
character toward its leading cell. Cursor Forward and a tab stop skip
forward. A forward step at the right edge can leave a virtual column
for the next write to wrap. A wide BMP character remains addressable in
both columns. The replay covers Index, vertical movement, physical row
addressing and restoring a saved column after writing a glyph over it.
Regenerate with `-Dtest=DecTabReferenceReplayTest#cursorMotionAroundSupplementaryCharacters`
and `-Ddec.reference.record=true`.

`dec-cursor-position-parameters.bin` covers empty fields in Cursor Next
Line, Cursor Preceding Line, column and row addressing, and both forms of
two-coordinate addressing. The capture checks the first two numeric values,
the effects of explicit zero and omitted operands, and a pending wrap carried
across a row address. `dec-scroll-region-parameters.bin` verifies that two
numeric margins still take effect with empty fields between and before
them. The capture checks origin-mode cursor reports, Index and Reverse
Index, and restoring the full region with both margins omitted.

`dec-line-edit-columns.bin`, `dec-line-edit-wrap.bin`, and
`dec-line-edit-bounds.bin` cover Insert Lines and Delete Lines on all ten ANSI
profiles. The edits leave the cursor column and pending wrap intact. They
operate from the cursor through the bottom scroll margin, including when
the cursor is above the top margin. Edits below the bottom margin are
ignored. An omitted count edits one line and an explicit zero edits none.
The pending-wrap capture checks the cursor report after the first printable
character following each edit.
`dec-line-edit-parameters.bin` checks that leading semicolons before the
first count are skipped, an explicit zero takes precedence over later
parameters, and a carriage return inside CSI executes without consuming the
line edit or changing its count.

`ansi-sgr-empty-parameters.bin` compares text and per-cell inverse and
underline attributes across the ten ANSI profiles. Empty semicolon
fields before a later SGR operand are skipped. Explicit zero and the
final empty field reset the rendition. An empty command resets it too.
The Rust color regression covers sparse RGB operands together with
colon-delimited color and underline subparameters.

`ansi-sgr-malformed-colors.bin` covers recovery after unsupported color
selectors, incomplete RGB components and out-of-range values. The ten ANSI
profiles preserve, set or reset the remaining rendition attributes as the
pinned core does. The capture checks that valid color operands are consumed
and records the cursor position and its report. The Rust display color test
checks the retained colors and the default index for an omitted operand.

`dec-scroll-parameters.bin` exercises Scroll Up and Scroll Down (`CSI S` and
`CSI T`). The capture compares an omitted count, an explicit zero, and counts
after leading empty fields. It checks cursor reports, styled lines moved to
scrollback, and scrolling within a region that starts below the top row. A
separate Rust test covers scrolling with horizontal margins active.

`dec-resize-margins.bin` is replayed after width growth, height growth and
height shrink on the ten ANSI profiles. The test sets a scrolling region
before resizing. It checks that the top margin stays on its row, the bottom
margin stays one row above the bottom of the grid, and indexing at that
margin scrolls only the region.

The height-only replay shrinks a six-row grid to four with the cursor above
populated lower rows. It checks which rows move into history when the bottom
row is blank and when it contains text. On growth back to six rows, both
replays keep the displaced rows in scrollback, append blank rows and retain
the cursor position from the smaller grid. A second Rust test verifies
height growth after normal scrolling in all 19 byte-stream profiles.

`ansi-width-resize.tsv` records the new width and height, source rows,
expected history and screen rows, and one-based cursor row. Pipes separate
rows in the text fields. Every case starts with width ten and the cursor at
row two, column three. The shared checks narrow and widen the grid, keep
interior blank rows before later text, and trim trailing blank overflow.

`legacy-resize.tsv` compares resizing on the six Wyse and TeleVideo
profiles. Each row lists the case and profile group, the initial and final
grid sizes, the resize route, and the input and follow-up bytes in hex.
A dash denotes an empty follow-up. The reference captures cursor position,
history order and every visible row. The cases cover height shrink, width
reflow, retention of valid scroll regions, and native Wyse 80/132-column
commands. The pinned native-widen capture omits one glyph at the old wrap
boundary. `legacy-resize-rust.expected.txt` preserves the complete input
line and is shared by the three Wyse profiles for that case.

`dec-single-row-region.bin` sets both ANSI scrolling margins to the same
in-grid row. Index and reverse index clear only that row, with the cursor
staying on it. The capture checks cursor reports and the surrounding rows.

`dec-erase-display.bin` exercises `CSI 2 J` on the ten ANSI parser profiles.
The capture compares archived rows and their styles, the retained blank row
between text, the cursor reports before and after the alternate screen, and
the first output written to the cleared primary page. A second erase on the
empty page checks that it adds no rows to scrollback.

`dec-partial-erase-display.bin` exercises `CSI 0 J` with one row below the
cursor and `CSI 1 J` on the first and second rows. Erasing down retains the
last row, including across a pending wrap. Erasing up clears only the
first-row prefix when the cursor is on the first row, and clears the full
current row when a preceding row exists. The capture checks cursor reports
and retained scrollback as well as the resulting display.

`dec-erase-saved-lines.bin` exercises `CSI 3 J` with scrollback, a restricted
scroll region, and a pending wrap. The ten ANSI profiles clear the visible
rows and history while retaining the cursor and pending wrap. Separate Rust
tests cover the pinned alternate page isolation and the one-row case, where
the visible text stays in place.

`dec-erase-right-margin.bin` checks `CSI 0 K` and `CSI 0 J` after writing the
last column of a full-width row. Both retain the last character and pending
wrap, and `CSI 0 J` clears the following rows. A later mid-row `CSI 0 K`
confirms that erasing from an ordinary cursor column still removes text.

`dec-erase-parameters.bin` compares the first numeric mode of Erase in
Line and Erase in Display after leading empty fields. It verifies
that an explicit zero takes precedence over a later mode and that an
unsupported mode leaves the row intact. The capture checks the cursor
reports, rows archived by whole-display erase and text left after
erase above the cursor. `dec-erase-saved-lines-parameters.bin` applies
the same parameter form to mode 3 with scrollback and a pending wrap.

`dec-character-edit-right-margin.bin` sends ICH, DCH, and ECH after filling
three full-width rows. Each edit leaves the last visible cell and pending
wrap intact. The capture checks the cursor report after the next printable
character wraps for each command.

`dec-character-edit-last-column.bin` addresses the final physical column
with CUP before each of those commands. The three edits clear the addressed
cell on all ten ANSI profiles, including VT100 and VT102. A separate Rust
test covers the explicit DEC conformance downgrade, which the pinned Java
core does not implement.

`dec-character-edit-parameters.bin` compares ICH, DCH, and ECH with an
omitted count, an explicit zero, and the first numeric count after leading
empty fields. The capture checks cursor reports and rendition on characters
that move or remain in place. A separate Rust test covers these edits with
horizontal margins active.

`dec-autowrap-toggle.bin` fills a row with inverse video while autowrap is
disabled, then prints underlined text from the first column of the same row.
After filling a second row, enabling autowrap keeps the pending wrap and
the next character starts the following row. The capture checks both cursor
reports and the cell attributes on all ten ANSI profiles.

`dec-cursor-report-wrap.bin` queries `CSI 6 n` at a pending wrap and at an
explicitly addressed last column. It repeats the query with autowrap disabled,
after enabling it, and after the next character wraps. A pending wrap reports
column 17 on the 16-column grid. `dec-cursor-report-origin.bin` exercises the
same distinction with DECOM and a vertical scrolling region. The replies
report the physical row in both origin modes.

`dec-device-status.bin` mixes standard `CSI 5 n` and `CSI 6 n` requests
with DEC private status and cursor queries. The ten ANSI profiles reply only
to the standard queries, including when wrap is pending. Rust separately
checks its private cursor reply while horizontal margin mode is active.
`dec-device-status-parameters.bin` checks that empty fields before the first
numeric parameter are skipped, an explicit zero prevents a reply, and a
carriage return inside the request is applied before reporting the cursor.

`ansi-conformance.bin` exercises `ESC SP L`, `ESC SP M`, and `ESC SP N`
on the ten ANSI parser profiles. All three restore ASCII in G0 and select it
for GL. Levels 1 and 2 designate DEC Supplemental in G1, while level 3 keeps
the previous G1 designation. The capture also checks that these selectors
preserve inverse rendition, cursor and keypad modes, and the grid size.
Rust replays the bytes whole, in seven-byte blocks, and one byte at a time
with both normal and strict terminal policy. A separate raw-byte case checks
GR selection and eight-bit DEC replies, and verifies that the non-ANSI
parsers retain their existing handling of these bytes.

`ansi-alternate-pages.tsv` supplies hex bytes for ten checkpoints on the
same terminal session. The ten ANSI profiles open a fresh page with `CSI ? 47 h`
or `CSI ? 1047 h`, retain text and inverse rendition on a repeated set, and
restore the primary page and its history on reset. The fixture also switches
between the two selectors. It positions text explicitly so the comparison
covers page contents independently of cursor handling.

`dec-alternate-cursor.bin` checks the live cursor across mode 47 and 1047
transitions, including repeated and mixed selectors. It compares the virtual
right column in the cursor reports, the next character with autowrap enabled
and disabled, and inverse rendition after returning to the primary page.

`dec-alternate-saved-cursor.bin` checks that 1049, 1048, and DECSC/DECRC
use one saved cursor across the primary and alternate pages. It covers mixed
page selectors, repeated 1049 set and reset, saved style, and a pending wrap.
Rust separately checks that the cursor saved on entering the alternate page
follows reflow of the hidden primary page until a later save replaces it.

`ansi-charset-designations.tsv` records the rendered printable ASCII range
for 20 designators on the ten ANSI profiles. Each case replaces the existing
DEC Special Graphics designation. It covers both standard-character ROM
selectors, national replacement sets and both DEC Special Graphics
designators. The Java output contains Ô at the Finnish reverse-solidus
position and ASCII for the French Canadian `9` and Norwegian/Danish grave
accent designators. Rust checks DEC's Ö and the documented national aliases.

A separate replay checks DEC Supplemental Graphic (`%5`) in G0 through
G3. It covers left and right locking shifts, single shifts, and downgrade
to VT100 conformance followed by return to the native profile. The
designation applies at DEC conformance level three and higher.
[DEC VT100/132 character set selections](https://vt100.net/dec/ek-vt1ac-ug-002.pdf#page=63) · [DEC VT330/340 graphic set selection](https://vt100.net/dec/ek-vt3xx-hr-002.pdf#page=32) · [DEC VT520 character set designators](https://vt100.net/dec/ek-vt520-rm.pdf#page=352)

`ansi-single-shifts.tsv` records the case, input bytes in hex, pinned Java
glyphs, and expected Rust glyphs. The eight profiles with four graphic
sets compare locking shifts, ordinary single shifts and saved designations.
DEC Save Cursor preserves the active GL and GR mappings and any pending
SS2 or SS3. In the pinned Java core, saving with a pending shift consumes
it and stores the temporary mapping as GL. Restoring an unshifted save
also leaves a later shift pending in Java. Rust checks DEC's one-character
shift and clearing behavior. Separate Rust regressions cover the default
right-hand set after a restore before any save, eight-bit selectors, and
an explicit downgrade to VT100.
[DEC VT330/340 Programmer Pocket Guide](https://vt100.net/dec/ek-vt3xx-hr-002.pdf) · [DEC VT520/VT525 Programmer Information](https://vt100.net/dec/ek-vt520-rm.pdf)

`ansi-window-queries.tsv` records the grid dimensions, measurement state,
request hex and reply hex for seven cases on all ten ANSI profiles. A dash
indicates no reply. The pinned Java display uses a 9-by-18-pixel cell when
metrics are present. Rust uses the supplied physical area and reports the
same dimensions when that area equals the cell size times the grid. The
corresponding Rust resize regression keeps the cell report and invalidates
the old area until a new measurement arrives.

`ansi-remote-resize.tsv` records the profile, case number, input hex,
final grid as columns by rows, and reply hex for eleven streams on each
of the ten ANSI profiles. Each capture starts at 20 columns and eight
rows. It covers omitted and explicit zero dimensions, empty parameter
fields, the five-column and two-row minimum, and size reports between
multiple resize requests. Rust checks the capture at three input chunk
sizes. Separate coverage verifies the pane limit, eight-bit controls,
and fixed-grid emulation.
[Pinned window operations](https://github.com/chardonnay/SithTermFX/blob/8b02de38b7c6396f1af2558b0b00477cfb9a2871/sithtermfx-core/src/main/java/com/sithtermfx/core/emulator/SithEmulator.java#L559-L582)

`ansi-attribute-queries.tsv` records eleven primary and secondary device
attribute requests and the expected number of profile-identity replies for
Java and Rust. Both keep an explicit zero before later parameters. Rust
uses the documented zero or omitted parameter for primary requests. The
pinned Java core also replies to nonzero primary requests. Rust tests
window and identity queries with both seven-bit and eight-bit controls.
[DEC VT520/VT525 Programmer Information](https://vt100.net/dec/ek-vt520-rm.pdf) · [XTerm control sequences](https://invisible-island.net/xterm/ctlseqs/ctlseqs.html)

`ansi-mode-queries.tsv` records six request streams, the pinned Java
reply and the expected Rust replies by profile. A dash indicates silence.
The streams cover default and changed modes, alternate-page and keypad
selectors, reset, leading empty fields, unknown numeric modes, and the
existing mouse and clipboard reports. Java only replies to the clipboard
queries. Rust checks the documented ANSI and DEC private mode reports on
Xterm and DEC conformance level 3 and above. Rust also verifies eight-bit
reports and that changing the conformance level updates query support.
Strict clipboard filtering keeps the private clipboard query silent.
[DEC mode reports](https://vt100.net/dec/ek-vt520-rm.pdf) · [XTerm control sequences](https://invisible-island.net/xterm/ctlseqs/ctlseqs.html)

`ansi-mouse-reports.tsv` contains 408 cases shared by the ten ANSI profiles.
The columns are host mode bytes in hex, the pointer action, the modifier
mask, zero-based column and row, captured Java report bytes and the expected
Rust result. A dash means no report and an equals sign in the last column
means the Rust and Java bytes agree. The two wheel labels refer to button
codes 64 and 65.

The explicit Rust results preserve the xterm motion bit and modifiers
when no button is held. Classic and UTF-8 reports suppress coordinates
beyond their respective one-based limits of 223 and 2015. The Java
capture records a replacement byte past the classic limit and a
three-byte coordinate past the UTF-8 limit.
[Pinned mouse encoding](https://github.com/chardonnay/SithTermFX/blob/8b02de38b7c6396f1af2558b0b00477cfb9a2871/sithtermfx-core/src/main/java/com/sithtermfx/core/model/SithTerminal.java#L880-L1004) · [xterm mouse encoding](https://invisible-island.net/xterm/ctlseqs/ctlseqs.html#h3-Extended-coordinates)

To re-record the first six columns, copy `MouseReferenceCaptureTest.java`
into the same temporary Java test directory used below. Run the Maven
command with `-Dtest=MouseReferenceCaptureTest` and
`-Dkortty.capture="$TMPDIR/mouse-reference.tsv"`. Compare the first six
columns with the existing fixture before updating the captured bytes.

The upstream `VtEmulatorTest` methods lack `@Test`, so run the supplemental
Java tests against a temporary archive of the pin. The window-title stack
replay in `VtReferenceReplayTest` and `tests/title.rs` covers nested titles,
empty operands, icon-only operations and omitted selectors in all ten ANSI
profiles. Set `SITHTERMFX_CHECKOUT` and `JDK17_HOME` before running these
commands from the Rust workspace root on macOS or Linux.

```sh
bash scripts/with-scratch.sh bash -euo pipefail -c '
    fixtures="$PWD/crates/terminal/tests/fixtures/sithtermfx"
    reference="$TMPDIR/sithtermfx"
    tests="$reference/sithtermfx-core/src/test/java/com/sithtermfx/core"
    mkdir "$reference" "$TMPDIR/java-home"
    git -C "$SITHTERMFX_CHECKOUT" archive 8b02de38b7c6396f1af2558b0b00477cfb9a2871 |
        tar -xf - -C "$reference"
    cp "$fixtures/VtReferenceReplayTest.java" "$tests/"
    cp "$fixtures/DecTabReferenceReplayTest.java" "$tests/emulator/"
    JAVA_HOME="$JDK17_HOME" PATH="$JDK17_HOME/bin:$PATH" \
        JAVA_TOOL_OPTIONS="-Dfile.encoding=UTF-8 -Djava.io.tmpdir=$TMPDIR -Duser.home=$TMPDIR/java-home" \
        mvn -B -ntp -f "$reference/pom.xml" -Dmaven.repo.local="$TMPDIR/maven" \
        -Dproject.build.sourceEncoding=UTF-8 -pl sithtermfx-core -am \
        -Dtest=VtReferenceReplayTest,DecTabReferenceReplayTest \
        -Dsurefire.failIfNoSpecifiedTests=false -Ddec.reference.fixtures="$fixtures" test
    cargo test --locked -p kortty-terminal --test reference_replay --test stream_profiles --test terminal --test title
'
```

On Windows use the same Maven options with a private run directory and set
`TEMP` and `TMP` under `try/finally`. To regenerate the supplemental captures,
copy `dec-tabs.bin`, `dec-tab-clear-parameters.bin`, `dec-csi-tab-movement.bin`, `dec-soft-reset-tabs.bin`,
`dec-soft-reset-state.bin`, `dec-hard-reset-state.bin`, `dec-backward-motion.bin`,
`dec-cursor-left-right-parameters.bin`,
`dec-relative-position.bin`,
`dec-absolute-row.bin`, `dec-absolute-column.bin`, `dec-vertical-motion.bin`,
`dec-cursor-up-down-wrap.bin`, `dec-cursor-up-down-bounds.bin`, `dec-origin-mode-cursor.bin`,
`dec-origin-mode-write.bin`,
`dec-line-edit-columns.bin`, `dec-line-edit-wrap.bin`, `dec-line-edit-bounds.bin`,
`dec-line-edit-parameters.bin`, `dec-scroll-parameters.bin`,
`dec-resize-margins.bin`, `dec-single-row-region.bin`, `dec-erase-display.bin`,
`dec-partial-erase-display.bin`, `dec-erase-saved-lines.bin`,
`dec-erase-parameters.bin`, `dec-erase-saved-lines-parameters.bin`,
`dec-erase-right-margin.bin`, `dec-character-edit-right-margin.bin`,
`ansi-sgr-malformed-colors.bin`,
`dec-character-edit-last-column.bin`, `dec-character-edit-parameters.bin`,
`dec-autowrap-toggle.bin`,
`dec-cursor-report-wrap.bin`, `dec-cursor-report-origin.bin`, `dec-device-status.bin`,
`dec-device-status-parameters.bin`, `ansi-conformance.bin`,
`ansi-alternate-pages.tsv`, `dec-alternate-cursor.bin`,
`dec-alternate-saved-cursor.bin`, `sco-sun-keys.tsv`, and
`legacy-keypad-arrows.tsv`, `ansi-width-resize.tsv`,
`ansi-single-shifts.tsv`, `ansi-window-queries.tsv`,
`ansi-attribute-queries.tsv`, `ansi-mode-queries.tsv`, and
`legacy-resize.tsv` into the private
run directory, point
`dec.reference.fixtures` there, and pass
`-Ddec.reference.record=true`.

`xterm-status-strings.tsv` contains 15 native XTerm 411 captures for the
status-string request (DECRQSS). Each row has a case name, input bytes and
exact reply bytes, with both byte fields in hexadecimal. The reference
window uses 12 columns and 5 rows. Rust replays the whole stream and
one-byte and seven-byte chunks. The pinned Java replay uses the same
inputs across all ten ANSI profiles and verifies that it sends no replies.

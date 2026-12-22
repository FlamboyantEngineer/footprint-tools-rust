# Reading datasheets

Main tests: [`tests/pdf_tables.rs`](../crates/footprint-tools/tests/pdf_tables.rs), and the tests of
[`src/table.rs`](../crates/footprint-tools/src/table.rs) and
[`src/drawing.rs`](../crates/footprint-tools/src/drawing.rs).

The result is always a draft with notes on what to check, not a finished spec. Tables and drawings
are read from `table::Page` values. These come from a PDF with the feature `pdf`, or from text.

## 1. Pages

- **FP-PDF-1.1** `pdf::pages` gives the upright words of every page with their positions, and the
  coloured lines. Rotated text and gray or black lines are left out.
- **FP-PDF-1.2** Words are joined from characters whose distance is within an estimated advance.
- **FP-PDF-1.3** Bytes that are not a readable PDF are `Error::Parse`. So is a document that draws more
  than 100,000 forms (named pieces of drawing, counted each time they are drawn, inside others too) or
  200 MB of their contents, or that holds more than 20 million characters and coloured line segments:
  a file of a few kilobytes can repeat itself without end.
- **FP-PDF-1.4** `Page::from_text` reads pasted text. Character columns stand in for positions, so the
  columns of the table must line up. `|` separates words.

## 2. Tables

- **FP-PDF-2.1** A header is a line with at least two of `MIN`, `NOM` and `MAX`, long forms included. A
  repeated word starts another unit group.
- **FP-PDF-2.2** Units come from words such as `MILLIMETERS`, `INCHES` or `mils` on the header line or up
  to three lines above it. The millimetre group is read when there is one, otherwise the first.
  A bare `IN` means inches only in brackets or alone in its column, not in a phrase such as
  `DIMENSIONS IN MILLIMETERS`. A pitch outside 0.2 to 6 mm in the named unit is noted.
- **FP-PDF-2.3** An unnamed unit is guessed from the page's words and the pitch: under 0.15 is inches,
  above 3 is mils, otherwise millimetres. A guess is noted.
- **FP-PDF-2.4** A row is a symbol (one to three letters, up to two digits) followed by its cells. A
  cell goes to the nearest column of the header, so that blank cells need not be printed. `BSC`, `REF`,
  `MIN` and `MAX` after a value qualify it. The marks of footnotes after a value, such as `0.25*`,
  `0.25⁴` and `0.25(4)`, are dropped, `N/A` is an empty cell, and `±0.10` after a value is its
  symmetric tolerance. Any other word among the cells is skipped, with a note that names the row and
  the word. Words right of the last column are remarks and end the row.
- **FP-PDF-2.5** The table ends at another header or after four lines in a row that are no rows.
- **FP-PDF-2.6** Rows of angles are left out. The first of two rows with one symbol is kept, with a note.
  `N` gives the pin count.
- **FP-PDF-2.7** Without any header, lines that look like rows are read in the order minimum, nominal,
  maximum.
- **FP-PDF-2.8** The table with the most well-known symbols on any page wins.
- **FP-PDF-2.9** Values are converted to millimetres. Each row keeps the text it was read from.

## 3. The draft from a table

- **FP-PDF-3.1** The family comes from the first keyword on the page, else in the document: SOT-223,
  SOT-23, SC-70, SOIC, SOP, SSOP, TSSOP, MSOP, QFP and QFN and SON with their variants, DFN, BGA. A
  note names it. A keyword inside another word counts only at its end, after at most three capitals,
  as in `HTSSOP`.
- **FP-PDF-3.2** The pin count comes from the row `N`, or from text such as `32-PIN` or `QFN-32`, which
  is noted. More than 4096 pins, or 128 BGA rows or columns, is taken for a misreading.
- **FP-PDF-3.3** SOT-223, and SOT-23 and SC-70 with 3 or 5 pins, become the built-in outline. Any other
  odd count of a two-row package leaves the family open.
- **FP-PDF-3.4** A four-sided package gets the same number of pins on each side. A count that four does
  not divide leaves the family open.
- **FP-PDF-3.5** The rows and columns of a BGA are derived from the pitch and the ball span or the body.
- **FP-PDF-3.6** When the family is not decided, the draft has none, a note says so, and it does not
  generate until one is set.

## 4. Drawings to scale

- **FP-PDF-4.1** `drawing::read` handles drawings in the style of Texas Instruments: a page captioned
  `LAND PATTERN EXAMPLE` and one captioned `PACKAGE OUTLINE` with the same drawing code, and optionally
  `SOLDER PASTE EXAMPLE`. Each view needs a printed scale, `SCALE: 20X`,
  a plain number from 0.1 to 1000.
- **FP-PDF-4.2** Colours tell the lines apart: blue metal, green mask openings, red stencil. Dashed or
  thin blue lines are copper under the mask.
- **FP-PDF-4.3** Pads are measured from the board layout, terminals from the bottom view of the
  outline, whose scale follows from the printed body size.
- **FP-PDF-4.4** A measured terminal takes the printed tolerance with the same middle. Without one it is
  the same at every pick, which is noted.
- **FP-PDF-4.5** The result is a `custom` family whose prefix is `QFN` or `SON` with the pitch. Its pads
  have the printed numbers' order, or start at the top left, with a note, when no numbers are found.
- **FP-PDF-4.6** A pad with slanted sides or more than 48 corners becomes its bounding box, with a note.
- **FP-PDF-4.7** Vias in the exposed pad are taken with their drills. Their pads are assumed 0.2 mm
  larger, with a note.
- **FP-PDF-4.8** `drawing::draft` tries a drawing first, then a table. With neither, the error says what
  was looked for.

## Known gaps

- Scanned pages have no words and cannot be read. There is no text recognition.
- Encrypted files are not opened.
- Tables without `MIN`, `NOM` and `MAX` headers whose rows give a single value are read in order and
  need more care. Dimension tables laid out sideways are not read.
- Pictures of pins, pin names and land patterns given as a table are not used.
- Drawings of other manufacturers are not read.

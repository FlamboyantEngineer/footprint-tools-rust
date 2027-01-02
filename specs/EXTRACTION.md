# Reading datasheets

Main tests: [`tests/pdf/document.rs`](../crates/footprint-tools/tests/pdf/document.rs),
[`tests/pdf/tables.rs`](../crates/footprint-tools/tests/pdf/tables.rs),
[`tests/pdf/styles.rs`](../crates/footprint-tools/tests/pdf/styles.rs), and the tests of
[`src/table.rs`](../crates/footprint-tools/src/table.rs) and
[`src/drawing.rs`](../crates/footprint-tools/src/drawing.rs).

The result is always a draft with notes on what to check, not a finished spec. Tables and drawings
are read from `table::Page` values. These come from a PDF with the feature `pdf`, or from text.

## 1. Pages

- **FP-PDF-1.1** `pdf::pages` gives the upright words of every page with their positions, and the
  coloured lines. Rotated text and gray or black lines are left out.
- **FP-PDF-1.2** Words are joined from characters whose gap is at most 0.15 of the type size, by the
  widths that the font states. A character without a width gets an estimate.
  Bold made of an outline over the filled text counts once. A smaller character that stands lower right
  behind another is its index and belongs to its word, as in `D2` with a small 2, when the middles of the
  two are less than half the larger size apart. A smaller raised digit behind a digit is the mark of a
  footnote and a word of its own.
- **FP-PDF-1.3** `pdf::pages` and `pdf::pages_in` give `Error::Parse` for what `pdf::Document` tells
  apart as `PdfError`: bytes that are no readable PDF, one that needs a password, one without pages or
  with more than 20,000, a page that does not exist, one that asks for too much (1.9), and one that is
  damaged (1.10).
- **FP-PDF-1.4** `Page::from_text` reads pasted text. Character columns stand in for positions, so the
  columns of the table must line up. `|` separates words.
- **FP-PDF-1.5** A `pdf::Document` is opened once, from bytes it can share with the caller, and reads only
  the pages it is asked for, by their numbers from 1. Other pages cost nothing and cannot make the call
  fail. `pdf::pages_in` does the same for one range. A range is cut at the last page, and its first page
  must exist.
- **FP-PDF-1.6** `Document::text` gives a page's text twice. `rows` goes line by line across the page
  whatever the file's order is, so that a row of a table is one line; turned text follows, and slanted
  text is left out. `drawn` is the text in the order of the file, which keeps columns of prose apart;
  raised and lowered marks stay on their line. `PageText::contains` finds a quote in either, whatever
  its blanks and line ends. `PageText::text_orders` gives the drawn text and then the rows when
  they differ.
- **FP-PDF-1.7** `Document::header_text` is the upright text in the top part of a page. What stands more
  than 1.5 type sizes apart on a line is on lines of its own.
- **FP-PDF-1.8** With the feature `pdf-render`, `Document::render` draws a page upright on white, or a region
  of it in fractions of the page. The size asked for is that of the whole page's longest side, up to
  65,536 pixels, and the picture has at most 4096 on a side. Only the region is drawn, so a small part
  of a large drawing can be as sharp as it has to be. A region outside
  the page, and a page more than 100 times as long as it is wide, are errors.
- **FP-PDF-1.9** Every call has one budget for the pages it reads, counted before a page is interpreted. A
  page beyond it is `PdfError::TooMuch` with its number: a file of a few kilobytes can repeat itself
  without end. The pages of `Document::texts` share one budget, so that a search through a document
  ends, and so do those that one `Document::reader` reads, in any order. `Document::with_limits` sets
  other limits than those of the table, which are `Limits::default()`.

| Limit | For | Counted |
| --- | --- | --- |
| 64 MB of contents a page, 512 MB in all | words, text, pictures | The pages' own contents, unpacked |
| 1 MB of text a page | words, text | The characters in UTF-8. One glyph can stand for many |
| 100,000 forms | words, text, pictures | Named pieces of drawing, each time they are drawn, inside others too, 50 levels deep as the interpreter goes. A picture also counts the tiles of patterns, soft masks (each of these two as 20 more) and the glyphs that are drawings |
| 200 MB of contents | words, text, pictures | The contents of those forms, each time they are drawn |
| 20 million items | words, text | Characters, and segments of coloured lines |
| 2^28 pixels an image | pictures | The size that the image and its mask state: the renderer makes room for it before it reads data |
| 2^30 colour values | pictures | All images and masks, each time they are drawn, one for each pixel and ink |

- **FP-PDF-1.10** A file or page that the PDF interpreter panics on is an error, not a panic of the caller:
  `PdfError::NotPdf` on opening and `PdfError::Damaged` with the number of the page. This holds where
  panics unwind, so not on `wasm32` or with `panic = "abort"`.
- **FP-PDF-1.11** `Document::files` lists the files that a PDF carries: those of the catalog's tree of
  embedded files, in its order, then those that file attachment annotations pin to pages, with the page's
  number, a file pinned twice once. A file has its name without folders (`UF`, otherwise `F`), its
  description and the size that the PDF states. At most 10,000 files, 100,000 entries and 32 levels of the
  tree are read. When both names have their own stream, the bytes and size come from the chosen name's stream.
  `Document::file_bytes` unpacks one file, or gives `PdfError::BadFile` with its name if the file was
  listed by a different open document or cannot be read: when it is damaged, when the filter that is
  undone last does not find the mark of its end (the last block of Flate, code 257 of LZW, 128 of run lengths, `>` and `~>` of
  the text forms), when a filter is unknown or missing from a list, when `Crypt` follows another
  filter, when a zlib preset dictionary is needed, or when a filter before the last has a predictor. A lone `~` leaves
  an ASCII85 file incomplete. A stated size that differs is no error, as it is often wrong.
  An entry, a page or an annotation that cannot be read hides none of the others.
- **FP-PDF-1.12** A file that unpacks to more than `MAX_FILE_BYTES`, 256 MiB, is `PdfError::FileTooLarge` with its name. This is
  checked as each filter is undone, including the last partial ASCII85 group and any intermediate
  bytes before applying a predictor.

## 2. Tables

- **FP-PDF-2.1** A header is a line with at least two of `MIN`, `NOM` and `MAX`, long forms included. A
  repeated word starts another unit group.
- **FP-PDF-2.2** Units come from words such as `MILLIMETERS`, `INCHES` or `mils` on the header line or up
  to three lines above it. The millimetre group is read when there is one, otherwise the first.
  A bare `IN` means inches only in brackets or alone in its column, not in a phrase such as
  `DIMENSIONS IN MILLIMETERS`. A group without a unit word of its own has that of the nearest one. When
  most values of two groups are 25.4 or 1000/25.4 apart, they are one size in two units, and the values
  say which is which. A pitch outside 0.2 to 6 mm is noted, whether the unit is named or guessed.
- **FP-PDF-2.3** An unnamed unit is guessed from the pitch: under 0.15 is inches, above 3 is mils, or above
  6 when the page speaks of millimetres, otherwise millimetres. Every guess is noted.
- **FP-PDF-2.4** A row is a symbol (one to three letters, up to two digits) followed by its cells. The symbol
  is the last well-known one with a cell behind it and left of the first column, or else the word in front of the first number.
  `D/E` gives both symbols the values. A cell goes to the nearest column of the header, so that blank cells
  need not be printed. `BSC`, `REF`, `MIN` and `MAX` after a value qualify it. `N/A` and a dash are empty
  cells, and `±0.10` after a value is its symmetric tolerance. Any other word among the cells is skipped, with
  a note that names the row and the word. What begins right of the last column is a remark and ends the row,
  but for a number with decimals when the last column is still empty.
- **FP-PDF-2.5** The table ends at another header or after four lines in a row that are no rows. A row whose
  values do not read, and a line of values without a symbol, are noted and do not count among the four.
- **FP-PDF-2.6** Rows of angles are left out: those with a degree sign, and those of θ, φ, α and β. The
  first of two rows with one symbol is kept, with a note. `N` gives the pin count.
- **FP-PDF-2.7** Without any header, lines that look like rows are read in the order minimum, nominal,
  maximum.
- **FP-PDF-2.8** The table with the most well-known symbols on any page wins, the first page of those with as
  many. `draft_at` prefers a table on its first page. Another page with at least half as many is noted.
- **FP-PDF-2.9** Values are converted to millimetres. Each row keeps the text it was read from.
- **FP-PDF-2.10** A value in brackets right behind another is the same dimension in the other unit, when the
  header names two units so, as in `MILLIMETERS (INCHES)`, or the two are 25.4 or 1000/25.4 apart. The
  millimetres are read, whichever of them that is. One that does not fit the value in front of it is noted,
  and so is a header that says the contrary of the values. A value in brackets alone is a value.
- **FP-PDF-2.11** `4.80-5.00`, also with another dash, `~` or `to`, is a minimum and a maximum, and so is
  `4.80 - 5.00` with a blank on each side. Further apart, a dash is an empty cell.
- **FP-PDF-2.12** `+0.10 -0.05` or `+0.10/-0.05` after a value are its limits. A row with a size below zero, or
  whose minimum, nominal and maximum do not ascend, is left out with a note.
- **FP-PDF-2.13** Groups of one unit are variants of the package. The first is read that has values in at least
  half as many rows as the fullest, and a note says how many there are, which was read and what stands above them.
- **FP-PDF-2.14** A line with more than 8 groups is no header. The work on a page grows with its text.
- **FP-PDF-2.15** The marks and numbers of footnotes are dropped: `0.25*`, `0.25⁴`, `0.25(4)`, `0.25 (4)`,
  numbers in a column titled `NOTES` or `REMARKS`, and whole numbers of one or two digits, also several as in
  `1,2`, right of the last column, behind `BSC` or `REF`, or in a column that has its value, when the row's
  values have decimal points. Otherwise the first value in a column stays, and a second one is noted.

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

- **FP-PDF-4.1** `drawing::read` handles scale drawings by their captions: a page captioned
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
  was looked for: `DraftError` tells `Nothing` from a page that does not read. When there is a drawing
  that cannot be read, a table is taken instead, with a note of why.
- **FP-PDF-4.9** `drawing::draft_at` does so for the page of an open document that has the outline, and
  reads that page and the two behind it, where makers put the board layout and the stencil. One of those
  two that does not read is left out with a note, and is the error only when nothing was found.
- **FP-PDF-4.10** A draft has what the document gives. It has no markings and no values: what is printed on
  a part is up to the caller.
- **FP-PDF-4.11** Every note has a code of the module `codes`, and names the rows or the page it is about.
- **FP-PDF-4.12** The first drawing that reads is taken, of at most 8 that are tried. A note names the codes
  and pages of the others, and another why one in front of it was not read.
- **FP-PDF-4.13** A page with more than 20,000 pieces of coloured lines of one kind, 100,000 places where
  they can cross, 1000 numbers, 500 tolerances or 64 ways to fit the bottom view is no drawing that is read:
  the error is `DraftError::Unreadable`.

## Known gaps

- Scanned pages have no words and cannot be read. There is no text recognition.
- Files that need a password are not opened.
- The compressed data of a page or of a font is unpacked before it is counted, so the memory that a
  large file made to unpack to gigabytes takes is not limited. Neither is a JPEG 2000 image whose own size is not the stated one.
- A damaged file can make the interpreter panic. The caller has to catch that.
- Tables without `MIN`, `NOM` and `MAX` headers whose rows give a single value are read in order and
  need more care. Dimension tables laid out sideways are not read.
- Pictures of pins, pin names and land patterns given as a table are not used.
- Drawings of other manufacturers are not read.

# Identity of a datasheet

Main tests: the tests of [`src/datasheet.rs`](../crates/footprint-tools/src/datasheet.rs).

The module `datasheet` works on plain text and needs no feature. The text comes from
[`pdf::Document`](EXTRACTION.md) or from any other reader.

## 1. What it reads

- **FP-SHEET-1.1** `document_number` is what stands behind a label such as `Document Number:` or
  `Publication Order Number:` anywhere on a line, a Microchip code such as `DS20001234A` in front of
  `-page`, or the code in front of a line of dates with `REVISED`. A code may have a slash.
- **FP-SHEET-1.2** `revision` is the first `Rev` or `Revision` with a mark behind it, as it is printed: a
  number, a number with dots, or up to three capitals, also joined, or `*` before capitals. It may touch
  its label or what is in front, as in `Rev.B`, `Rev. *K` and `-Rev. C`. `Revision History` is none. Without
  one, it is the letters that end a literature number of Texas Instruments, as `C` in `SLVSD98C`, or the
  whole line with `REVISED`. `same_revision` compares two without their labels, regardless of case, also when the
  mark touches its label, as in `REV0` and `RevB`. Both functions recognize compact marks on the cover
  and skip ordinary words such as `REVIEW`.
- **FP-SHEET-1.3** `title_parts` gives the parts of a header: lines of part numbers with commas between
  them. A line with a single part number does not count.
- **FP-SHEET-1.4** `ordering_codes` gives the first word of each row below a heading of an ordering table,
  and the other words of a list, when they start with one of the given part numbers. Commas may have
  spaces after them or stand between two codes.
- **FP-SHEET-1.5** `contains_code` finds an ordering code only as a whole: `LM123` is not in `LM123A`,
  `LM123-5`, `LM123/1`, `LM123#PBF` or `LM123.5`.

## Known gaps

- Labels and headings are read in English.

# Dimension tables

Main tests: the tests of [`src/dim.rs`](../crates/footprint-tools/src/dim.rs).

## 1. A row

- **FP-DIM-1.1** A row has an optional minimum, nominal and maximum, and a qualifier: toleranced,
  basic (`BSC`) or reference (`REF`). The qualifier does not change any result.
- **FP-DIM-1.2** A row in a spec takes one of these forms:

  | Form | Meaning |
  | --- | --- |
  | `1.27` | Nominal only, basic |
  | `[1.27]` | Nominal only, basic |
  | `[0.31, 0.51]` | Minimum and maximum |
  | `[0.18, 0.25, 0.30]` | Minimum, nominal and maximum |
  | `{ min = 0.18, max = 0.30 }` | The values named; `qualifier` may be `toleranced`, `basic` or `reference` |
  | `"0.50 BSC"` | Text as a datasheet prints it |

- **FP-DIM-1.3** An array of no or of more than three values is an error. In an array, a `null` (JSON)
  or `nan` (TOML) leaves that value out, and an infinity is an error. A bare number or a named value
  must be finite.
- **FP-DIM-1.4** Text is read without regard to case. `BSC` and `BASIC` make the row basic, `REF`
  reference. `MIN` and `MAX` after a single value make it that limit only. `NOM` and `TYP` are
  skipped. `±` or `+/-` before a second and last value is a symmetric tolerance.
- **FP-DIM-1.5** In text, one value is a basic nominal, two are minimum and maximum, three are minimum,
  nominal and maximum. A dash stands for an empty value, and so does the dash of a range, so that
  `0.80 - 1.00` reads as a minimum and a maximum.
- **FP-DIM-1.6** Text with an unknown word, with more than three values, or with values that do not
  ascend, is an error. So is a `BSC`, `REF`, `MIN` or `MAX` beside several values, except the pair
  `0.80 MIN 1.00 MAX`. This refuses a cell that holds two units, such as `1.75 MAX 0.069` or
  `0.069 MAX 1.75`.
- **FP-DIM-1.7** In text a comma separates values. A decimal comma is not supported: a comma between
  digits, after a number without a point, is an error. `0.8,0.9,1.0` reads as three values.

## 2. Missing values

- **FP-DIM-2.1** A missing nominal is the middle of the minimum and maximum, or the one limit given.
- **FP-DIM-2.2** A missing minimum or maximum is the nominal, or the other limit when there is no
  nominal. `"1.75 MAX"` is therefore 1.75 at every pick, with no tolerance.
- **FP-DIM-2.3** The tolerance of a row is its maximum less its minimum.
- **FP-DIM-2.4** A row without any value counts as missing, so an outline's row takes its place.

## 3. The table

- **FP-DIM-3.1** Symbols are case-sensitive: `E` and `e` are two rows.
- **FP-DIM-3.2** `units` scales the table only: `mm` (default), `in` or `inch`, and `mil`. Every other
  length of a spec is in millimetres. Converted values are rounded to a nanometre, so that a package
  has the same name in every unit. The rows of a table read from a PDF are converted in the same way.
- **FP-DIM-3.3** A package reads the rows that `Family::rows` lists for its family, prefix and count, and
  `Form::rows` for the form of its body, and no other. Any other row of the spec is kept and changes
  nothing, so a whole datasheet table can be given. A [note](CONVENTIONS.md#3-generation) lists such rows,
  `A2` of a BGA among them. Only `A3` is read in every family that has extra pads with `terminals`.
- **FP-DIM-3.4** `aliases` maps the symbol a family reads to the one this table uses, such as
  `{ L = "Lp" }`. The family then reads only the aliased row.
- **FP-DIM-3.5** With `jedec`, rows that the table lacks come from the [outline](OUTLINES.md), under the
  aliased symbol where there is an alias. Aliases can swap symbols, `{ D = "E", E = "D" }`. A row of the spec replaces the outline's row as a whole:
  its missing limits are not filled from the outline.

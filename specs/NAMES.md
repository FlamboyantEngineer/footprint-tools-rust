# Package names

Main tests: [`tests/package/lookup.rs`](../crates/footprint-tools/tests/package/lookup.rs) and
[`lookup_likeliest.rs`](../crates/footprint-tools/tests/package/lookup_likeliest.rs).

`lookup::find` turns the name of a package into specs with every dimension filled in, to be changed
where the datasheet differs and generated. It needs no feature.

## 1. Results

- **FP-NAME-1.1** Each `Candidate` has a complete `Spec` with its family and every row the family needs,
  the outline's id and standard when it is [built in](OUTLINES.md), and the origin of every row: `name`,
  `standard` or `assumed`. The rows in the spec win over the outline's, so they can be edited.
- **FP-NAME-1.2** A name that fits several packages gives all of them, the likeliest first. There is
  always at least one.
- **FP-NAME-1.3** A name that no package can be made from is `Error::UnknownName` with the reason. No
  text makes the function panic. A socket for a package is another part than the package. The trimmed name
  may use up to 128 UTF-8 bytes. Case does not matter.
- **FP-NAME-1.4** `origin` is `name` when the name gives the nominal value, or for a height the maximum.
  The tolerance is then the standard's or a usual one, because names have none.
- **FP-NAME-1.5** `assumed` is a usual value for the pitch and size. Rows that an outline has but its
  standard does not fix, such as exposed pads, are assumed too. A note lists all of them.
- **FP-NAME-1.7** What to check on a candidate is data: `notes` has a `lookup::Note` for each point, such
  as the assumed rows, the count of contacts left out or the words that were not read. Printed, a note is
  a sentence for a person. A `Candidate` with its notes is written to and read from JSON.
- **FP-NAME-1.6** Values are rounded to a nanometre, and so is the middle of a range where a row gives no
  nominal value.

## 2. IPC names

- **FP-NAME-2.1** The names this library writes, see [FOOTPRINT.md](FOOTPRINT.md#2-names), are read back:
  the prefix, sizes in hundredths of a millimetre, pins and density level, `M`, `N` and `L` or for
  through-hole parts `A`, `B` and `C`. The level becomes
  `footprint.ipc.density`.
- **FP-NAME-2.2** The built-in outlines of that family, those pins and those sizes are the candidates, to
  0.05 mm (0.11 mm for chips and molded parts, whose names have one decimal). When one fits in height
  too, only it is given. When none fits, one package is made with assumed values.
  No name tells of a metal cover, so one with a height gives an outline with a cover only when all its sizes are the same.
- **FP-NAME-2.3** A manufacturer's abbreviation in front, a lead length and width (`L60X24`), a ball
  diameter (`D43`), an exposed pad (`T345`, `T365X200`) and a count of positions behind the pins
  (`-19_15`) are read. Names do not say which positions are empty: a note asks for them, or to compare
  them when a built-in outline with that count and grid has a pattern.
- **FP-NAME-2.6** A ball count without a grid (`BGA-84`) finds the outlines with as many balls, whatever
  their columns and rows. A pitch may be two, across the columns first (`P0.8x0.65mm`).
- **FP-NAME-2.5** Every prefix of the [families](FAMILIES.md) is read, with the fields that
  [FOOTPRINT.md](FOOTPRINT.md#2-names) lists. A name does not have every row: lead sizes, body heights
  and the like are assumed.
- **FP-NAME-2.7** The name of a built-in outline with pads of its own, see
  [OUTLINES.md](OUTLINES.md#2-the-outlines), gives that outline. `PQFN` and `PSON` are terminals that
  stop short of the edge: without an outline, `L1` is assumed to be 0.05 mm.
- **FP-NAME-2.4** On a four-sided package, one pin more than a multiple of four is the exposed pad. Its
  size is assumed when the name has none. Without that pin the package has none.

## 3. Other names

- **FP-NAME-3.1** The id and the other names of a built-in outline (`SOT-323` is `SC-70`), without regard
  to separators. The point of a number stays, so that 1.5 is not 15. When two outlines differ in their
  separators alone, as `TO-5-2` and `TO-52`, the one that is written as in the name is given.
- **FP-NAME-3.2** A kind, a pin count and optionally the body, the pitch and the exposed pad, as in
  `LQFP48 7x7 0.5` and in the names of the KiCad libraries. With a body and a pitch the package need not
  be built in: its leads then reach as far, and it is as high, as the built-in outline of that kind with nearly the
  same body, or by a usual value for its width. An `L` behind the pin count is for leads (`SOT-23-5L`), a `W` or `N`
  asks for the wide or the narrow body (`SOIC-16W`), which comes first.
- **FP-NAME-3.4** Names of the KiCad libraries for passive and through-hole parts, such as
  `CP_Radial_D8.0mm_P3.50mm`, `C_Disc_D5.0mm_W2.5mm_P5.00mm`, `R_Axial_DIN0207_L6.3mm_D2.5mm_P10.16mm`,
  `PinHeader_2x05_P2.54mm_Vertical`, `IDC-Header_2x05_P2.54mm_Vertical`, `DIP-8_W7.62mm`, `SDIP-24_W7.62mm` for leads closer than 2 mm,
  `TO-220-3_Horizontal` and `Crystal_SMD_3225-4Pin_3.2x2.5mm`. The sizes in the name replace those of
  the outline. `TabUp` and `TabDown` say how a flange lies, `P3.4x3.7mm_StaggerOdd` how its leads are
  bent, `Lead3.8mm` how long they are, and `Window` and `Lens` what is in the top of a can.
- **FP-NAME-3.3** Chip sizes: `0603`, `C0603`, `1608M` and `R_0603_1608Metric`, also `RC0603` and `CC0603`. One
  letter right behind the size of a known kind of part, as in `C0603C`, is that of a maker's series: a note says that it is not
  read. `M` stays the mark of a metric code. A size without a kind
  gives a resistor, a capacitor and an inductor, and after them the same as a metric code. The height of
  a chip other than a resistor is assumed. The description says the kind of part and both codes, as in
  "Chip capacitor 0402 (1005 metric)", and `Family::part` gives the kind. The KiCad names of chips for
  hand soldering, such as `R_0603_1608Metric_Pad0.98x0.95mm_HandSolder`, give the same part with lands
  of the usual size, which a note says.
- **FP-NAME-3.5** The two sizes of a body may stand long side first. When the row of contacts is longer
  than its side and fits the other one, the sizes are turned, with a note. When it fits neither, no
  package can be made from the name. A package with contacts on four sides that is built in only the other way round
  (`LQFP-128_20x14mm_P0.5mm`) is turned to that outline, with the same note, and what the name says as it is written comes
  last. Without an outline, how the contacts share the four sides is a guess, which a note says.
- **FP-NAME-3.6** A KiCad name of a no-lead package without `EP` has no exposed pad, because those names
  mention every one. A short name such as `QFN-32 5x5` keeps the pad, and a note says that it is assumed.
  The `H` of a package with gull-wing leads, as in `HTSSOP-16`, is its heat sink: the outlines with a pad come first, and
  a note says which have none.
- **FP-NAME-3.7** Words that change neither the package nor its lands are skipped. A note lists any
  other word that was not understood, also one with a number. `TabPin2` is the number of the tab.
- **FP-NAME-3.8** The name of a KiCad library in front (`Package_SO:`) and that of a maker (`Texas_`, `Infineon_PG-`) are skipped, and so is text in
  parentheses but for a body width (`8-SOIC (0.154", 3.90mm Width)`). Where the name says nothing, the text in
  parentheses is read as another name. A standard without its variation, such as `MO-187`, gives all
  its outlines.

## 4. Rows of a family

- **FP-NAME-4.1** `Family::rows` lists the rows a family reads, each with its symbol, a short label and
  whether it is required, for a form. The two pitches of a grid stand in for `e`, so none is required.
- **FP-NAME-4.2** `kinds::all` lists the kinds of packages for a form or a model to choose from: an id that
  does not change, a name and a group each, which serialize. `Kind::family` with the count of positions
  is the `family` of a spec. `Family::label` names the family of any spec.
- **FP-NAME-4.3** `Family::takes_exposed_pad` tells whether `D2` and `E2` are an exposed pad. In other
  families they measure a tab or the span of the contacts.

## Known gaps

- Tolerances are never part of a name. Lands from assumed tolerances are a start, not a result.

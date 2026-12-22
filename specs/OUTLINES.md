# Built-in outlines

Main tests: the tests of [`src/jedec.rs`](../crates/footprint-tools/src/jedec.rs), which generate
every outline at every pick, and [`tests/density.rs`](../crates/footprint-tools/tests/density.rs).

## 1. Use

- **FP-OUT-1.1** `jedec = "<id>"` names an outline. The id is matched without regard to case, and a
  metric chip code is accepted with an `M` behind it: `1608M` is `0603`.
- **FP-OUT-1.2** An unknown id is `Error::UnknownOutline`.
- **FP-OUT-1.3** The outline gives the family, unless the spec names one, and every row of the table
  that the spec lacks.
- **FP-OUT-1.4** The outline's pin numbers and lead widths apply only when the family is the outline's
  own. A spec's `pins.numbers` and its overrides win, the latter key by key: a spec that only moves the
  tab of a `SOT-223` keeps its width.
- **FP-OUT-1.5** The id is added to the footprint's keywords, as the outline spells it.
- **FP-OUT-1.6** `jedec::all()` and `fptool list` give every outline with its standard and description.

## 2. The outlines

There are 56.

| Ids | Family | Standard |
| --- | --- | --- |
| `01005`, `0201`, `0402`, `0603`, `0805`, `1206`, `1210`, `2512` | chip, prefix `RESC` | EIA-198, IEC 60115-8 |
| `MS-012-AA`, `-AB`, `-AC` (SOIC-8, 14, 16, narrow) | gull wing, two rows | JEDEC MS-012 |
| `MS-013-AA`, `-AB`, `-AC`, `-AD`, `-AE` (SOIC-16, 18, 20, 24, 28, wide) | gull wing, two rows | JEDEC MS-013 |
| `TSSOP-8`, `-14`, `-16`, `-20`, `-24`, `-28` | gull wing, two rows | JEDEC MO-153 |
| `MSOP-8`, `MSOP-10` | gull wing, two rows | JEDEC MO-187 |
| `SOT-23`, `SOT-23-5`, `SOT-23-6` | gull wing, two rows of 3 | JEDEC TO-236, MO-178 |
| `SC-70`, `SC-70-5`, `SC-70-6` | gull wing, two rows of 3 | JEDEC MO-203 |
| `SOT-223` | gull wing, two rows of 3, 3.0 mm tab | JEDEC TO-261 |
| `LQFP-` and `TQFP-` with `32-7x7-0.8`, `44-10x10-0.8`, `48-7x7-0.5`, `64-10x10-0.5`, `100-14x14-0.5`, `144-20x20-0.5` | gull wing, four sides | JEDEC MS-026 |
| `QFN-16-3x3-0.5`, `-20-4x4-`, `-24-4x4-`, `-32-5x5-`, `-40-6x6-`, `-48-7x7-`, `-64-9x9-0.5` | no-lead, four sides | JEDEC MO-220 |
| `DFN-6-2x2-0.65`, `DFN-8-3x3-0.65`, `DFN-10-3x3-0.5` | no-lead, two rows | JEDEC MO-229 |
| `BGA-64-5x5-0.5`, `BGA-121-8x8-0.65`, `BGA-256-17x17-1.0` | BGA | JEDEC MO-275 style |

- **FP-OUT-2.1** Chip heights are those of thick-film resistors. A capacitor or inductor gives its own
  `T` and prefix.
- **FP-OUT-2.2** The sizes of exposed pads (`D2`, `E2`) and all BGA rows are typical values: the
  standards do not fix them. The datasheet's rows should replace them.
- **FP-OUT-2.3** `SOT-23`, `SC-70` and `SOT-223` have no pin 1 mark on the body: their leads tell the
  orientation.
- **FP-OUT-2.4** The three-lead outlines are laid out as six positions with three left out, and
  numbered 1, 2, 3. The tab of `SOT-223` is pad 4.

## Known gaps

- MELF, J-lead (SOJ, PLCC), DIP, DPAK, electrolytic and tantalum outlines are not built in.

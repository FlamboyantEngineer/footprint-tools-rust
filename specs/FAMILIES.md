# Package families

Main tests: [`tests/families.rs`](../crates/footprint-tools/tests/families.rs),
[`tests/density.rs`](../crates/footprint-tools/tests/density.rs),
[`tests/rules.rs`](../crates/footprint-tools/tests/rules.rs), and the tests of
[`src/jedec.rs`](../crates/footprint-tools/src/jedec.rs).

`family.type` names one. A missing row that has no default is `Error::MissingDimension`. A row in
brackets is optional. Most families have a `prefix`, that of the IPC name, which also chooses the form
of the leads: see [7](#7-surface-mount-forms) and [8](#8-through-hole-forms). `Family::rows` lists the
rows with a label for a form.

| `type` | Fields | Rows |
| --- | --- | --- |
| `chip` | `prefix` (`RESC`) | `L` `W` `T` `t` |
| `molded_flat` | `prefix` (`SODFL`) | `L` `Lp` `b` `D` `E` [`A` `A1` `A2` `c`] |
| `gull_wing_dual` | `pins` | `e` `b` `L` `E` `E1` `D` [`A` `A1` `A2` `c` `D2` `E2`] |
| `gull_wing_quad` | `pins_x`, `pins_y` | the same, and `D1` |
| `no_lead_dual` | `pins` | `e` `b` `L` `E` `D` [`A` `A1` `A2` `A3` `D2` `E2`] |
| `no_lead_quad` | `pins_x`, `pins_y` | the same |
| `bga` | `rows`, `cols` | `A` `A1` `b` `D` `E` and `e`, or `eD` and `eE` |
| `melf` | `prefix` (`RESMELF`) | `L` `D` `t` |
| `can` | `prefix` (`CAPAE`) | `E` `D` `A` `L` `Lp` `b` [`D1` `A1` `c`] |
| `dfn` | `prefix` (`DIODFN`), `pins` 2 to 4 | `E` `D` `L` `b` `e`, with 3 or 4 terminals `e1`, with 3 `b1` [`L1` `A` `A1` `A2`] |
| `chip_array` | `prefix`, `pins` | `e` `E` `D` `A` `L` `b` [`b1` `A1`] |
| `corner_concave` | `prefix` (`OSCCC`) | `E` `D` `A` `L` `b` [`A1`] |
| `small_outline` | `prefix`, `pins` | `e` `b` `E` `E1` `D`, and `L` unless J-leads or butt leads [`E2` `A` `A1` `A2` `c`] |
| `chip_carrier` | `prefix` (`PLCC`), `pins_x`, `pins_y` | J-leads: `e` `b` `E` `E1` `D` `D1` [`E2` `D2` `A` `A1` `A2` `c`]; `LCC`: `e` `b` `L` `E` `D` [`L1` `A` `A1` `A2`]; `CQFP`: as `gull_wing_quad` |
| `tab` | `prefix` (`TO`), `pins` | `e` `b` `L` `E` `E1` `D` `E2` `D2` [`L3` `A` `A1` `A2` `c`] |
| `grid_array` | `prefix`, `rows`, `cols`, `staggered`, `square` | `A` `b` `D` `E` and `e`, or `eD` and `eE` [`A1`, and `L` for `PGA`] |
| `axial` | `prefix` (`RESAD`), `vertical` | `b` `L`, `D` or `W` and `T` [`e` `A1`] |
| `radial` | `prefix` (`CAPRD`), `pins` 2 to 4 | `b` `e` `A`, `D` or `L` and `W` [`c` `A1`], and for a round lamp [`D1` `A2` `L` `W`] |
| `dual_in_line` | `prefix` (`DIP`), `pins` | `e` `eA` `b` `E1` `D` `A` [`A1` `A2` `b1` `c` `L`] |
| `single_in_line` | `prefix` (`SIP`), `pins` | `e` `b` `D` `E1` `A` [`A1` `c` `Q` `e1` `L`] |
| `flange` | `prefix` (`TO`), `pins`, `lying` | `e` `b` `D` `A` `H` [`H1` `P` `Q1` `Q` `L1` `e1` `c` `L`] |
| `round_can` | `prefix` (`TO`), `pins` 2 to 16 | `D` `A` `b` `e` [`D1` `A1` `L`, with two pins `E` `Q` `P` `F`] |
| `header` | `prefix` (`HDRV`), `rows` 1 to 8, `pins` | `e` `A` [`b` `e1` `D` `E` `A2` `A3` `F` `L1` `L`] |
| `test_point` | `prefix` (`TPC`) | `b` `D` `A` [`c` `L`] |
| `custom` | `prefix` (empty) | `E` `D` [`A` `A1` `A2` `A3` `D2` `E2`] |

## 1. Positions

- **FP-FAM-1.1** Two-row families need an even number of `pins`, at least 2. Half of them stand on the
  left from the top down, half on the right from the bottom up.
- **FP-FAM-1.2** On a four-sided package `pins_x` is the count on the left and on the right side,
  `pins_y` that along the bottom and the top.
- **FP-FAM-1.3** A row is centred on its side at the nominal pitch `e`.
- **FP-FAM-1.4** Position ids are `1`, `2` and so on. They stay when pins are removed or renamed.
- **FP-FAM-1.5** The two pads of a two-terminal family are `1` on the left and `2` on the right.
- **FP-FAM-1.6** BGA rows are lettered from the top, leaving out I, O, Q, S, X and Z: A to Y, then AA,
  AB and on. Columns are numbered from the left, from 1.
- **FP-FAM-1.7** `eE` is a BGA's pitch along X and `eD` along Y. Each falls back to `e`.
- **FP-FAM-1.8** `custom` has no positions. Its pads are those of [`pins.extra`](PIN-MAP.md#3-extra-pads).

## 2. Bodies

- **FP-FAM-2.1** The body of every family but `chip` and `bga` stands at `A1` and ends at `A1 + A2`,
  but no higher than the maximum of `A`. Without `A2` it ends at `A`, and without either it is 1 mm
  high.
- **FP-FAM-2.2** A molded body is `E1` by `D` (two rows), `E1` by `D1` (four sides), or `D` by `E` for
  `molded_flat`, whose length runs along X. No-lead and custom bodies are `E` by `D`.
- **FP-FAM-2.3** A molded body has a parting line at 40 % of its height, or `body.parting`, and draws
  in above and below it by `body.draft`: 4 % of its shorter side by default, at most 0.08 mm.
- **FP-FAM-2.4** No-lead bodies have upright sides. `body.parting` and `body.draft` do not apply. They
  stand at least 0.005 mm above the board.
- **FP-FAM-2.5** `body.pin1_chamfer` cuts the body's pin 1 corner in plan, the one that the silkscreen
  marks. It has no effect on `chip`.
- **FP-FAM-2.6** A BGA body starts at `A1` and ends at `A`, at least 0.2 mm above. Its lower 35 %, at
  most 0.36 mm, is the substrate.
- **FP-FAM-2.7** A chip is a ceramic bar between two metal end caps of the length `t`, `T` high.
- **FP-FAM-2.8** Defaults of missing rows: `c` 0.15 to 0.25 mm (gull wing) or 0.10 to 0.20 mm (molded
  flat); `A1` 0 to 0.10 mm (gull wing), 0 / 0.02 / 0.05 mm (no-lead) or 0; `A3` 0.2 mm.

## 3. Lead types

- **FP-FAM-3.1** `molded_flat` takes flat leads, as of a SOD-123F, when its prefix starts with `SO`,
  and L-shaped leads folded under the body for every other prefix, such as `CAPMP` and `DIOM`. This
  chooses the [fillet goals](LANDS.md#2-fillet-goals). The 3D lead is a flat bar for both.
- **FP-FAM-3.2** `D2` and `E2` together give an exposed pad to a gull-wing, no-lead or custom package,
  unless `pins.exposed.omit` is set. See [PIN-MAP.md](PIN-MAP.md#4-the-exposed-pad).
- **FP-FAM-3.3** Every part has a polarity except a two-terminal one whose prefix starts with `RES`,
  `BEAD`, `THRM`, `VAR`, `IND`, `FUS`, `DION`, `XTAL`, `JUMP` or `CAP`, and a test point. `CAPAE`, `CAPP…`
  and `CAP…P` are polarized capacitors. `polarized` overrides it.

## 7. Surface-mount forms

`E` runs along X, across the leads, and `D` along Y in every family. The prefix is matched as written.

- **FP-FAM-7.1** `melf` is a cylinder between two metal caps of the length `t`. A `DIOMELF` has a band at
  pin 1, the cathode.
- **FP-FAM-7.2** `can` stands on a base with two flat leads under it. `CAPAE` is a round can of the
  diameter `D1`, with the corners of the base cut at pin 1, the positive lead, and a dark half moon at
  the other. `XTAL` is an oblong one.
- **FP-FAM-7.3** `dfn` has its terminals wholly under the body, `e` apart along X from centre to centre
  and `e1` along Y. Numbers run counter-clockwise from the top left. With three, the single terminal
  is 3, on the right, and `L1` by `b1`.
- **FP-FAM-7.4** `chip_array` has concave terminals up the sides of a ceramic body. They are flat end
  caps when the prefix ends in `CAF`, `SF`, `CAXE` or `CAXS`. `b1` is the width of those in the
  corners, which grow towards the end of the body. With two terminals `e` is not read.
- **FP-FAM-7.5** `corner_concave` has a terminal in every corner, `L` along X and `b` along Y.
- **FP-FAM-7.6** `small_outline` has J-leads (`SOJ`, `OSCJ`), flat leads (`SOTFL`), leads bent under the
  body (`SOL`, `OSCL`), leads that stand on their ends (`DIPB`), or gull wings (`CFP`).
- **FP-FAM-7.7** `chip_carrier` has J-leads (`PLCC`, and `PLCCS` for a socket), castellations (`LCC`,
  `LCCS`) or gull wings (`CQFP`). Pin 1 is in the middle of the top side for `PLCC`, `PLCCS` and `LCC`,
  and at the top left for the others. `L1` lengthens terminal 1 of an `LCC`.
- **FP-FAM-7.8** J-leads touch the board at the span `E2`, and `D2` across Y. Without it the span is
  1.65 to 2.4 mm less than the overall one, but not below half of it.
- **FP-FAM-7.9** `tab` has `pins` leads on the left and a metal tab on the right, one number higher. `E`
  is measured from the lead tips to the end of the tab, and the footprint's origin is its middle. `L3`
  is how far the tab sticks out of the body, `E2` by `D2` its solderable metal.
- **FP-FAM-7.10** `grid_array` has round contacts, or square ones with `square`. `BGAS` has balls, `CGA`
  columns, `PCGA` square pillars, `LGA` flat lands and `PGA` pins through the board. `staggered` leaves
  out every other position. Positions are named as those of a BGA.
- **FP-FAM-7.11** The standoff `A1` is by default 0.05 mm for flat and inward leads and `LGA`, 0.6 mm for
  J-leads and `DIPB`, 1 mm for columns and pins, 0.02 mm for a tab or ceramic body.

## 8. Through-hole forms

Holes and pads are those of [LANDS.md](LANDS.md#6-through-holes). `b` is the lead's width, or its
diameter when the row `c` is absent. `L` is the length below the board's surface, 3.3 mm by default,
except for `axial`: its `L` is the length of the body, and its leads are 3.3 mm long.

- **FP-FAM-8.1** `axial` lies on the board, or stands on pin 1 with `vertical`. The body is round with
  `D`, or a box of `W` by `T`. Without `e`, the holes are on the least multiple of 2.54 mm that leaves
  a straight end and a bend at each side of the body, after J-STD-001. A `DIO` prefix gives a band at
  pin 1. `JUMP` is a bare wire and reads `b`, `e` and `L` only.
- **FP-FAM-8.2** `radial` is a cylinder with `D`. With `L` and `W` it is a box, or an oblong can for
  `XTAL`. A prefix ending in `RB` is a disc on edge, `D` by `W`. `CAPPRD` has a stripe at pin 2, the
  negative lead. `LEDRD` is a round lamp on a flange of the diameter `D1`, by default 0.7 mm and 4 %
  wider than the lens, or on a block of `L` by `W`. `A2` is how high the flange or block is. The
  outline, the silkscreen and the courtyard go around it. `LEDRR` is a rectangular lamp. A lamp of
  several colours has 3 or 4 `pins` in a row, bent in above the board to a body too narrow for them,
  and `-3` or `-4` at the end of its name.
- **FP-FAM-8.3** `dual_in_line` has rows `eA` apart, bent down beside the body or straight under one as
  wide as the row. `CDIP` and `DIPC` have upright sides, `DIPS` is a socket and `OSC` a metal can.
- **FP-FAM-8.4** `single_in_line` has its pins along X, 1 on the left, behind the front of the body by
  `Q`, half its depth by default. `e1` sets every second pin back, as in a `ZIP`. `TO` is the half-round
  body of a TO-92.
- **FP-FAM-8.5** `flange` is a transistor with a hole in its flange, standing, or with `lying` on its
  back with the leads bent down. `H` is the length of body and flange, `H1` that of the bare flange, `Q`
  from the back of the flange to the leads, `L1` the lead between the body and the board, or the bend.
  A lying one has an unplated hole of the diameter `P` in the board. The flange is not a pad.
- **FP-FAM-8.6** `round_can` has its pins on a circle of the diameter `e`, counter-clockwise from the
  tab at the top. A three-pin can has 4 positions with one missing. With two pins and `E` it is a TO-3:
  `E` long, screws `Q` apart with holes of `P`, and the pins off the middle by `F`.
- **FP-FAM-8.7** `header` has square pins with a slight chamfer at their free ends, gold unless
  `body.lead_color` says otherwise. Without `b` they are 0.64 mm wide at a pitch of 2.54 mm, and a
  quarter of a smaller pitch. They are numbered across the rows first, so that a two-row header
  has 1 and 2 at the top. `HDRRA` has its housing beside the last row, `F` from it, and mating ends of
  the length `L1`. `HDRSV` and `HDRSRA` are sockets, upright and at a right angle, with an opening for
  each pin. They are numbered as the header that goes into them, seen from the other side: pin 1 at
  the top right, and the housing of `HDRSRA` on the left. The housing is `A2` high and ends at `A`, on
  stacked spacers of about `A3` each, one pitch by default, where `A` leaves room for them. `L` is
  the length of the pins below the board.
- **FP-FAM-8.8** `test_point` is one lead under a round (`TPC`) or square (`TPR`) body.

## 9. Every form

- **FP-FAM-9.1** Every form in 7 and 8 has lands that do not touch at any density level, a model whose
  leads stand on them, a [component](COMPONENT.md#7-from-a-generated-package) and a
  [recommendation](EXPLICIT.md).
- **FP-FAM-9.2** The origin of the footprint is the centre of its lands, or where the rows of a standard
  position are centred. The body of a `tab`, `flange` or right-angle `header` is beside it.

## Known gaps

- All pins of a family have one lead width, length and pitch, apart from `overrides`.
- Corner terminals other than those of `chip_array` and `corner_concave`, and rows that are not
  centred, need `custom`.
- The tab of a lying transistor gets no land. Add it with `pins.extra`.
- Mounting holes with names of their own (`MTG…`) have no family. Use `footprint.holes`.
- Connectors other than pin headers and sockets have no family. Use `custom` with a
  [supplied model](SUPPLIED-MODELS.md).

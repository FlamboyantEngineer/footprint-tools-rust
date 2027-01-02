# Package families

Main tests: [`tests/package/families.rs`](../crates/footprint-tools/tests/package/families.rs),
[`tests/package/density.rs`](../crates/footprint-tools/tests/package/density.rs),
[`tests/package/rules.rs`](../crates/footprint-tools/tests/package/rules.rs), and the tests of
[`src/jedec.rs`](../crates/footprint-tools/src/jedec.rs).

`family.type` names one. A missing row that has no default is `Error::MissingDimension`. A row in
brackets is optional. Most families have a `prefix`, that of the IPC name, which also chooses the form
of the leads: see [7](#7-surface-mount-forms) and [8](#8-through-hole-forms). `Family::rows` lists the
rows with a label for a form.

| `type` | Fields | Rows |
| --- | --- | --- |
| `chip` | `prefix` (`RESC`) | `L` `W` `T` `t` [`b`] |
| `molded_flat` | `prefix` (`SODFL`) | `L` `Lp` `b` `D` `E` [`L1` `b1` `E2` `L2` `L3` `D2` `A` `A1` `A2` `c`], for `LED…` [`D1` or `D3` `E3`, `A` `A1` `A2` `c`] |
| `gull_wing_dual` | `pins` | `e` `b` `L` `E` `E1` `D` [`A` `A1` `A2` `c` `D2` `E2` `D3` `E3` `E4` `D4` `D5` `A4`] |
| `gull_wing_quad` | `pins_x`, `pins_y` | the same, and `D1` |
| `no_lead_dual` | `pins` | `e` `b` `L` `E` `D` [`L1` `A` `A1` `A2` `A3` `E1` `D1` `D2` `E2`] |
| `no_lead_quad` | `pins_x`, `pins_y` | the same |
| `bga` | `rows`, `cols` | `A` `A1` `b` `D` `E` and `e`, or `eD` and `eE` [with a metal cover `c` `E4` `D4`, and `c2` `E3` `D3` `S` for a raised one] |
| `melf` | `prefix` (`RESMELF`) | `L` `D` `t` |
| `can` | `prefix` (`CAPAE`) | `E` `D` `A` `L` `Lp` `b` [`D1` `A1` `c`] |
| `dfn` | `prefix` (`DIODFN`), `pins` 2 to 4 | `E` `D` `L` `b` `e`, with 3 or 4 terminals `e1`, with 3 `b1` [`L1` `e2` `b3` `T` `A` `A1` `A2`] |
| `chip_array` | `prefix`, `pins` | `e` `E` `D` `A` `L` `b` [`b1` `R` `A1`, and with 2 `pins` of `DIO…` and `LED…` `E1` `A3`] |
| `chip_feedthrough` | `prefix` (`CAPFT`) | `L` `W` `T` `t` `b1` `t1` [`b`] |
| `corner_concave` | `prefix` (`OSCCC`) | `E` `D` `A` `L` `b` [`A1`] |
| `small_outline` | `prefix`, `pins` | `e` `b` `E` `E1` `D`, and `L` unless J-leads or butt leads [`E2` `D2` `L1` `A` `A1` `A2` `c`, for J-leads `b2` `A3`, and for `LED…` `L1` `D1` or `D3` `E3`] |
| `chip_carrier` | `prefix` (`PLCC`), `pins_x`, `pins_y` | J-leads: `e` `b` `E` `E1` `D` `D1` [`E2` `D2` `b1` `A` `A1` `A2` `A3` `c`]; `LCC`: `e` `b` `L` `E` `D` [`L1` `R` `h` `h1` `A` `A1` `A2`]; `CQFP`: as `gull_wing_quad` |
| `tab` | `prefix` (`TO`), `pins` | `e` `b` `L` `E` `E1` `D` `E2` `D2` [`L3` `A` `A1` `A2` `c` `b3` `c2` `D4` `b4` `b2` `L2` `b5` `L4`] |
| `grid_array` | `prefix`, `rows`, `cols`, `staggered`, `square` | `A` `b` `D` `E` and `e`, or `eD` and `eE` [`A1`, `L` for `PGA`, and with a metal cover those of `bga`] |
| `axial` | `prefix` (`RESAD`), `vertical` | `b` `L`, `D` or `W` and `T` [`e` `A1` `L2`] |
| `radial` | `prefix` (`CAPRD`), `pins` 2 to 4 | `b` `e` `A`, `D` or `L` and `W` [`c` `A1` `e1` `L2`], for a lamp [`b1`], and for a round one [`D1` `A2` `L` `W`] |
| `dual_in_line` | `prefix` (`DIP`), `pins` | `e` `eA` `b` `E1` `D` `A` [`A1` `A2` `b1` `c` `L`] |
| `single_in_line` | `prefix` (`SIP`), `pins` | `e` `b` `D` `E1` `A` [`A1` `c` `Q` `e1` `e2` `L`] |
| `flange` | `prefix` (`TO`), `pins`, `lying`, `face_down` | `e` `b` `D` `A` `H` [`H1` `A2` `S` `P` `Q1` `Q` `L1` `b1` `b2` `e1` `e2` `c` `L`] |
| `round_can` | `prefix` (`TO`), `pins` 2 to 16 | `D` `A` `b` `e` [`D1` `F1` `j` `k` `A1` `L`, with two pins `E` `Q` `P` `F`]; `BR`: `E` or `D`, `A` `b` `e` [`P` `L`] |
| `header` | `prefix` (`HDRV`), `rows` 1 to 8, `pins` | `e` `A` [`b` `e1` `D` `E` `A2` `A3` `F` `L1` `L`, on the board `A1` `S` `Lp`, with a wall `T` `N`] |
| `test_point` | `prefix` (`TPC`) | `b` `D` `A` [`c` `L`] |
| `standoff` | `prefix` (`STDI`) | `M`, or `P` for `SPC`, `D` `A`, and `L1` for `STDE` [`e` `D1` `L` `L2` `Z` `G` `Dh` `Zp` `Gp` `g`]; `STDIRA`, `SPCRA`: `M` or `P`, `E` `D` `A` `Q` [`e` `L3` `A1` `g`]; `SPCPRA`: `P` `E` `D` `A` `Q` `D1` `L` `S` [`L3` `A1` `Dh` `g`] |
| `custom` | `prefix` (empty) | `E` `D` [`A` `A1` `A2` `A3` `D2` `E2` `D3` `E3`] |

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
  Without extra pads or an exposed pad, the mechanical body retains its artwork, mounting holes
  and model. It has no pin 1 mark on the footprint or model.
- **FP-FAM-1.9** The nominal terminals of a part do not touch: `b` is less than the pitch, and two terminals across
  from each other are shorter together than the part. The corners of an `LCC` count too, and its terminals end
  before them. A staggered grid checks diagonals and every second position along a row or column,
  where another terminal exists. Square pillars must clear on at least one axis. Headers also check
  the pitch between rows against the pin or contact thickness, including the usual thickness when
  the table omits it. A table that breaks this is an error that names the row. The largest values may meet: then the lands
  and the model give way.

## 2. Bodies

- **FP-FAM-2.1** The body of every family but `chip` and `bga` stands at `A1` and ends at `A1 + A2`,
  but no higher than the maximum of `A`, and no lower than its minimum when it has one. Without `A2` it ends at `A`, and without either it is 1 mm
  high.
- **FP-FAM-2.2** A molded body is `E1` by `D` (two rows), `E1` by `D1` (four sides), or `D` by `E` for
  `molded_flat`, whose length runs along X. No-lead and custom bodies are `E` by `D`.
- **FP-FAM-2.3** A molded body has a parting line at 40 % of its height, or `body.lead_exit`, another share of it, or `body.parting`, and draws
  in above and below it by `body.draft`. Where flat leads lie on the board it is at their top instead,
  so that the sides have one slope from there up: `molded_flat`, `SOTFL`, and a `tab` in one plane with
  its leads. By default the sides lean 9 degrees over the higher of the
  two halves, but not by more than 8 % of the shorter side. Below a parting line lower than 39 % the
  sides lean at most 9 degrees. With gull wings on four sides the line is at 50 % and the sides lean 12
  degrees. Outlines of thin two-row packages have 50 % too. A `molded_flat` with its leads folded under it draws
  in by 7 % of its height, at most 10 % of the shorter side.
- **FP-FAM-2.4** No-lead bodies have upright sides. `body.parting` and `body.draft` do not apply. They
  stand at least 0.005 mm above the board. With `E1` and `D1` a mold cap of that size stands on a frame
  of `E` by `D` that is as high as the terminals, as of a package punched out of its strip, and
  `body.draft` is the draft of the cap. A cap that does not fit on the frame is an error. A `custom` body
  has upright sides too, unless `body.draft` is given, when it has bottom `terminals` or a prefix with
  `QFN`, `SON`, `DFN` or `LGA` in it.
- **FP-FAM-2.5** `body.pin1_chamfer` cuts the body's pin 1 corner in plan, the one that the silkscreen
  marks. It has no effect on `chip`.
- **FP-FAM-2.6** A BGA body, also that of a staggered `BGAS`, starts at `A1` and ends at `A`, at least 0.2 mm above. Its lower 35 %, at
  most 0.36 mm, is the substrate. From 18.5 mm up it is seen all around the mold cap, 5 % of the
  shorter side wide. With `body.form = "ceramic"` it is one piece of dark ceramic with a metal lid on
  it, a fifth of the height but at most 0.6 mm, which leaves 19 % of the shorter side free all around.
- **FP-FAM-2.7** A chip is a ceramic bar between two metal end caps of the length `t`, `T` high.
  With `b` the terminals are `b` wide on top and under it, and thin metal covers all of the ends;
  the lands are for `b`. An `LEDC` does not read `b`.
- **FP-FAM-2.8** Defaults of missing rows: `c` 0.15 to 0.25 mm (gull wing) or 0.10 to 0.20 mm (molded
  flat); `A1` 0 to 0.10 mm (gull wing), 0 / 0.02 / 0.05 mm (no-lead) or 0; `A3` 0.2 mm.
- **FP-FAM-2.9** `D3` and `E3` together put metal in the top of a molded body, as of a package that is
  cooled from above. It lies in the surface and has no land. `D2` and `E2` are independent of it.
- **FP-FAM-2.10** `E4` makes the metal of `D2` and `E2`, or without them of `D3` and `E3`, a heat slug
  that reaches both ends of the body, `E4` wide there. It is `A4` thick, by default 30 % of the body.
  `D4` is the depth of a notch as wide in each end of the body, over its whole height, in which the
  slug shows. `E4` has to be less than the width of the slug, and the notches must not reach its wide
  part: `Error::Invalid`. The land stays `E2` by `D2`. `D5` is the length over ends that stand out of
  the body, not less than the body's. Without `E4`, metal below that is longer than the body stands
  out of it as wide as it is and `A4` thick.
- **FP-FAM-2.11** With `body.form = "raised_cover"` or `"flat_cover"` a `bga` or a `grid_array` is a flip
  chip under a metal cover: a laminate `c` thick, green with a tan edge, and a cover of `E4` by `D4` with round
  corners on it, up to `A`. A flat cover is level on top. A raised one is `c2` thick at its brim and goes up over
  the slope `S`, a width in plan that is the same on every side, to the flat of `E3` by `D3`. Text is on that flat
  and the mark of ball A1 in the corner of the brim, or of the flat where the brim is too narrow:
  it never hangs over the slope.
  Rows that are not given are typical of the drawings of such parts: `c` 0.33 and `c2` 0.25 of the height of the
  body, a cover 0.2 mm smaller than the body on every side, a flat of 0.75 of the cover, and a slope 1.2 times as
  wide as it is high, or what there is room for. Pieces that do not fit on each other are an error that names the row.
  A cover whose nominal size is not over that of the body is at no pick larger than the body: a drawing gives the tolerance of one of the two.
  Without such a form these rows are not read, and a note says so.

## 3. Lead types

- **FP-FAM-3.1** `molded_flat` takes flat leads, as of a SOD-123F, when its prefix starts with `SO`,
  and L-shaped leads folded under the body for every other prefix, such as `CAPMP` and `DIOM`. This
  chooses the [fillet goals](LANDS.md#2-fillet-goals). `L1` is the length of a flat lead 1 that
  reaches further under the body than the other, and `b1` its width; its land grows by the
  differences, but stays 0.2 mm from the other. With `E2` that lead is a plate as wide as that from
  `L2` behind its tip on, and its land is as wide. `L3` is how far lead 1 sticks out of the body, which
  is then off centre. `D2` is the length of the base that fills the room between folded leads; without
  it the base ends 0.2 mm before them.
- **FP-FAM-3.2** `D2` and `E2` together give an exposed pad to a gull-wing, no-lead or custom package,
  unless `pins.exposed.omit` is set. See [PIN-MAP.md](PIN-MAP.md#4-the-exposed-pad).
- **FP-FAM-3.3** Every part has a polarity except a two-terminal one whose prefix starts with `RES`,
  `BEAD`, `THRM`, `VAR`, `IND`, `FUS`, `DION`, `XTAL`, `JUMP` or `CAP`, and a test point. `CAPAE`, `CAPP…`
  and `CAP…P` are polarized capacitors. `polarized` overrides it.
- **FP-FAM-3.4** The `L` of a no-lead terminal is measured from the edge of the body. `L1` is how far the
  terminals are pulled back from it, a part of `L`: they are `L - L1` long, in the model and for the
  lands. An `L1` that leaves nothing of them is an error.
- **FP-FAM-3.5** No standard means the largest `b`, `L`, `D2` and `E2` in one part. Terminals that would
  come nearer than 0.1 mm to the exposed pad or, around a corner, to each other at a pick are drawn as
  much shorter in the model. The lands do not change.

## 7. Surface-mount forms

`E` runs along X, across the leads, and `D` along Y in every family. See 7.15 for the prefixes.

- **FP-FAM-7.1** `melf` is a cylinder between two metal caps of the length `t`. A `DIOMELF` has a band at
  pin 1, the cathode. Caps that meet are an error, and so are terminals of a `can` that do or that begin outside its base.
- **FP-FAM-7.2** `can` stands on a base with two flat leads under it. `CAPAE` is a round can of the
  diameter `D1`, with the corners of the base cut at pin 1, the positive lead, and a dark half moon
  at the other. The other corners of the base stand up around the can. A `D1` over
  the shorter side of the base is an error. Under a base that stands higher than the leads are thick, they rise into it. `XTAL` is an oblong can with
  a rounded top edge, on a flange and a plastic base whose corners stand up. `INDS` is a shielded
  inductor, see 7.13.
- **FP-FAM-7.3** `dfn` has its terminals wholly under the body, or else it is an error, `e` apart along X from centre to
  centre and `e1` along Y. Numbers run counter-clockwise from the top left. With three, the single
  terminal is 3, on the right, and `L1` by `b1`. With two, `L1` is the length of terminal 1. `e2` is the
  distance from the middle of the body to the terminals on the right, by default half of `e`. `b3` and
  `T` together put metal `b3` wide and `T` high on the ends of the body, joined to the terminals. `XTAL` and `OSC` are dark ceramic under a metal lid
  with a golden seam and have gold terminals. The lid has rounded corners and a rounded top edge,
  and in this family the ceramic has a round notch lined with gold in every corner. That look is
  theirs here, in 7.4 with concave ones and in 7.5, as `LCC` in 7.7.
- **FP-FAM-7.4** `chip_array` has concave terminals up the sides of a ceramic body. They are flat
  end caps when the prefix ends in `CAF`, `SF`, `CAXE` or `CAXS`. `b1` is the width of those in the
  corners, which grow towards the end of the body. With two terminals `e` is not read. Terminals
  that reach past the end of the body are an error. `RES` has a black glaze between its terminals, whose top is at `A`. Flat terminals end 0.01 mm
  below that, and at `A` without a glaze. A
  concave terminal is metal under and over the body with a plated half hole between, of the radius
  `R` or by default a share of its width. Convex terminals (`CAX`) are the parts of the end that
  stand between round recesses. Diodes, bridges and LEDs on a small board are of this family too:
  `DIOCAV`, `DIOCAF`, `LEDCAV` and `LEDCAF`. One with two terminals can have a middle of the length
  `E1` that stands above its ends, which are `A3` high, by default 0.45 of `A`. The terminals are on
  the ends. A diode is black with a light band across it at the cathode, an LED has its chip under
  clear resin.
- **FP-FAM-7.5** `corner_concave` has a terminal in every corner, `L` along X and `b` along Y.
- **FP-FAM-7.6** `small_outline` has J-leads (`SOJ`, `OSCJ`), flat leads (`SOTFL`), leads bent under the
  body (`SOL`, `OSCL`), leads that stand on their ends (`DIPB`), or gull wings (`CFP`). `LEDSOL` and
  `LEDSOFL` are `SOL` and `SOTFL` for LEDs, see 7.12. With `E2` and `D2` the middle lead on the right of
  an `SOTFL` is a plate `D2` wide that reaches `E2` in from its tip and goes on, as wide as the other
  leads, up to the one that it faces, as of an SOT-89-5. Its land stays 0.2 mm from that lead's.
- **FP-FAM-7.7** `chip_carrier` has J-leads (`PLCC`, and `PLCCS` for a socket, which is open at
  the top), castellations (`LCC`,
  `LCCS`) or gull wings (`CQFP`). Pin 1 is in the middle of the top side for `PLCC`, `PLCCS` and `LCC`,
  and at the top left for the others. `L1` lengthens terminal 1 of an `LCC`.
- **FP-FAM-7.8** J-leads touch the board at the span `E2`, and `D2` across Y. Without it the span is
  1.65 to 2.4 mm less than the overall one, but not below half of it. They leave the body at its parting
  line. Standards measure `A1` of these packages from the board to the top of the leads there. An `A1` over
  0.45 of `A` is read so, and the standoff under the body is `A3`, or `A1 - A2` when `A2` is less than
  `A1`, or 0.6 mm. A lower `A1` is the standoff, and the leads leave the body in the middle of its height
  or at `body.lead_exit`. `b2` of a `small_outline` and `b1` of a `chip_carrier` are the width of the leads
  from the body down to the bend. It is `b` to less than the pitch, or an error.
- **FP-FAM-7.9** `tab` has `pins` leads on the left and a metal tab on the right, one number higher. `E`
  is measured from the lead tips to the end of the tab, and the footprint's origin is its middle. `L3`
  is how far the tab sticks out of the body, `E2` by `D2` its solderable metal. The leads are flat, in
  one plane with the tab, when `A1` is 0, as of an SOT-89 or a TOLL. Outside the body the tab is `b3`
  wide, by default `D2`, and it is `c2` thick, by default as the leads. `c2` that is not less than the
  body's height is an error. The land is as wide as the widest of these and `D4`. `D4` and `b4` together are
  wings at the inner end of the tab, `b4` long and `D4` over both, that show at the sides of the body.
  The underside of the tab is level with that of the body, but at most 0.095 mm above the board, and it goes up to a body
  that stands higher than the tab is thick. `b2`
  and `L2` together are the width of the leads next to the body and how far they have it. A lead that
  the pin map leaves out keeps a stub at the body, `b5` wide, by default as the leads there, and `L4`
  long, by default `L2` or 35 % of what stands out of the body, at most 1 mm. A stub of a flat lead is clear of the
  board by a third of its thickness.
- **FP-FAM-7.10** `grid_array` has round contacts, or square ones with `square`. `BGAS` has balls, `CGA`
  columns, `PCGA` square pillars, `LGA` flat lands and `PGA` pins through the board. `staggered` leaves
  out every other position, and those of `BGAS` are always staggered: a full grid of balls is a `bga`. Positions are named as those of a BGA.
  Columns and pillars have the ceramic body of 2.6, the others with `body.form = "ceramic"`, and
  otherwise a laminate with a mold cap: `BGAS` and the prefix `BGA` that of 2.6, `LGA` and `PGA` with a substrate of at most
  0.6 mm and a cap as large as it. `A` is measured from the board, for `PGA` too: a table that
  measures it from the underside of the body, as those of pin grid arrays do, needs the standoff
  (`Q` there, `A1` here) added to it. `L` is the length of the pins below the board's surface.
- **FP-FAM-7.11** The standoff `A1` is by default 0.05 mm for flat and inward leads and `LGA`, 0.6 mm for
  J-leads and `DIPB`, 1 mm for columns and pins, 0.02 mm for a tab or ceramic body.
- **FP-FAM-7.12** `LEDSOL`, `LEDSOFL` and `LEDM` are LEDs in a white housing that is open at the top,
  round with the diameter `D1` or a rectangle of `E3` by `D3`, and by default round over most of the
  body. The opening shows the chips and a filling, yellow with phosphor by default. The corner at pin 1 is
  cut, or that at `body.cut_corner`, 1 to 4 counter-clockwise from there. `LEDC` is a chip on a thin
  board under a resin lens, with a green stripe at the cathode.

- **FP-FAM-7.13** The power inductors have two terminals bent under them, `A` high. A `molded_flat`
  with the prefix `IND` is a block of pressed metal powder. A `can` with the prefix `INDS` has a
  shield, in the shape that `body.form` names: `shielded` (the default) is a square frame with
  rounded corners around a round core, with a gap between them; `tower` is a round core, 80% as wide
  as the body, between two square plates. It widens smoothly from round to square into both, up to
  their corners. The plates have metal on their ends, and two wires that leave the core on one side
  and go down to the terminals; `corner` is a shield with cut corners and the terminals bent over
  it, within the height `A`; `base` is a round shield on a square base with a box of solder on the wire at two corners.
  `D1` gives the core another diameter, up to 95% of the smaller side in a `tower` and 87% in the others, which
  need room for the shield: a larger one is drawn at that, with a note. The feet of a square shield are under it, and
  left out where the terminals leave no room for them. Terminals with a span `L` over `E` reach past the body and hold on
  to it. Their metal is at most a tenth of `A` and of `E` thick. Another form for either, or one of these for another family,
  is an error.

- **FP-FAM-7.14** The top of a `PLCC` has a bevel along the side of pin 1, as wide as its cut corner. An
  `LCC` has a half hole of the radius `R`, lined with metal, at each terminal, and cut corners: `h1` at pin
  1 and `h` at the others, by default 0.38 and 1.02 mm, less where the terminals need the room. A `CQFP`,
  is two upright slabs of ceramic with the leads
  sealed in glass between them, and a lid. Each slab is at least as thick as the glass is over or under the leads: where
  `body.lead_exit` or `body.parting` leaves less, the leads leave the body as near to it as that allows, with a note.
- **FP-FAM-7.15** `Family::prefixes` lists the prefixes that a family knows. Letters are capitals: another
  case of a known prefix is an error. In `small_outline`, `chip_carrier`, `grid_array`, `dual_in_line`, `header`,
  `standoff` and `chip_array`, by its end, the prefix chooses the leads or the whole part, and one that is not
  known is an error. In the
  other families it chooses only the look and the polarity, and one that is not known gets a note. `custom`
  takes any. `footprint.name` gives a footprint any other name.
- **FP-FAM-7.16** `chip_feedthrough` is a chip with a terminal at each end and one around the middle of each
  long side: a feedthrough capacitor with three terminals. Pads 1 and 3 are the ends, on the left and the
  right, 2 and 4 the sides, below and above. The part joins 2 and 4, and for a symbol with three pins
  `pins.rename = { 4 = "2" }` gives both one number. It is the same from both ends, so it has no pin 1
  mark. `t` is the length of the end terminals, which are caps over all of the end, or with `b` go around
  it `b` wide. The terminals on the sides are `b1` wide along X, go up the side and reach `t1` over the top
  and the underside, with round corners. The metal stands 0.02 mm out from the dark ceramic. Terminals
  that meet, or a `b` over `W`, are an error.
- **FP-FAM-7.17** With `body.form = "ceramic_lid"` an `XTAL` or `OSC` of the families `chip_array` and `dfn` is black
  ceramic under a smaller lid of the same ceramic, sealed with a line of glass. `body.color` is the colour of
  both. A `chip_array` then has a shallow recess in the ceramic at every terminal, `b3` wide, by default half of
  `b`, lined with metal up to `T` over the board, and bare notches in the corners of its base. A `b3` over `b` and a `T` over the top of the base, 0.54 of the height,
  are errors. A `dfn` keeps its corners lined with gold.
- **FP-FAM-7.18** `standoff` is a round piece of metal that is soldered to a ring, with the prefix `STDI` for a thread
  inside, `STDE` for a stud `L1` long on top and `SPC` for a spacer with a plain bore of the diameter `P`. `D` is its
  diameter and `A` its height over the board. A peg of the diameter `D1` goes `L` down into an unplated hole `Dh`,
  by default 0.2 mm wider than the largest `D1`. It may be longer than the board is thick: then the part hangs from its flange, `A` high.
  `M` is the thread, and `e` its pitch, by default the coarse one of ISO 261 up to M6. A thread goes through unless
  `L2` is its depth. The whole part is the lead of pad 1. It has no pin 1 mark and takes no text.
- **FP-FAM-7.19** `STDIRA` and `SPCRA` are blocks with the bore along X, `Q` above the board: `E` long, `D` wide and
  `A` high. Steps `L3` long and `A1` high under both ends keep solder away from the bore. A block stands on four lands
  `g` apart, all with the number 1. A stud at a right angle is refused.
- **FP-FAM-7.20** A bore that leaves no wall, a peg that is not thinner than the body, a hole the largest peg does not go
  into, a thread as deep as the body is high, a pitch that does not suit the thread and a thread without a usual
  pitch are errors.
- **FP-FAM-7.21** `SPCPRA` is a block with a plain bore through its narrow side, `E` long, between round ends that are arcs of
  the diameter `D` about its middle. Two pins of the diameter `D1`, `S` apart across the bore, go `L` down into unplated holes `Dh`,
  by default 0.13 mm wider than the largest `D1`. It stands on one land.

## 8. Through-hole forms

Holes and pads are those of [LANDS.md](LANDS.md#6-through-holes). `b` is the lead's width, or its
diameter when the row `c` is absent. `L` is the length below the board's surface, 3.3 mm by default. It
is `L2` for `axial` and `radial`, whose `L` is the length of the body.

- **FP-FAM-8.1** `axial` lies on the board, or stands on pin 1 with `vertical`. The body is round
  with `D`, or a box of `W` by `T`. Without `e`, the holes are on the least multiple of 2.54 mm that
  leaves a straight end and a bend at each side of the body, after J-STD-001. A `DIO` prefix gives a
  band at pin 1. Its leads and body have 12 sides. `JUMP` is a bare wire and reads `b`, `e` and `L`
  only. A body thinner than its leads is an error.
- **FP-FAM-8.2** `radial` is a cylinder with `D`. With `L` and `W` it is a box, or an oblong can for
  `XTAL`. A prefix ending in `RB` is a disc on edge, `D` by `W`. A box of the prefix `CAPRR` stands
  on a foot in each corner, unless `body.feet` is false, and its leads go up to the case between
  them. Leads have 12 sides and round bodies 24, but for lamps. `L` is never the length of the
  leads: that is `L2`. `CAPPRD` has a stripe at pin 2, the negative lead. `LEDRD` is a round lamp on
  a flange of the diameter `D1`, by default 0.7 mm and 4 % wider than the lens, or on a block of `L`
  by `W`. `A2` is how high the flange or block is. The outline, the silkscreen and the courtyard go
  around it. `LEDRR` is a rectangular lamp. A lamp of several colours has 3 or 4 `pins` in a row,
  bent in above the board to a body too narrow for them, and `-3` or `-4` at the end of its name.
  `b1` is the width of the stops on the leads of a lamp. With four `pins`, `e1` puts them in a
  square: 1 and 2 on the left, 3 and 4 on the right, `e1` apart.
- **FP-FAM-8.3** `dual_in_line` has rows `eA` apart. Its leads bend down beside the body, or go straight
  down under one whose nominal width is that of the row, at every pick. Where a picked body leaves too
  little room, they run down beside it and step in to the holes below it. `b1` is the width of the leads
  above the board, and `b3` that of the four at the ends when they are half ones: their step is only on
  the side of the next lead. The tips of the leads are chamfered. `CDIP` and `DIPC` have upright sides.
  A `CDIP` is two halves with a seam where the leads leave. A `DIPC` has gold leads flat against its
  sides and a gold lid, which its height includes. `DIPS` is a socket, an open
  frame with a contact for each pin, and `OSC` a metal can with rounded edges on a plate, whose corner
  at pin 1 is sharper than the others. Both have straight pins under them: an `E1` less than `eA` and the
  thickness of a pin is an error. A shoulder that steps in to its hole ends upright and level on the board. Where
  the standoff is hardly higher than the leads are thick, it stands on the board beside the hole instead.
- **FP-FAM-8.4** `single_in_line` has its pins along X, 1 on the left, behind the front of the body by
  `Q`, half its depth by default. `e1` sets every second pin back. In a `ZIP` the odd pins go to the front and
  the even ones to the back, half of `e1` each. `e2` is the pitch
  where the pins leave the body, when they are bent apart to `e` below it. `TO` is the half-round body
  of a TO-92, or, less than 0.45 as deep as wide, one that narrows to its front as a TO-92S.
  A prefix that starts with `RES` is a resistor array dipped in resin, with a round lobe over each pin
  and pins that are `b1` wide where they stand on the board. Its pin 1 dot is on the front. A `D` less than
  the distance between its outer pins is an error.
- **FP-FAM-8.5** `flange` is a transistor with a hole in its flange, standing, or with `lying` on its
  back with the leads bent down. `H` is the length of body and flange, `H1` that of the bare flange, `Q`
  from the back of the flange to the near side of the leads, `L1` the lead between the body and the board, or the bend.
  A lying one has an unplated hole of the diameter `P` in the board. The flange is not a pad. With
  `face_down` it lies on its face, the metal up. `b1` is the width of the leads next to the body and
  `b2` that of the middle one of three; they narrow to `b` at the board. `e1` sets the even pins
  forward and `e2` the odd ones. `body.form` is `open_tab`, `metal_back`, `full_pack` or
  `metal_case`, whose leads are round unless `c` is given, see
  [MODELS.md](MODELS.md#6-round-parts-and-lamps). `H1` is then the thin part of a full pack and `A2`
  its thickness. `D2` is the width of metal that is narrower than the body, with plastic beside it. A
  metal back wider than 12 mm has a round notch in either side at the hole, with the radius `R` or 0.16
  of the width, and none with 0. `R1` is the radius of a second pair, `Q2` nearer to the leads. A hole that
  the end of the plastic or the edge of the metal runs through is open there.
- **FP-FAM-8.6** `round_can` has its pins on a circle of the diameter `e`, counter-clockwise from the
  tab at the top. Metal cans (`TO`) of two and three pins have the places of 4, whether `pins` is 2 or 3 or
  some of 4 are `missing`: three pins are 90 degrees apart, two are across from each other, and the tab is 45
  degrees from pin 1. They are numbered in order. Only the built-in `TO-8-2` and `TO-38-2` have
  their two pins level, 90 degrees from the tab. A can `D1` wider than its flange `D`, and a circle that
  with `b` is wider than the body, are errors. `A` is measured from the board, `A1` is what the can stands
  above it, `F1` the thickness of its flange, and `j` and `k` the width and the length of the tab. With two
  pins and `E` it is a TO-3: `E` long, screws `Q` apart with holes of `P`, and the pins off the middle by `F`. A flange
  wider than it is long, or wider around its screws than in its middle, is an error.
  The prefix `BR` is a bridge rectifier: a molded body, square with `E` and an optional screw hole `P`, or
  round with `D`, of which one is enough. Its `e` is the diameter of the pin circle too: 1.414 times the side
  of the square that its four pins are in.
- **FP-FAM-8.7** `header` has square pins with a slight chamfer at their free ends, gold unless
  `body.lead_color` says otherwise. They are numbered across the rows first, so that a two-row header
  has 1 and 2 at the top. `HDRRA` has its housing beside the last row, `F` from it, and mating ends of
  the length `L1`. `HDRSV` and `HDRSRA` are sockets, upright and at a right angle, with an opening for
  each pin; `pins.missing` takes out any pin of a header, and closes its opening. They are numbered as the header that goes into them, seen from the other side: pin 1 at
  the top right, and the housing of `HDRSRA` on the left. `L` is the length of the pins below the
  board. The pins of a socket are strips, 0.42 mm thick for a header's pin of 0.64 mm and in proportion for
  others, `b` wide along the row and narrower along it at their tails. Their holes are those of a square pin,
  and their slots are along the row. An `A` of a right-angle one that leaves its lowest row no room over the
  board is an error, and so is the housing of a socket that does not cover its contacts. `body.spacers` puts 0 to 8 spacers, `A3` high each and by default one pitch, between the
  board and the housing of an upright header or socket. `A` and `A2` are measured without them, and the pins
  keep their length below the board.
- **FP-FAM-8.8** `test_point` is one lead under a round (`TPC`) or square (`TPR`) body.
- **FP-FAM-8.9** `HDRBV` and `HDRBRA` are box headers: a wall of the thickness `T`, 0.85 mm unless given, around the pins,
  open over `N` on the side of pin 1 for the key of the plug, on a floor `A2` thick. `A3` is from the
  back to the tips of the pins. The prefixes `SMHDRV`, `SMHDRSV` and `SMHDRBV` are headers, sockets and
  box headers soldered on the board, with one or two rows and gull-wing leads of the span `S` and the
  foot `Lp`. A single row has its leads on alternating sides, the first on the left, or on the right
  when the prefix ends in `VR`.
- **FP-FAM-8.10** What a header's table lacks comes from the usual sizes at the nearest of the pitches
  2.54, 2.00, 1.27 and 1.00 mm, in proportion where the pitch is another. Pins are 0.64, 0.50, 0.40 and
  0.30 mm wide, and 1.14 mm from a pitch of 3.9 mm up.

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

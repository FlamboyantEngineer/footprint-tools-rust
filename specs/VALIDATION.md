# Limits and errors

Main tests: [`tests/package/invalid_specs.rs`](../crates/footprint-tools/tests/package/invalid_specs.rs) and
[`tests/package/families.rs`](../crates/footprint-tools/tests/package/families.rs).

A spec may come from a person who is still typing, or from a program. Every spec is checked before
anything is made from it, and what is made before it is drawn. For `explicit`, see
[EXPLICIT.md](EXPLICIT.md).

## 1. Errors

| `Error` | When |
| --- | --- |
| `Parse` | The TOML or JSON does not read, a key is unknown, a value has the wrong form, or a PDF does not read |
| `Model` | A [supplied 3D model](SUPPLIED-MODELS.md) does not read, does not fit or cannot be changed as asked |
| `UnknownOutline` | `jedec` names no built-in outline |
| `MissingDimension` | A row the family needs is missing; it carries the datasheet's symbol |
| `NoFamily` | Neither `jedec` nor `family` is given |
| `UnknownName` | A [package name](NAMES.md) does not say which package it is |
| `Field` | One field is wrong: its path, and a sentence that names it |
| `Invalid` | The spec makes something impossible as a whole, with a sentence |

- **FP-VAL-1.1** Generating never panics, whatever numbers a spec holds.
- **FP-VAL-1.2** The first problem found is returned, not a list.
- **FP-VAL-1.3** `Error::at` is the path of the wrong field, such as `dims.E`, `markings[0].color` or
  `settings.fab_width`, for a form to show the message beside it. A row stands under the symbol that the
  table has for it. An error about the whole has no path.

## 2. Numbers

- **FP-VAL-2.1** Every number of a spec is finite and at most 1000 in size, millimetres or degrees.
- **FP-VAL-2.2** Every row that a package reads ascends from minimum over nominal to maximum and is at least
  0.001 mm. These may be 0: `A1`, except on a BGA; `F`, `H1`, `L1`, `L3`, `Q`, `Q1`, `Q2`, `R`, `R1`, `e1`,
  `e2`, `h`, `h1` and `t1`, which are offsets, radii, cuts and parts that can be missing; and `L2` of a
  `molded_flat` and a `tab`, where it is not the length of the leads below the board or the depth of a
  thread. The `L1` of a `flange` and of an `LCC` is a length of metal, and the
  `A1` of a `single_in_line` whose pins are bent the room for the bends: those are at least 0.001 mm.
- **FP-VAL-2.3** Drills, lead heights and widths, marking heights, the pin 1 dot, paste windows and
  bottom terminals are at least 0.001 mm.
- **FP-VAL-2.4** Radii, chamfers, `mask_defined`, `silk_width`, `silk_clearance` and `draft` are not
  negative. `round_off` is at least 0.000001 mm.
- **FP-VAL-2.5** Hole diameters are above 0.
- **FP-VAL-2.6** A bottom terminal's `setback` is not negative and at least 0.001 mm less than its
  length at every pick.
- **FP-VAL-2.7** `footprint.ipc.courtyard`, `fabrication`, `placement` and `ball_land_ratio` are not
  negative, nor are the measures of `footprint.drawn`.
- **FP-VAL-2.9** `pins.exposed.paste_coverage` is above 0 and at most 1, and the value `tolerance` of a
  resistor is above 0. No number is replaced by the nearest one that is possible: `spec::schema` has the same
  ranges.

## 3. Counts

- **FP-VAL-3.1** A package has at most 4096 positions, or a grid of at most 128 rows and 128 columns. A
  `dfn` has 2 to 4 terminals, a `round_can` 2 to 16 positions and a `header` 1 to 8 rows.
- **FP-VAL-3.2** An exposed pad has 1 to 1024 paste windows in its grid and at most 1024 thermal
  vias, whether on a grid or at specified positions.
- **FP-VAL-3.3** A `custom` package can have zero pads for a mechanical part. Every other
  family must retain at least one pad after the pin map is applied.

## 4. Results

- **FP-VAL-4.1** The body has a height above 0, and a draft that leaves a top face.
- **FP-VAL-4.2** `pin1_chamfer` is at most half the shorter side of the body, and `cut_corner` is 1 to 4.
- **FP-VAL-4.3** Every land has positive width and height after the pin map and after rounding to whole nanometres.
- **FP-VAL-4.4** A pin map that names a position the package lacks is an error that names it.
- **FP-VAL-4.5** The plated hole of every pad leaves a ring in its copper. Plated and unplated
  holes have a positive diameter and slots are longer than wide after rounding to whole nanometres.
- **FP-VAL-4.6** Paste windows lie on the exposed pad's land, and every paste and mask opening has a positive
  size on both axes, including after the board rounds the pad size and margin separately to whole nanometres.
- **FP-VAL-4.7** `pins.exposed.chamfer` is less than the shorter side of the pad, of its land and of its
  metal at every pick.
- **FP-VAL-4.8** Every gull-wing lead reaches at least 0.001 mm out of the body at the pick. A foot
  longer than that room is [cut](MODELS.md#2-leads), not refused.
- **FP-VAL-4.9** The outer contacts of a row or a grid are beside or under the body: from the first to the
  last centre a row is no longer than its side at the pick, without the positions that are missing. This does
  not hold for lands that the spec [draws](LANDS.md#5-drawn-lands), headers, wires that may be bent apart
  (`single_in_line` and `radial`) and `custom`.
- **FP-VAL-4.10** Sizes of through-hole parts that exclude each other are an error at the row that is too
  small or too large: `E1` of a socket or an oscillator, `D` of a dipped array, `A` of a right-angle header,
  `D1` and `e` of a round can, `D`, `W` or `T` of an axial part thinner than its leads, `D` or `Q` of a can on a
  rhombic flange, `D` and `E` of a header socket that does not cover its contacts, and `S` of a header whose leads
  end beside its pins, see [FAMILIES.md](FAMILIES.md#8-through-hole-forms). The same holds for `E` of a `tab` shorter than its
  body with the tab, and for metal in the top, `D3` and `E3`, larger than the body. Nominal values decide.

- **FP-VAL-4.11** `body.parting` is not negative and not above the largest body.
- **FP-VAL-4.12** An error about the room for a land beside the exposed pad names `D2` or `E2`, or
  `pins.exposed.size` when the spec gives it.
- **FP-VAL-4.13** The pads that an outline places itself fit under the body, and their lands overlap no land with another
  number. Otherwise the error is at `D` or `E`. Pads of the spec's own `pins.extra` are not checked for this.

## Known gaps

- Pads with the same number are not reported.
- A row that the package does not read is checked for its size only, not for its order.
- Whether dimensions suit each other otherwise (a foot longer than the lead stands out) is not checked. For terminals
  that touch, see [FAMILIES.md](FAMILIES.md#1-positions).

# Land pattern rules

Main tests: the tests of [`src/ipc.rs`](../crates/footprint-tools/src/ipc.rs) and
[`tests/package/density.rs`](../crates/footprint-tools/tests/package/density.rs).

Calculated lands follow equations 3-5 to 3-7 and the fillet goals of IPC-7352, *Generic Guideline
for Land Pattern Design*, May 2023. [docs/ipc-sources.md](../docs/ipc-sources.md) names the
table or section behind each value. Earlier versions took their goals from KiCad's tables; the present ones do not.

## 1. A pair of lands

- **FP-LAND-1.1** Two opposite lands have an outer distance `Z`, an inner distance `G` and a width `X`:

  ```text
  Z = Lmax + 2 JT
  G = S - 2 JH        S = Smin (default) or Smax
  X = Wmax + 2 JS
  ```

  `L` is the span from tip to tip, `W` the terminal width and `S` the span between the heels. `JT`,
  `JH` and `JS` are the toe, heel and side goals.
- **FP-LAND-1.2** With the terminal length `T`, the middle of `S` is that of `Lmin - 2 Tmax` and
  `Lmax - 2 Tmin`. `Smin` and `Smax` lie half of `sqrt(CL² + 2 CT²)` to each side, where `CL` and `CT`
  are the tolerances of `L` and `T`.
- **FP-LAND-1.3** `heels = "goals"` measures from `Smin`, so that every part has its heel goal. This is
  the default. `heels = "equation"` measures from `Smax`, as equation 3-6 is printed, for shorter
  lands. `Z` and `X` are the same for both.
- **FP-LAND-1.4** `Z` and `X` are rounded up and `G` down to the round-off grid. `G` is at least 0.
- **FP-LAND-1.5** The grid is 0.01 mm. It is 0.05 mm for flat leads, cans and corner terminals, 0.001 mm for gull wings under
  0.40 mm pitch, or `footprint.ipc.round_off`.
- **FP-LAND-1.6** Each land is `(Z - G) / 2` long and centred `(Z + G) / 4` from the package centre.
- **FP-LAND-1.7** A four-sided package has its own `Z` and `G` across X and across Y.
- **FP-LAND-1.8** `footprint.ipc.fabrication` (`F`) and `placement` (`P`), which IPC-7352 leaves out, are
  0 by default. When given, `Z` and `X` grow and `G` shrinks by `sqrt(C² + F² + P²) - C`, where `C` is
  the tolerance of that dimension. So do the lands of J-leads (1.9), and those around a terminal (1.10) by
  that much in both directions. Balls, plated holes and rings have no fillets: `F` and `P` do nothing there, and a
  note says so.
- **FP-LAND-1.9** The tip of a J-lead is under the body, so its toe goal is the inner fillet: `Z` is
  the greatest overall span plus two heel goals, and `G` the least contact span less two toe goals.
- **FP-LAND-1.10** A terminal wholly under its body (`dfn`, `LGA`) and the metal of a `tab` have a land
  of the greatest size plus the goal on every side, about the same centre.
- **FP-LAND-1.11** `corner_concave` lands follow 1.1 both along X and along Y.
- **FP-LAND-1.12** `chip_feedthrough` lands follow 1.1 both along X, from `L`, `t` and `W` or `b`, and along
  Y, from `W`, `t1` and `b1`. The width of the chip picks the end-cap row of 2.2 for all of them.

What the symbols of each family are:

| Family | `L` | `T` | `W` |
| --- | --- | --- | --- |
| chip | `L` | `t` | `W` |
| molded flat | `L` | `Lp` | `b` |
| gull wing, inward and flat leads, `tab` leads | `E`, and `D` across Y | `L` | `b` |
| J-leads | `E` with the contact span `E2`, and `D` with `D2` | see 1.9 | `b` |
| butt leads | `E` | `c` | `b` |
| MELF | `L` | `t` | `D` |
| can | `L` | `Lp` | `b` |
| arrays, `LCC` | `E`, and `D` across Y | `L` | `b`, or `b1` in the corners |
| no-lead | `E`, and `D` across Y | `L` | `b` |

## 2. Fillet goals

- **FP-LAND-2.1** The density level is A (most material, name suffix `M`), B (nominal, `N`, the
  default) or C (least, `L`). `footprint.ipc.density` of a spec wins over the setting.
- **FP-LAND-2.2** The goals by terminal type, for the levels A / B / C, in millimetres. `H` is the
  nominal height of the part, `V` the nominal height of the terminal on the side wall (`A3`).

  | Terminal | Used for | Toe `JT` | Heel `JH` | Side `JS` | Courtyard |
  | --- | --- | --- | --- | --- | --- |
  | Gull wing | SOIC, SOP, QFP, SOT | 0.55 / 0.35 / 0.15 | 0.45 / 0.35 / 0.25 | 0.05 / 0.03 / 0 | 0.50 / 0.25 / 0.10 |
  | Gull wing, tucked | the same, when 2.3 applies | 0.55 / 0.35 / 0.15 | 0.25 / 0.15 / 0.05 | 0.05 / 0.03 / 0 | 0.50 / 0.25 / 0.10 |
  | End cap, `W` ≥ 0.50 | chips from 0402 | 0.55 / `0.25 H`, 0.15 to 0.50 / 0.15 | 0 | 0.05 / 0 / 0 | 0.50 / 0.25 / 0.10 |
  | End cap, `W` < 0.50 | chips below 0402 | `H` / `0.5 H` / `0.25 H`, to 0.005 | 0 | 0 | 0.20 / 0.15 / 0.10 |
  | No-lead | QFN, SON, DFN | `1.2 V` / `1.1 V` / `V` | 0 | 0 | 0.50 / 0.25 / 0.10 |
  | Flat lead | molded flat, prefix `SO…`; `SOTFL` | 0.30 / 0.20 / 0.10 | 0 | 0.05 / 0 / 0 | 0.20 / 0.15 / 0.10 |
  | J-lead | `SOJ`, `OSCJ`, `PLCC`, `PLCCS` | 0.55 / 0.35 / 0.15 | 0.10 / 0 / 0 | 0.05 / 0.03 / 0.01 | 0.50 / 0.25 / 0.10 |
  | MELF | `melf`, `H` its diameter | `min(H, 1.00)` / 0.40 / 0.20 | 0.20 / 0.10 / 0.02 | 0.55 / 0.35 / 0.15 | 0.50 / 0.25 / 0.10 |
  | Castellated | `LCC`, concave `chip_array` | `max(0.5 H, 0.65)` / `max(0.25 H, 0.45)` / 0.45 | 0.25 / 0.15 / 0.05 | 0.05 / 0 / 0 | 0.50 / 0.25 / 0.10 |
  | Butt | `DIPB` | 1.00 / 0.80 / 0.60 | as the toe | as the toe | 1.50 / 0.80 / 0.20 |
  | Lug | the metal of a `tab` | 0.05 / 0.03 / 0.01 | as the toe | as the toe | that of its leads |
  | Underbody | `dfn`, `LGA` | 0.05 / 0 / 0 | as the toe | as the toe | 0.50 / 0.25 / 0.10 |
  | Corner | `corner_concave` | 0.45 / 0.35 / 0.35 | 0.10 / 0 / 0 | as the toe | 0.50 / 0.25 / 0.10 |
  | Can, `H` < 10 | `can` | 0.70 / 0.50 / 0.30 | 0 | 0.50 / 0.40 / 0.30 | 1.00 / 0.50 / 0.25 |
  | Can, taller | `can` | 1.00 / 0.70 / 0.40 | 0 | 0.60 / 0.50 / 0.40 | 1.00 / 0.50 / 0.25 |
  | Inward L | molded flat, other prefixes; `SOL`, `OSCL` | `max(0.25 H, 0.80)` / `max(0.25 H, 0.50)` / 0.20 | 0.25 / 0.15 / 0.07 | 0.01 / 0 / 0 | 0.50 / 0.25 / 0.10 |

  The toe is the outer fillet here, also for the inward L and the castellated terminal, whose tables
  call it the heel. For a J-lead alone it is the inner one (1.9).
- **FP-LAND-2.3** The reduced heel applies to a gull-wing package when `Smin` is not above the largest
  body width between the leads.
- **FP-LAND-2.4** The nominal toe of a chip under 0.60 mm high is raised to the least level's 0.15 mm.
  The levels B and C then have the same lands.
- **FP-LAND-2.5** `footprint.ipc.toe`, `heel`, `side` and `courtyard` each replace one goal at every
  level.

## 3. Balls

- **FP-LAND-3.1** The land of a ball is a circle of the nominal ball diameter times 0.85 / 0.80 / 0.75
  at the levels A / B / C, rounded to the nearest 0.01 mm.
- **FP-LAND-3.2** With `footprint.ipc.non_collapsible_balls` the factors are 1.15 / 1.10 / 1.05. So they
  are for balls that hold the body as high as they are wide (a nominal `A1` of at least 0.95 `b`), as
  those of ceramic packages do: they have not melted.
  `ball_land_ratio` replaces the factor.
- **FP-LAND-3.3** The courtyard excess of a BGA is 2.0 / 1.0 / 0.5 mm.
- **FP-LAND-3.4** Columns and pillars (`CGA`, `PCGA`) keep their shape and have the factors of 3.2.
  Square ones have square lands.

## 4. Clearances

- **FP-LAND-4.1** The calculated lead lands of a no-lead or gull-wing package end at least 0.2 mm from
  the exposed pad's land. Their inner ends are pulled back for it, on the left and right alike and at
  the top and bottom alike, and a [note](CONVENTIONS.md#3-generation) says so. A pad that leaves no
  land is an error.
- **FP-LAND-4.3** The lands of neighbouring leads are at least 0.125 mm apart: a row whose side fillets
  leave less gets narrower lands. The lands beside the corners of a four-sided no-lead package or `LCC`
  are shortened under it, and the facing ends of a chip's, `chip_array`'s, `dfn`'s or no-lead package's lands
  moved apart, for the same 0.125 mm, as those of a `chip_feedthrough` on both axes. Lands face each other across the middle of the
  package when they are also less than that apart in the other direction, and each of the two gives half of what lacks. The lands at the ends of a
  `chip_feedthrough` stay
  0.2 mm from those on the sides: the ones get shorter and the others narrower, each by half of what lacks. The neighbouring lands of a `chip_array` are 0.2 mm apart, for a line of solder mask. The facing lands of a `molded_flat` stay 0.2 mm apart, the land of the plate of a `SOTFL` 0.2 mm from that of the lead across from it, and the leads of a `tab` 0.2 mm from
  its land. A note says so. A land in a row of leads stays at least half as wide as its fillets ask for: where that leaves
  less than the gap, the note tells what is left.
- **FP-LAND-4.4** Drawn lands and `pins` are not moved. Nothing else is moved for clearance.
  Lands of different numbers that overlap or touch are not an error: one note names up to ten pairs of them.
- **FP-LAND-4.5** `least_gap` and `exposed_clearance` of the [settings](FOOTPRINT.md#4-house-style) replace the
  0.125 mm of 4.3 and the 0.2 mm that leads keep from an exposed pad or a tab. A `least_gap` over 0.2 mm also
  holds everywhere that this file says 0.2 mm.

## 5. Drawn lands

- **FP-LAND-5.1** `footprint.drawn` gives the datasheet's own pattern for the leads of a leaded,
  no-lead, chip or molded flat family: `outer` for `Z`, `inner` for `G` and `width` for `X`, used as
  given and not rounded. `outer_y` and `inner_y` are those across Y, and default to the first two.
- **FP-LAND-5.2** Drawn lands and the pads of a custom family are the same at every density level. The
  density setting then does not apply, and the level is B unless the spec states one, which only
  sets the courtyard excess and the name.
- **FP-LAND-5.3** `footprint.drawn` works for chips, MELF, cans, arrays, molded, leaded, no-lead and carrier
  families. It changes no land of the others, whose lands are no opposite pairs, and a note says so. The
  density setting applies to them all the same, but for `custom`.

## 6. Through holes

- **FP-LAND-6.1** The finished hole for a lead is 0.40 mm over the largest measure across a round or
  square lead, 0.35 mm over a flat one's (table 4-2, `ipc::hole_for_lead`). With
  `footprint.through.solder = "paste"`, a fixed amount of solder, it is 0.15 and 0.10 mm (table 4-1).
  It is rounded up to 0.05 mm. The hole of a header or socket is 1.00 mm at most, unless a pin does
  not go through that.
- **FP-LAND-6.2** The pad adds 0.50 mm to a hole up to 1.00 mm, 0.75 up to 1.25, 1.00 up to 1.75, 1.25
  up to 2.25, and 1.50 above (table 4-4, `ipc::pad_for_hole`).
- **FP-LAND-6.3** `footprint.through.board`, the board's thickness, changes the hole for flowing solder:
  -0.20 mm below 0.80, -0.10 below 1.00, 0 up to 2.35, 0.10 up to 4.00 and 0.20 above (table 4-3).
- **FP-LAND-6.4** `footprint.through.hole` and `pad` replace the calculated diameters.
- **FP-LAND-6.5** Pads of one row stay 0.2 mm apart and become oval for it, but keep 0.05 mm of copper
  around the hole. Where the pitch leaves less than a ring of 0.15 mm around the usual hole, the hole
  is that for a fixed amount of solder, with a note.
- **FP-LAND-6.6** Holes and pads are the same at the levels A, B and C. Only the courtyard excess
  changes: 0.50 / 0.25 / 0.10 mm.
- **FP-LAND-6.7** The pad of pin 1 is square with rounded corners on a part with a polarity. The others
  are round. `footprint.shape` changes all of them.
- **FP-LAND-6.8** `footprint.through.slots` gives flat leads slots along their wide side instead of round
  holes around them. A slot is as wide as the hole for a square lead of the flat one's thickness, and
  longer than wide by what the lead is wider than thick, rounded up to 0.05 mm. `slot_length` replaces
  the calculated length and makes slots for leads of every form; it is more than the width. `hole` is
  the width of a slot, and `pad` that of the pad around it. The pad has the same ring all round, unless
  6.5 leaves it less, and is an oval where a round hole has a circle.
- **FP-LAND-6.9** `drill_step` of the settings replaces the 0.05 mm that calculated holes and slots are rounded up to.

## 7. Rings of standoffs

No standard has lands for these parts. The rows of the drawing are those of the level B.

- **FP-LAND-7.1** The land of a `standoff` is a ring from `G` to `Z`. By default `Z` is 0.7 / 0.5 / 0.35 mm wider than
  the body on each side at the levels A / B / C, and `G` is the hole. A given `Z` is 0.15 mm wider or
  narrower on each side at A and C. Without a peg the land is a full circle.
- **FP-LAND-7.2** The paste is a ring from `Gp` to `Zp`, in four quarters with bars `g` wide between them: gas
  from the flux leaves through the bars, and the part does not float. By default `Zp` is 0.13 mm less than
  `Z`, `Gp` 0.08 mm more than `G`, and `g` 0.11 of `Z`. Without a hole the parts reach the bars in the middle.
- **FP-LAND-7.3** Around a pin, a peg under 0.3 of the diameter of the body, the paste is in two halves with bars
  of 0.14 `Z`, and begins 0.1 mm outside of the ring's inner edge.
- **FP-LAND-7.4** Every part of the paste lies on the copper and clear of the hole. `footprint.paste_margin`
  widens or narrows the ring of paste, not the bars. With a smaller `size` in `pins.overrides` the outer edge of
  the paste moves in with that of the copper, and a size that leaves no more than 0.1 mm of it is an error.
- **FP-LAND-7.5** The four lands of a block reach 0.175 / 0.075 / 0.025 mm over its foot at the levels A / B / C, and
  each has one opening.
- **FP-LAND-7.6** The one land of a block with pins has the outline of its foot, 0.1 mm wider at the level A and 0.05 mm narrower at C.
  It is open around each hole and from there to the end of the block, where a sliver would be left. The paste is in
  two parts `g` apart, by default 1 mm. Beside the holes they are 0.515 mm away from them along the bore and 0.285 mm across it.

## Known gaps

- Paste for pin-in-paste soldering is not calculated. A plated hole gets none.
- Lands that `pins` or `drawn` put too near each other are only reported when they touch.

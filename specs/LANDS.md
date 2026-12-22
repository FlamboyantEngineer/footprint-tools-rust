# Land pattern rules

Main tests: the tests of [`src/ipc.rs`](../crates/footprint-tools/src/ipc.rs) and
[`tests/density.rs`](../crates/footprint-tools/tests/density.rs).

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
- **FP-LAND-1.5** The grid is 0.01 mm. It is 0.05 mm for flat leads, 0.001 mm for gull wings under
  0.40 mm pitch, or `footprint.ipc.round_off`.
- **FP-LAND-1.6** Each land is `(Z - G) / 2` long and centred `(Z + G) / 4` from the package centre.
- **FP-LAND-1.7** A four-sided package has its own `Z` and `G` across X and across Y.
- **FP-LAND-1.8** `footprint.ipc.fabrication` (`F`) and `placement` (`P`), which IPC-7352 leaves out, are
  0 by default. When given, `Z` and `X` grow and `G` shrinks by `sqrt(C² + F² + P²) - C`, where `C` is
  the tolerance of that dimension.

What the symbols of each family are:

| Family | `L` | `T` | `W` |
| --- | --- | --- | --- |
| chip | `L` | `t` | `W` |
| molded flat | `L` | `Lp` | `b` |
| gull wing | `E`, and `D` across Y | `L` | `b` |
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
  | Flat lead | molded flat, prefix `SO…` | 0.30 / 0.20 / 0.10 | 0 | 0.05 / 0 / 0 | 0.20 / 0.15 / 0.10 |
  | Inward L | molded flat, other prefixes | `max(0.25 H, 0.80)` / `max(0.25 H, 0.50)` / 0.20 | 0.25 / 0.15 / 0.07 | 0.01 / 0 / 0 | 0.50 / 0.25 / 0.10 |

  The toe is always the outer fillet here, also for the inward L, whose table calls it the heel.
- **FP-LAND-2.3** The reduced heel applies to a gull-wing package when `Smin` is not above the largest
  body width between the leads.
- **FP-LAND-2.4** The nominal toe of a chip under 0.60 mm high is raised to the least level's 0.15 mm.
  The levels B and C then have the same lands.
- **FP-LAND-2.5** `footprint.ipc.toe`, `heel`, `side` and `courtyard` each replace one goal at every
  level.

## 3. Balls

- **FP-LAND-3.1** The land of a ball is a circle of the nominal ball diameter times 0.85 / 0.80 / 0.75
  at the levels A / B / C, rounded to the nearest 0.01 mm.
- **FP-LAND-3.2** With `footprint.ipc.non_collapsible_balls` the factors are 1.15 / 1.10 / 1.05.
  `ball_land_ratio` replaces the factor.
- **FP-LAND-3.3** The courtyard excess of a BGA is 2.0 / 1.0 / 0.5 mm.

## 4. Clearances

- **FP-LAND-4.1** The calculated lead lands of a no-lead or gull-wing package end at least 0.2 mm from
  the exposed pad's land. Their inner ends are pulled back for it, on the left and right alike and at
  the top and bottom alike, and a [note](CONVENTIONS.md#3-generation) says so. A pad that leaves no
  land is an error.
- **FP-LAND-4.2** Nothing else is moved for clearance. Overlapping lands are not an error.

## 5. Drawn lands

- **FP-LAND-5.1** `footprint.drawn` gives the datasheet's own pattern for the leads of a leaded,
  no-lead, chip or molded flat family: `outer` for `Z`, `inner` for `G` and `width` for `X`, used as
  given and not rounded. `outer_y` and `inner_y` are those across Y, and default to the first two.
- **FP-LAND-5.2** Drawn lands and the pads of a custom family are the same at every density level. The
  density setting then does not apply, and the level is B unless the spec states one, which only
  sets the courtyard excess and the name.
- **FP-LAND-5.3** `footprint.drawn` changes no land of a `bga` or `custom` family. A note says so. The
  density setting applies to a BGA all the same.

## 6. Through holes

- **FP-LAND-6.1** `ipc::hole_for_lead` gives the hole for a lead: 0.40 mm over the largest measure
  across a round or square lead, 0.35 mm over a flat one's (table 4-2).
- **FP-LAND-6.2** `ipc::pad_for_hole` adds 0.50 mm to a finished hole up to 1.00 mm, 0.75 up to 1.25,
  1.00 up to 1.75, 1.25 up to 2.25, and 1.50 above (table 4-4).
- **FP-LAND-6.3** These are helpers. The generator never calculates a hole.

## Known gaps

- Of IPC-7352's terminal types, J-leads have goals in the API (`LeadFamily::JLead`, for callers of
  `ipc::Ipc`) and no family. A spec cannot ask for them.
  MELF, castellated, butt, lug, underbody and electrolytic terminals have neither.
- The minimum clearance between neighbouring lands is not checked.

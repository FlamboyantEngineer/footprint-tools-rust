# Package families

Main tests: [`tests/density.rs`](../crates/footprint-tools/tests/density.rs),
[`tests/rules.rs`](../crates/footprint-tools/tests/rules.rs), and the tests of
[`src/jedec.rs`](../crates/footprint-tools/src/jedec.rs).

`family.type` names one. A missing row that has no default is `Error::MissingDimension`. A row in
brackets is optional.

| `type` | Fields | Rows |
| --- | --- | --- |
| `chip` | `prefix` (`RESC`) | `L` `W` `T` `t` |
| `molded_flat` | `prefix` (`SODFL`) | `L` `Lp` `b` `D` `E` [`A` `A1` `A2` `c`] |
| `gull_wing_dual` | `pins` | `e` `b` `L` `E` `E1` `D` [`A` `A1` `A2` `c` `D2` `E2`] |
| `gull_wing_quad` | `pins_x`, `pins_y` | the same, and `D1` |
| `no_lead_dual` | `pins` | `e` `b` `L` `E` `D` [`A` `A1` `A2` `A3` `D2` `E2`] |
| `no_lead_quad` | `pins_x`, `pins_y` | the same |
| `bga` | `rows`, `cols` | `A` `A1` `b` `D` `E` and `e`, or `eD` and `eE` |
| `custom` | `prefix` (empty) | `E` `D` [`A` `A1` `A2` `A3` `D2` `E2`] |

## 1. Positions

- **FP-FAM-1.1** Two-row families need an even number of `pins`, at least 2. Half of them stand on the
  left from the top down, half on the right from the bottom up.
- **FP-FAM-1.2** On a four-sided package `pins_x` is the count on the left and on the right side,
  `pins_y` that along the bottom and the top.
- **FP-FAM-1.3** A row is centred on its side at the nominal pitch `e`.
- **FP-FAM-1.4** Position ids are `1`, `2` and so on. They stay when pins are removed or renamed.
- **FP-FAM-1.5** The two pads of `chip` and `molded_flat` are `1` on the left and `2` on the right.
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
- **FP-FAM-2.5** `body.pin1_chamfer` cuts the body's pin 1 corner in plan. It has no effect on `chip`.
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
- **FP-FAM-3.3** Every part has a polarity except a `chip` or `molded_flat` whose prefix starts with
  `RES`, `IND` or `FUS`, or with `CAP` without ending in `P`. `polarized` overrides it.

## Known gaps

- J-leads, MELF, castellated and concave terminals, flat lugs and column grids have no family. A
  `custom` package can carry their pads.
- `A2` of a BGA is accepted and not read.
- All pins of a family have one lead width, length and pitch, apart from `overrides`.
- Corner terminals and rows that are not centred need `custom`.

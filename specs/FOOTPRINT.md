# Footprint drawing, names and house style

Main tests: [`tests/package/settings.rs`](../crates/footprint-tools/tests/package/settings.rs),
[`tests/package/density.rs`](../crates/footprint-tools/tests/package/density.rs) and
[`tests/package/rules.rs`](../crates/footprint-tools/tests/package/rules.rs).

## 1. Drawing

- **FP-ART-1.1** The fabrication layer has the body at its maximum, 0.1 mm wide or as the setting `fab_width` has it, with an angled pin 1
  corner of a quarter of the shorter side, at most 1 mm. A chip's outline includes its end caps. A
  round or half-round body, the flange of a TO-3 and a power inductor, with its rounded or cut corners,
  have their own outline.
- **FP-ART-1.2** The silkscreen, by default, is the body outline moved out by half the pen, `footprint.silk_width`
  wide (else the setting `silk_width`, 0.12 mm). A shape other than a rectangle that the pen covers has no
  outline. It is cut wherever it would come within `footprint.silk_clearance` (0.2 mm) of the
  bounds of a land or a hole. Pieces up to 0.4 mm, or twice the pen, are left out.
- **FP-ART-1.3** The silkscreen's pin 1 corner is angled, as large as the fabrication outline's or as
  the lands leave room for, down to 0.2 mm. The setting `silk_pin1_corner` turns it off.
- **FP-ART-1.4** A filled silkscreen dot marks pin 1, with a radius of 1.2 pens, at least 0.1 mm. It
  stands beyond the toe of pin 1's land, or beyond the corner of the lands where pin 1 is when that
  land belongs to no side or another land or a hole is within the silkscreen clearance there. Pin 1
  is pad `1`, else `A1`, else the first pad, whatever the order of the pads. A BGA has its mark at
  the top left, whether ball A1 is there or not. A header or socket has no dot: its angled corner
  shows pin 1, also where the first pin is removed, or on a box header the key of 1.16. A DFN or `dfn` has two lines around the outer
  corner of pin 1's land in place of the dot and of the angled corner. In the box of 1.12 it keeps
  the angled one. The angled corners of 1.1 and 1.3 are at the corner of the body where pin 1 is. That is told
  by the largest body, whatever the pick, for the mark on the 3D model too.
- **FP-ART-1.14** A diode that lies on the board with a band at its cathode has a filled area as wide as
  that band, at its place and across the body, in place of the dot and the angled corner.
- **FP-ART-1.15** A radial electrolytic capacitor has a plus sign, 1 mm wide, in place of the dot: at the
  upper left of the can, or left of the box of 1.12. Where a land or a hole is within the silkscreen clearance
  there, it is further along that side of the can. Without any place it is left out, with a note. With the setting `silk_polarity` at `half`, the
  half of the can on the side of the negative lead is filled instead. The lands cut that half and the
  area of 1.14.
- **FP-ART-1.16** The outline of a box header has no angled corner on the silkscreen. It goes in around
  the opening for the key of the plug, which is on the side of pin 1, or at the mating end of one at a
  right angle. Where lands lie in the opening, its end is 0.5 mm further in than their clearance.
- **FP-ART-1.5** A part without polarity has no dot and no angled corner on any layer.
- **FP-ART-1.6** Every generated footprint has a courtyard, on the courtyard layer of the KiCad and
  Altium libraries too. It is a rectangle around the lands, holes and the part at its largest, with
  all that sticks out of its body. The marks of pin 1 can lie outside it. It is larger by the
  [courtyard excess](LANDS.md#2-fillet-goals) on every side and rounded outward to 0.01 mm. Its line
  is 0.05 mm wide, or as the setting `courtyard_width` has it.
- **FP-ART-1.7** Three texts are placed: `REF**` on the silkscreen, 0.7 x 0.7 mm with lines of 0.1 mm,
  0.1 mm above the courtyard; the footprint's name on the fabrication layer, 1 mm high, its middle
  0.6 mm below the courtyard; and `${REFERENCE}` at the centre of the fabrication layer, a quarter of
  the body's shorter side high, 0.2 to 1 mm. The lines of the last two are 15 % of their height.
  With the setting `text_height` the first two are that high, with lines of 15 % of it, and the third at most.
- **FP-ART-1.8** `footprint.holes` adds unplated holes for pegs and screws, open to the mask. They are round,
  or slots with a `slot_length` above the `diameter`, turned by `slot_rotation`.
- **FP-ART-1.17** `footprint.drawings` adds lines and shapes, up to 1024, at any place within 500 mm of the
  origin: `kind` and geometry as in [SYMBOLS.md](SYMBOLS.md#2-artwork), and a `layer`, which is
  `top_` or `bottom_` with `silkscreen`, `fabrication`, `courtyard`, `solder_mask` or `solder_paste`.
  The first five names also stand without `top_`. `width` is 0.001 to 5 mm; without it silkscreen lines are 0.12 mm,
  courtyard lines 0.05 mm and others 0.1 mm wide. With `filled` the inside of a polygon, rectangle or
  circle is filled, and its line is 0 wide unless given. Nothing cuts or moves these drawings.
- **FP-ART-1.18** `footprint.omit_drawings` leaves out the automatic drawings of `silkscreen`, `fabrication` or
  `courtyard`; the texts stay. A courtyard drawn in place of the automatic one is the footprint's.
- **FP-ART-1.19** With drawings of the spec, the designator and the name of 1.7 stand clear of them too, in the
  middle of what the courtyard and the drawings cover.
- **FP-ART-1.20** `body.at` puts the middle of the body of the family `custom` at a place other than the origin.
  Its outlines, courtyard, markings, 3D model, bottom terminals and exposed pad (without
  `pins.exposed.at`) go with it; lands stay where the spec has them. It is an error with another
  family, whose leads are about the origin.
- **FP-ART-1.9** The footprint's height is the top of the body, or of a chip's end caps, at the
  maximum.
- **FP-ART-1.10** The silkscreen does not cross the courtyard line. Where the courtyard excess leaves
  less room beside the body than the pen is wide, as at density level C, the outline of 1.2 is moved
  in to end at the courtyard. The courtyard itself follows IPC-7352 and does not grow for it.
- **FP-ART-1.11** The setting `silkscreen` chooses where the outline goes. `edge` is that of 1.2, which
  stays in sight beside the package.
- **FP-ART-1.12** `outer` is a closed box around everything: the silkscreen clearance from the bounds of
  the lands and holes, and half the pen from the largest body. The dot of 1.4 stands beside it. The
  courtyard reaches at least the middle of its line, so that the boxes of two parts side by side can
  share one line.
- **FP-ART-1.13** `under` is the outline of the smallest body moved in by half the pen, so that the
  package hides it. Where the middle of the body moves with its size, it is what the smallest, the
  nominal and the largest body all cover. The lands and holes cut it as in 1.2. The dot stays in sight.

## 2. Names

- **FP-ART-2.1** A spec's `name` is used, without the blanks around it. A character that
  a file name cannot have (`/ \ : * ? " < > |` and control characters) becomes `_`, as in an [edit](EDIT.md#1-the-edit): KiCad keeps a footprint in a file of its
  name. The marking value `part` keeps the name as it was given. At level A or C, `_DensityA` or
  `_DensityC` follows it.
- **FP-ART-2.2** Without a name, the IPC style builds one from nominal sizes in hundredths of a
  millimetre and the largest height, then `-` and the pad count, the exposed pad's size after `T`, and
  the suffix `M`, `N` or `L`, which is `A`, `B` or `C` for a through-hole part. Where the
  examples have no `-` and count, the names have none:

  | Family | Start | Example |
  | --- | --- | --- |
  | Chip | prefix, `L` and `W` in tenths, `X` height | `RESC1608X55-2N` |
  | Molded flat | prefix, span, width, `X` height | `CAPMP730430X310-2N` |
  | Gull wing, two rows | `SOIC`, `SOP` or `SOT`, pitch, `P`, span, `X` height | `SOIC127P600X175-8N` |
  | Gull wing, four sides | `QFP`, pitch, `P`, both spans, height | `QFP50P900X900X160-48N` |
  | No-lead | `QFN` or `SON`, pitch, `P`, `E`, `D`, height | `QFN50P500X500X100-33T345N` |
  | BGA | `BGA`, count, `C`, pitch, `P`, columns `X` rows, `_`, `E`, `D`, height | `BGA64C50P8X8_500X500X100N` |
  | MELF | prefix, `L` and `D` in tenths | `RESMELF3614N` |
  | Can | prefix, base `E`, or `E` `X` `D`, `X` height | `CAPAE660X800N` |
  | DFN parts | prefix, `E`, `D`, height; `OSCDFN` starts with `e` `P` | `DIODFN100X60X50-2N` |
  | Arrays, corner terminals | prefix, pitch, `P`, `E`, `D`, height | `RESCAXE50P100X200X45-8N` |
  | Other two rows | prefix, pitch, `P`, span, height; `OSC…` has the body `E1` `X` `D` | `SOJ127P1118X376-32N` |
  | Carriers | prefix, pitch, `P`, both spans, height | `PLCC127P1245X1245X457-28N` |
  | Tab | `TO`, pitch, `P`, span, height | `TO229P991X239-3N` |
  | Grids | prefix, count, `C` round or `S` square, pitch, `P`, columns `X` rows, `_`, body, height | `LGA64C80P8X8_700X700X90N` |
  | `PGA` | count, `P` pitch, `C` columns, `R` rows, `L` body, `H` height | `PGA100P254C10R10L2700X2700H450B` |
  | Axial | prefix, `V` if standing, hole spacing, `W` lead, `L` body, `D` or `T` `H` | `RESAD1270W60L630D250B` |
  | Radial | prefix, spacing, `W`, `D` or `L` `T`, `H` | `CAPPRD350W60D800H1250B` |
  | DIP, SIP | prefix, row spacing or depth, `W`, `P` pitch, `L`, `H`, `Q` pins | `DIP762W46P254L927H533Q8B` |
  | Header, socket | prefix, count, `W`, `P` pitch, `_` rows `X` pins `_` length `X` width `X` height | `HDRV10W64P254_2X5_1270X508X838B` |
  | Transistors on wires | `TO`, pitch or pin circle, `P`, body sizes, height, `-` pins | `TO508P910X660-3B` |
  | Wire jumper, test point | `JUMP` spacing `W`; `TPC` or `TPR` `W` `D` or `L` `H` | `TPCW60D250H500B` |
  | Standoff, spacer | prefix, `M` thread or `P` bore, `D`, `H`, `L` peg, `T` depth or `S` stud | `STDIM300D600H300L140N` |
  | Block with a level bore | prefix, `M` or `P`, `X` `E`, `Y` `D`, `H` | `STDIRAM300X700Y500H500N` |
  | The same with pins | `SPCPRA`, `P`, `X` `E`, `Y` `D`, `H`, `L` pins | `SPCPRAP330X433Y700H700L100M` |
  | Custom | prefix or `PKG`, `E`, `D`, height | `TO252655X610X239-3N` |

- **FP-ART-2.3** A two-row gull-wing package is `SOT` when its body is under 2.0 mm wide, or when it has
  at most 6 positions at more than 1.5 mm pitch. Otherwise it is `SOIC` from 1.27 mm pitch and `SOP`
  below.
- **FP-ART-2.4** The pad count is that of the pins after the pin map, and the exposed pad, so
  joined pins that share one land count once. An extra pad counts whatever its number is.
- **FP-ART-2.5** The setting `naming = "kicad"` gives names in the style of the KiCad libraries, such as
  `SOIC-8_3.9x4.9mm_P1.27mm`, `QFN-32-1EP_5x5mm_P0.5mm_EP3.45x3.45mm`, `R_0603_1608Metric` and `SOT-23`.
  The number is that of the package's pins: joined ones count singly and missing ones do not, so an
  SO-8 with four fused pins stays `SOIC-8`. A chip has the code of the size whose code
  or usual measure, such as 2.0 x 1.25 mm for `2012`, is within 0.06 mm of its nominal length and
  width. A BGA with two pitches gives both, X first: `P0.65x0.5mm`, and `C65X50P` in the IPC style.
  One under a metal cover is an `FCBGA`.
  A two-lead part starts with the letters of its class: `C`, `CP` for a polarized capacitor, `D`, `L`,
  `R`, `RV`, `TH`, `Fuse`, `LED`. A prefix without such a class stands as it is.
  At level A or C, `_DensityA` or `_DensityC` follows.
- **FP-ART-2.6** The description is the spec's, or the IPC name with the density level, or with
  "lands as drawn". The keywords are `footprint.tags` and the outline's id.

## 3. Precedence

- **FP-ART-3.1** What a spec says about its package wins over the settings: `name`, a pad's `shape` and
  `footprint.shape`, `body.marking_direction`, `footprint.ipc.density` and `footprint.ipc.heels`.

## 4. House style

`Settings`, the options of `fptool` and the previewer's panel are the same choices.

| Setting | Values | Default |
| --- | --- | --- |
| `density` | `A`, `B`, `C` | `B` |
| `heels` | `goals`, `equation` | `goals` |
| `naming` | `ipc`, `kicad` | `ipc` |
| `pads` | `rounded`, `square` | `rounded` |
| `exposed_pads` | `rounded`, `square` | `rounded` |
| `paste` | `rounded`, `square` | `rounded` |
| `exposed_pin1_corner` | true, false | false |
| `silkscreen` | `outer`, `edge`, `under` | `edge` |
| `silk_pin1_corner` | true, false | true |
| `silk_polarity` | `plus`, `half` | `plus` |
| `markings` | `along`, `across` | `along` |
| `vias` | `package`, `always`, `never` | `package` |
| `via_drill`, `via_diameter` | millimetres | the spec's |
| `silk_width`, `fab_width`, `courtyard_width` | millimetres | 0.12, 0.1 and 0.05 |
| `text_height` | millimetres | 0.7 on the silkscreen, 1 on the fabrication layer |
| `least_gap`, `exposed_clearance` | 0 to 1000 mm | 0.125, 0.2: see [LANDS.md](LANDS.md#4-clearances) |
| `drill_step` | 0.001 to 1000 mm | 0.05 |

- **FP-ART-4.1** Rounded pads have a radius of a quarter of their shorter side, at most 0.25 mm. A
  radius that the spec states is not limited to that.

## Known gaps

- The IPC names add the pad count to chips and molded two-pin parts, which IPC-7352 does not.
- A BGA's name has `C` for collapsing balls also with `non_collapsible_balls`.
- The silkscreen is cut by the bounds of a land, not by its outline.

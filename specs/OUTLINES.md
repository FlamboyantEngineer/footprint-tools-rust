# Built-in outlines

Main tests: the tests of [`src/jedec.rs`](../crates/footprint-tools/src/jedec.rs), which generate
every outline at every pick, and [`tests/package/density.rs`](../crates/footprint-tools/tests/package/density.rs).

## 1. Use

- **FP-OUT-1.1** `jedec = "<id>"` names an outline. The id is matched without regard to case, and a
  metric chip code is accepted with an `M` behind it: `1608M` is `0603`.
- **FP-OUT-1.2** An unknown id is `Error::UnknownOutline`.
- **FP-OUT-1.3** The outline gives the family, unless the spec names one, and every row of the table
  that the spec lacks.
- **FP-OUT-1.4** The outline's pin numbers, empty positions and lead widths apply only when the family is
  the outline's own. A spec's `pins.numbers` and its overrides win, the latter key by key: a spec that
  only moves the tab of a `SOT-223` keeps its width. The empty positions of a ball pattern give way to a
  spec's own `pins.missing`, and to `pins.numbers`, which says of every position whether it is there.
- **FP-OUT-1.5** The id is added to the footprint's keywords, as the outline spells it.
- **FP-OUT-1.6** `jedec::outlines()` and `fptool list` give every outline with its standard and description.
  They are made once and shared; `jedec::find` borrows one. As JSON an outline has the keys `jedec`,
  `standard`, `description`, `aliases`, `family` and `dims`.
- **FP-OUT-1.7** `jedec::search(query)` gives the outlines that every word of the query is in, regardless
  of case: in the id, the standard, the description, another name, or a kind of package with its pin
  count, such as `SOIC-8`. A full package name goes to `lookup::find`, see [NAMES.md](NAMES.md).
- **FP-OUT-1.8** `jedec::catalog::groups()` has every type of package that can be made, by group, for a host
  that lets a person choose: at least one for each family and each form of name. An entry has a title
  and its source, which is an outline, a name or a spec in TOML. Each outline is in one entry of its own
  type, or stands behind the one it is a copy or a lying form of (`Entry::also`).
  `catalog::mounted` gives the outline of the same part that stands or lies.
- **FP-OUT-1.9** Pads that the outline places itself (the second row of `MO-247-…` and `MO-257-…`, all pads of `MO-364-…` and
  `TO-276-…`) keep their size and their distance from the edge they are at when the spec gives another `D` or `E`,
  the land as the metal. A pad in a corner keeps both distances.

## 2. The outlines

There are 2,308. `fptool list` prints them all with their sizes. An id is the standard's variation where
that is how the package is known, and otherwise its common name.

| Ids | Family | Standard |
| --- | --- | --- |
| `008004`, `01005`, `0201` to `3640`, and wide ones such as `0612` | `chip`, prefix `RESC` | EIA-198, IEC 60115-8 |
| `2X0402-CONVEX` to `4X1206-CONVEX` (arrays; also without the ending), and with `-CONCAVE` | `chip_array` | typical |
| `FEEDTHROUGH-0402` to `-2220`, and `-0603-WIDE` with wide side terminals | `chip_feedthrough` | datasheets |
| `RESISTOR-SIP-4` to `-14` (dipped arrays) | `single_in_line` | datasheets |
| `DIODE-…`, `BRIDGE-…`, `LED-0201` to `LED-1206`, `LED-0404-4` to `LED-1210-4` | `chip_array`, and `chip` for those LEDs with two caps | datasheets |
| `FUSE-…` | `chip` | datasheets |
| `INDUCTOR-MOLDED-…`, `-SHIELDED-…`, `-TOWER-…`, `-CORNER-…`, `-BASE-…` | `molded_flat`, `can` | datasheets; terminals of the corner form typical |
| `MMU0102`, `MMA0204`, `MMB0207`; `DO-213AA`, `DO-213AB`, `DO-213AC`, `MICROMELF` | `melf` | EN 140401-803; JEDEC DO-213 |
| `EIA-1608-10` to `EIA-7361-38` (tantalum) | `molded_flat`, prefix `CAPMP` | EIA-535BAAC |
| `CAPAE-3x5.4` to `CAPAE-18x21.5`, `HC-49-SMD` | `can` | typical |
| `DO-214BA`, `DO-219AA`, `-AC`, `-AE`, `DO-221AA` to `-AC`, `DO-221BA` to `-BC`, `SC-80`, `SC-90A`, `SC-104B` | `molded_flat` | JEDEC DO-214, DO-219, DO-221, JEITA |
| `SMA`, `SMB`, `SMC`, `SMF`, `SMP`, `MICROSMP`, `SOD-123F`, `-123W`, `-128`, `-323F`, `-523`, `-723`, `-923` | `molded_flat` | JEDEC DO-214, DO-219, DO-220, DO-221, JEITA SC-79, SC-90, SC-104 |
| `SOD-123`, `SOD-323`, `DO-215AA` to `-AC`, `-AE`, `-BA`, `SC-77A`, `SC-78` | gull wing, two rows | JEDEC DO-215, JEITA SC-76 to SC-78 |
| `MS-012-…`, `MS-013-…` (SOIC), `MO-046-…`, `MO-059-…`, `MO-099-…`, `MO-120-…`, `MO-174`, `MO-175-…`, `MO-180-…` (SOP) | gull wing, two rows | JEDEC, as the id |
| `TSSOP-8` to `-28`, `MO-153-…`, `MO-194-…` | gull wing, two rows | JEDEC MO-153, MO-194; `T` after the letters has metal below |
| `MSOP-8`, `MSOP-10`, `MO-187-…`, `MO-345-…`; `MO-150-…`, `MO-137-…`, `MO-118-…`, `MO-117-…`, `MO-152-…`, `MO-154-…`, `MO-164-…`, `MO-271-…`, `MO-272-…`, `MO-286-…` (SSOP) | gull wing, two rows | JEDEC, as the id; MO-187 |
| `MO-142-…`, `MO-183-…`, `MO-259-…` (TSOP I); `TSOP-II-28` to `-86`, `MS-024-…`, `MS-025-…`, `MO-135-…`, `MO-182-…`, `MO-249-…`; `MO-119-…`, `MO-155-AA`, `MO-223-…` | gull wing, two rows | JEDEC, as the id; MS-024 |
| `SOT-23`, `-5`, `-6`, `-8`, `TSOT-23-3`, `-5`, `-6`, `-8`, `SC-70`, `-5`, `-6`, `-8`, `SOT-143`, `SOT-343`, `SOT-223`, `-5`, `-6`, `-8`, `SOT-416`, `SOT-523`, `SOT-26-SC-74`, `SOT-346`, `SOT-23W` | gull wing, two rows | JEDEC TO-236, MO-178, MO-193, MO-203, TO-253, TO-261, JEITA SC-59, SC-70, SC-74, SC-75 |
| `TO-236-AA`, `HSOT-23-6`, `SC-59B`, `SC-61A`, `SC-75A`, `SC-82`, `-AA`, `-AB`, `SC-95`, `SC-96` | gull wing, two rows | JEDEC TO-236, MO-370, JEITA |
| `SOT-89`, `TO-243-AB`, `TO-252-3`, `-5`, `TO-263-3` to `-7`, `-9`, `SOT-426`, `TO-268-3`, `TO-277A`, `TOLL`, `LFPAK-33`, `-56`, `-88` | `tab` | JEDEC TO-243, TO-252, TO-263, TO-268, TO-277, TO-283, MO-235, MO-299 |
| `TO-252-AB`, `-AC`, `-AE`, `TO-263-AA`, `-AC`, `-CB`, `TO-278-AA` to `-BC`, `TS-003-AA`, `TS-005-AA`, `MO-169-AA` to `-BD`, `MO-235-AB`, `-AC`, `MO-306-AA`, `MO-319`, `MO-327-BA`, `-BB`, `SC-97`, `SC-98`, `SC-98AA`, `-98AB` | `tab` | JEDEC registrations of the same names, JEITA ED-7500A |
| `LQFP-…`, `TQFP-…`; `PQFP-…`, `MS-022-…`, `MS-029-…`, `MO-071-…`, `MO-108-…`, `MO-112-…`, `MO-189-…` (metal below; `-1` with two rows), `MO-212-AA` | gull wing, four sides | JEDEC MS-026, a few sizes typical; MS-022, MS-029 and as the id |
| `QFN-…`, `WQFN-…`, `UQFN-…`, `MO-241-AA` to `-AC`, `MO-251-…`, `MO-254-…`, `MO-255-…`, `MO-263-…`; `DFN-…`, `UDFN-8-3x2-0.5`, `MO-240-AA` to `-DA`, `MO-245-…`, `MO-232-AA` | no-lead | JEDEC MO-220, MO-248, MO-288, MO-241, MO-251, MO-254, MO-255, MO-263; MO-229, MO-240, MO-245, MO-232 |
| `MO-196-…`, `MO-197-…`, `MO-209-…`, `MO-252-…`, `MO-287-…`, `MO-236-BA`, `-DA` (SON without a pad) | no-lead | the JEDEC registration of the id |
| `MO-247-…`, `MO-257-…` (QFN with two rows on every side) | no-lead with extra pads | JEDEC MO-247, MO-257 |
| `MO-364-A`, `-B` (joined terminals); `TO-276-AA` to `-AC` (`SMD-0.5`, `SMD-1`, `SMD-2`) | `custom` with extra pads | JEDEC MO-364, TO-276 |
| `MO-340-…` (`DFN1010-3`, `DFN1110-3`, `DFN1412-3`), `MO-343-…` (`SOD-882D`, `DFN1608-2`), `MO-236-AA` to `-AD`, `-EA` | `dfn` | JEDEC MO-340, MO-343, MO-236 |
| `SC-102`, `SC-103` | `dfn` | JEITA |
| `DFN1006-2`, `-3`, `DFN0603-2`, `XTAL-2016-4` to `-5032-4`, `OSC-3225-4` to `-7050-4` | `dfn` | typical |
| `XTAL-5032-2`, `XTAL-6035-2`, `XTAL-8045-2` (ceramic lid) | `chip_array` | datasheets |
| `MS-023-…`, `MS-027-…`, `MO-077-AF`, `MO-088-…`, `MO-091-…`, `MO-105-AA`, `MO-121-…`, `MO-123-AA`, `MO-124-…`, `MO-165-…`, `MO-181-AA`, `MO-199-…` (SOJ) | `small_outline` | the JEDEC registration of the id |
| `MS-018-AA` to `-AG`, `MS-016-AA` to `-AE`, `MO-047-AH`, `MO-087-…` (PLCC); `LCC-16` to `-84`, `MO-041-…`, `MS-014-…` (LCC) | `chip_carrier` | JEDEC MS-018, MS-016, MO-047, MO-087; MS-004, MO-041, MS-014 |
| `MO-082-…`, `MO-084-…`, `MO-114-…` (CQFP) | `chip_carrier` | JEDEC MO-082, MO-084, MO-114 |
| `BGA-…` | `bga`, and `grid_array` for those that end in `-STAGGERED` | JEDEC MS-034, MS-028, MO-192, -195, -205, -207, -210, -211, -216, -225, -234, -246, -261, -275, -276, -284, -285, -295, -298, -301, -304, -307, -308, -311, -313, -317, -318, -321, -322, -323, -328, -330, -336, -338, -342, -344, -350, -352, -360, -361, -363, -365, -367, -373, -376, -377 |
| `FCBGA-…` (metal cover, raised at 0.8 mm and flat at 1.0 mm) | `bga` | typical |
| `CBGA-…` (ceramic) | `bga` | JEDEC MO-156, MO-157 |
| `CGA-…` (columns) | `grid_array`, prefix `CGA` | JEDEC MO-158, MO-159 |
| `MS-017-AA` to `-AM` (ceramic pin grids) | `grid_array`, prefix `PGA` | JEDEC MS-017 |
| `DIP-4` to `DIP-64`; `CDIP-8` to `-40`; `OSC-DIP-8`, `-14` | `dual_in_line` | JEDEC MS-001, MS-010, MS-011, MO-001, MO-015, MO-016, MO-095; ceramic: MS-030, MS-032, MO-036 |
| `MS-001-…`, `MS-010-…`, `MO-001-…`, `MO-015-AN`, `MO-016-…`, `MO-024-…`, `MO-095-…`, `MO-122-…` (other DIPs); `MS-019-…`, `MS-020-…`, `MS-021-AA`, `MO-026-…` (shrink DIPs); `MS-030-…`, `MS-031-AA`, `MS-032-AC`, `MO-103-…` (ceramic); `MS-015-…`, `MO-037-AA`, `MO-038-…`, `MO-039-AA` (leads on the sides) | `dual_in_line`, the last with the prefix `DIPC` | JEDEC, by their ids |
| `ZIP-16` to `-40`; `SC-71`, `SC-72` | `single_in_line` | JEDEC MO-054, MO-072; JEITA |
| `SIP-4` to `-14`; `SC-51`, `TO-92`, `-WIDE`, `-TRIANGLE`, `-WIDE-TRIANGLE`, `-2`, `-MINI`, `TO-92L`, `TO-92S` | `single_in_line` | typical; JEDEC TO-226, JEITA SC-51 |
| `TO-126-2`, `-3`, `TO-218-2` to `-7`, `TO-220-2` to `-15`, `TO-220F-2` to `-9`, `TO-247-2` to `-5`, `TO-247-AA`, `-AB`, `-AC`, `-AE`, `TO-251-2`, `-3`, `-AB`, `TO-262-3`, `-5`, `TO-264-2`, `-3`, `-5`, `TO-3P-3`, `TO-3PB-3`, `TO-254-3`, `TO-257-3`, `-AB`, `TO-258-3`, `TO-267-3`, `TO-273-3`, `TO-274-3`, `TO-281-2`, `-3`, `MO-048-…`, `MO-168-…`, each also with `-LYING` and, where it has a hole, `-FACE-DOWN` | `flange` | JEDEC TO-218 to TO-281, MO-048, MO-093, MO-096, MO-168, MO-218, TS-001; JEITA SC-65, SC-67 |
| `GBU`, `GBL`, `KBP`, `KBL`, `KBU` (bridges in line) | `flange` | typical |
| `TO-3`, `TO-66`, and `TO-5`, `-8`, `-11`, `-17`, `-18`, `-38`, `-39`, `-46`, `-52`, `-72`, `-75`, `-78`, `-80`, `-99`, `-100`, `-101` with their pin counts, `TO-205-AF`, `TO-206-AD`, `MO-006-AG`, `-AH` | `round_can` | JEDEC TO-204 to TO-206, TO-213, TO-233, MO-002, MO-006 |
| `WOB`, `WOB-9.8`, `KBPC1`, `KBPC6`, `BR-15.2`, `BR-15.7`, `BR-19` (bridges) | `round_can`, prefix `BR` | typical |
| `DO-34`, `DO-35`, `DO-41`, `DO-15`, `DO-201AD`, `DO-201AE`, `A-405`, `P600`; `DO-7`, `DO-14`, `DO-16`, `DO-26`, `DO-29`, `DO-32`, `DO-39`, `DO-201AA`, `DO-204AK` to `DO-204AR`, `SC-47`, `SC-54`; `DIN0204` to `DIN0922` | `axial` | JEDEC DO-204, DO-201; JEITA; DIN 44061 |
| `CAP-RADIAL-4x7` to `-22x40`, `CAP-FILM-7.2x2.5x6.5` to `-57.5x35x50-4` (the last figure is a count of 4 leads), `LED-1.8MM` to `LED-10MM`, `LED-SUPERFLUX-3MM`, `-5MM`, `LED-RECT-5X2`, `LED-SIDE-4.5X1.6`, `HC-49-U`, `HC-49-US` | `radial` | typical |
| `HSOP-8` to `-54`, `HSSOP-10-UP`, `-36-UP`, `PowerSSO-24`, `-36`, `HTSSOP-32-UP`, `-44-UP`, `HDSOP-10-UP`, `-16-UP`, `-22`, `-22-UP`, `-22-AC-UP`; `-UP` has the metal in the top; `MO-166-AB`, `MO-184-…`, `MO-226-AA`, `MO-230-…`, `MO-359-…` | gull wing, two rows | JEDEC MO-166, MO-332, MO-351, MO-354 and typical; as the id |
| `SOP-4`, `-4-1.27`, `-4-3.8`, `LSOP-4`, `TO-269AA`, `ABS`, `DFS`, `SMDIP-4` to `-16` (optocouplers and bridges) | gull wing, two rows | JEDEC TO-269, typical |
| `SOT-553`, `-563`, `-665`, `-666`, `-723`, `-963`, `SOT-89-5` | `small_outline`, prefix `SOTFL` | JEDEC MO-293, JEITA SC-105, typical |
| `SOT-323F`, `SOT-490`, `SC-81`, `SC-105AB`, `-B`, `SC-106A` to `-D`, `SC-107A`, `-BA`, `MO-293-X1BBE`, `-X2CDF`, both also with `-1`, `MO-293-UDAD` | `small_outline`, prefix `SOTFL` | JEDEC MO-293, JEITA |
| `LED-3528-2`, `-4`, `-6`, `LED-5050-4`, `-6`, `LED-3535-4`, `LED-2020-4`, `LED-2835`, `LED-3014`, `LED-3030`, `LED-5730` | `small_outline`, prefixes `LEDSOL`, `LEDSOFL` | typical |
| `STANDOFF-M1.6-0.5` to `STANDOFF-M4-10` (thread, height), `STANDOFF-M1.6-…-SHORT-PEG`, `STANDOFF-BLIND-M1.6-…`, also `-PIN` and `-PEG`, `STANDOFF-STUD-M3-…`, `STANDOFF-REVERSE-M3-…` (length below), `STANDOFF-RIGHT-ANGLE-M3`; `SPACER-2.25-1` to `SPACER-4.5-10` (bore, height), `SPACER-REVERSE-3.2-…`, `SPACER-RIGHT-ANGLE-3.3`, also `-PIN` | `standoff` | datasheets |

- **FP-OUT-2.1** Chip heights are those of thick-film resistors. A capacitor or inductor gives its own
  `T` and prefix.
- **FP-OUT-2.2** Exposed pads (`D2`, `E2`), and what an outline calls typical in its standard's
  name, such as the height of ball grids, are usual values. The standards have a range for the pad of
  each variation, but many parts have another one, some a larger one. The datasheet's rows should
  replace them.
- **FP-OUT-2.3** `SOT-23`, `SC-70`, `SOT-223` and flange-mounted transistors have no pin 1 mark on the
  body: their leads tell the orientation.
- **FP-OUT-2.4** Outlines with leads cut off or left out are laid out with all positions and numbered
  as the part is: a `SOT-23` has six positions with three missing. A tab has a number of its own: 4 on
  a `SOT-223` and `SOT-89`. Where a lead is cut off before a tab, the tab has the number of
  that lead: 2 on a `TO-252-3`, 3 on a `SOT-426`. `MO-155-AA` has pins 1 and 2 on the side with two leads. The `MS-024` and
  `MS-025` bodies with leads left out keep the numbers of all positions, and `MO-223-AB` counts its
  five leads.
- **FP-OUT-2.5** An outline can have pads that its family does not place: the second row of a `MO-247`,
  every pad of a `custom` one. They are `pins.extra` of a
  spec that lists none and whose family is the outline's. The two rows are numbered `A1` and `B1` on
  as `pins.rename` has it, their corners `D1` on, and the exposed pad `EP`. A spec with `pins.numbers` or a
  `pins.rename` of its own has its numbers instead, and so has a merged pin with a `number`.
- **FP-OUT-2.6** The limits of a row are in order, and the leads of a dual-in-line outline fit the
  length of its body.
- **FP-OUT-2.7** The leads of a flange-mounted outline fit the width of its body, and its hole is
  within its flange.
- **FP-OUT-2.8** The id of a grid has the count of its contacts, its body and its pitch, across the
  columns first: `BGA-200-10x14.5-0.8x0.65`. The contacts are those of the standard's pattern, whose
  empty positions have no land. Where two grids agree in all of these, the later one's id ends with its
  columns and rows: `BGA-78-9x11-0.8-10x13`. The pins of `MS-017-…` stand in rings around the cavity.

## Known gaps

- A standard's variation that is not listed is found by its [IPC name](NAMES.md#2-ipc-names), or made
  from its family and rows.
- Headers and ceramic flat packs have no outline: their sizes vary by part. Headers get
  [usual sizes](FAMILIES.md#8-through-hole-forms) instead.
- Ball grids with columns or zones at two distances, land grids with lands of two sizes and packages
  with lands on their top have no outline.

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

There are 493. `fptool list` prints them all with their sizes. An id is the standard's variation where
that is how the package is known, and otherwise its common name.

| Ids | Family | Standard |
| --- | --- | --- |
| `008004`, `01005`, `0201` to `3640`, and wide ones such as `0612` | `chip`, prefix `RESC` | EIA-198, IEC 60115-8 |
| `2X0402` to `4X1206` (arrays) | `chip_array` | typical |
| `MMU0102`, `MMA0204`, `MMB0207`; `DO-213AA`, `DO-213AB`, `MICROMELF` | `melf` | EN 140401-803; JEDEC DO-213 |
| `EIA-1608-10` to `EIA-7361-38` (tantalum) | `molded_flat`, prefix `CAPMP` | EIA-535BAAC |
| `CAPAE-3x5.4` to `CAPAE-18x21.5`, `HC-49-SMD` | `can` | typical |
| `SMA`, `SMB`, `SMC`, `SMF`, `SOD-123F`, `-323F`, `-523`, `-723`, `-923` | `molded_flat` | JEDEC DO-214, DO-219, JEITA |
| `SOD-123`, `SOD-323` | gull wing, two rows | JEITA |
| `MS-012-AA` to `-AC`, `MS-013-AA` to `-AF` (SOIC) | gull wing, two rows | JEDEC MS-012, MS-013 |
| `TSSOP-8` to `-28`, `MO-153-…`, `MO-194-…` | gull wing, two rows | JEDEC MO-153, MO-194 |
| `MSOP-8`, `MSOP-10`; `MO-150-…`, `MO-137-…`, `MO-118-…` (SSOP) | gull wing, two rows | JEDEC MO-187, MO-150, MO-137, MO-118 |
| `MO-142-…` (TSOP I); `TSOP-II-28` to `-86`; `MO-119-AC`, `MO-155-AA` | gull wing, two rows | JEDEC MO-142, MS-024, MO-119, MO-155 |
| `SOT-23`, `-5`, `-6`, `-8`, `TSOT-23-5`, `-6`, `-8`, `SC-70`, `-5`, `-6`, `-8`, `SOT-143`, `SOT-343`, `SOT-223` | gull wing, two rows | JEDEC TO-236, MO-178, MO-193, MO-203, TO-253, TO-261 |
| `SOT-89`, `TO-252-3`, `-5`, `TO-263-3`, `-5`, `-7`, `TO-268-3`, `TO-277A`, `LFPAK-56` | `tab` | JEDEC TO-243, TO-252, TO-263, TO-268, TO-277, MO-235 |
| `LQFP-…` and `TQFP-…`, 28 sizes each; `PQFP-…` | gull wing, four sides | JEDEC MS-026, MS-022, MS-029 |
| `QFN-…`, `MO-241-AA` to `-AC`; `DFN-…`, `MO-240-AA` | no-lead | JEDEC MO-220, MO-241, MO-229, MO-240 |
| `DFN1006-2`, `-3`, `DFN0603-2`, `XTAL-2016-4` to `-5032-4`, `OSC-3225-4` to `-7050-4` | `dfn` | typical |
| `MS-023-…`, `MS-027-…` (SOJ) | `small_outline` | JEDEC MS-023, MS-027 |
| `MS-018-AA` to `-AF`, `MS-016-AE` (PLCC); `LCC-20` to `-68` | `chip_carrier` | JEDEC MS-018, MS-016, MS-004 |
| `BGA-…` | `bga` | JEDEC MS-034, MS-028, MO-192, -195, -205, -207, -211, -225, -275 |
| `DIP-4` to `DIP-64`; `CDIP-8` to `-40`; `OSC-DIP-8`, `-14` | `dual_in_line` | JEDEC MS-001, MS-010, MS-011, MO-095; MIL-STD-1835 |
| `SIP-4` to `-14`, `TO-92`, `TO-92-WIDE` | `single_in_line` | typical; JEDEC TO-226 |
| `TO-126-3`, `TO-218-3`, `TO-220-2`, `-3`, `-5`, `TO-247-2`, `-3`, `TO-251-3`, `TO-262-3`, `TO-264-3`, `TO-3P-3`, each also with `-LYING` | `flange` | JEDEC TO-218 to TO-264, JEITA SC-65 |
| `TO-3`, `TO-5-3`, `TO-8-3`, `TO-18-3`, `TO-39-3`, `TO-46-3`, `TO-72-4`, `TO-78-8`, `TO-99-8`, `TO-100-10` | `round_can` | JEDEC TO-204 to TO-206, TO-233, MO-002, MO-006 |
| `DO-34`, `DO-35`, `DO-41`, `DO-15`, `DO-201AD`, `P600`; `DIN0204` to `DIN0922` | `axial` | JEDEC DO-204, DO-201; DIN 44061 |
| `CAP-RADIAL-4x7` to `-22x40`, `LED-1.8MM` to `LED-10MM`, `LED-RECT-5X2`, `LED-SIDE-4.5X1.6`, `HC-49-U`, `HC-49-US` | `radial` | typical |

- **FP-OUT-2.1** Chip heights are those of thick-film resistors. A capacitor or inductor gives its own
  `T` and prefix.
- **FP-OUT-2.2** Exposed pads (`D2`, `E2`), all BGA rows and every outline called typical in its
  standard's name are usual values: no standard fixes them. The datasheet's rows should replace them.
- **FP-OUT-2.3** `SOT-23`, `SC-70`, `SOT-223` and flange-mounted transistors have no pin 1 mark on the
  body: their leads tell the orientation.
- **FP-OUT-2.4** Outlines with leads cut off or left out are laid out with all positions and numbered
  as the part is: a `SOT-23` has six positions with three missing. A tab has a number of its own: 4 on
  a `SOT-223` and `SOT-89`, 3 on a `TO-252-3`.

## Known gaps

- A standard's variation that is not listed is found by its [IPC name](NAMES.md#2-ipc-names), or made
  from its family and rows.
- Pin grid arrays, headers and ceramic flat packs have no outline: their sizes vary by part.

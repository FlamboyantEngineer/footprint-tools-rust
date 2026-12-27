# Where the IPC values come from

This page names the source of each value and rule that the library takes from an IPC standard. The
rules themselves are written out in [specs/LANDS.md](../specs/LANDS.md), in this project's own words.
It is an index, not a summary of the standards: buy those from [IPC](https://www.ipc.org) for their
text, figures and the rules this library does not use.

The main source is **IPC-7352**, *Generic Guideline for Land Pattern Design*, May 2023.

| What the library uses | Rule | In IPC-7352 |
| --- | --- | --- |
| Span between the heels and its statistical spread | [FP-LAND-1.2](../specs/LANDS.md#1-a-pair-of-lands) | §3.1.1 |
| Land spans and width from the goals | [FP-LAND-1.1](../specs/LANDS.md#1-a-pair-of-lands) | §3.1.4, equations 3-5 to 3-7 |
| Density levels | [FP-LAND-2.1](../specs/LANDS.md#2-fillet-goals) | §1 |
| Round-off of the lands | [FP-LAND-1.5](../specs/LANDS.md#1-a-pair-of-lands) | §3.2, the table of the terminal |
| Goals and courtyard of gull wings, also those of headers on the board, and the reduced heel | [FP-LAND-2.2, 2.3](../specs/LANDS.md#2-fillet-goals) | Table 3-1 |
| J-leads | [FP-LAND-1.9, 2.2](../specs/LANDS.md#1-a-pair-of-lands) | Table 3-2 |
| Chips with terminals from 0.50 mm wide | [FP-LAND-2.2](../specs/LANDS.md#2-fillet-goals) | Table 3-3 |
| Chips with narrower terminals | [FP-LAND-2.2](../specs/LANDS.md#2-fillet-goals) | Table 3-4 |
| MELF | [FP-LAND-2.2](../specs/LANDS.md#2-fillet-goals) | Table 3-5 |
| Castellated and concave terminals | [FP-LAND-2.2](../specs/LANDS.md#2-fillet-goals) | Table 3-6 |
| Butt leads | [FP-LAND-2.2](../specs/LANDS.md#2-fillet-goals) | Table 3-7 |
| Metal tabs | [FP-LAND-1.10, 2.2](../specs/LANDS.md#2-fillet-goals) | Table 3-9 |
| Terminals under the body, land grids | [FP-LAND-1.10, 2.2](../specs/LANDS.md#2-fillet-goals) | Table 3-12 |
| Corner terminals | [FP-LAND-1.11, 2.2](../specs/LANDS.md#2-fillet-goals) | Table 3-13 |
| Aluminium cans and two-pin crystals | [FP-LAND-2.2](../specs/LANDS.md#2-fillet-goals) | Table 3-14 |
| Inward L leads of molded parts | [FP-LAND-2.2](../specs/LANDS.md#2-fillet-goals) | Table 3-8 |
| No-lead packages | [FP-LAND-2.2](../specs/LANDS.md#2-fillet-goals) | Table 3-10 |
| Balls: land factors and courtyard | [FP-LAND-3.1 to 3.3](../specs/LANDS.md#3-balls) | Table 3-11 |
| Flat leads | [FP-LAND-2.2](../specs/LANDS.md#2-fillet-goals) | Table 3-15 |
| Courtyard around lands and body | [FP-ART-1.6](../specs/FOOTPRINT.md) | §3.3 |
| IPC-style names | [FP-ART-2.2](../specs/FOOTPRINT.md) | §3.4, table 3-16 |
| Names of through-hole parts | [FP-ART-2.2](../specs/FOOTPRINT.md) | §4, its table of names |
| Hole for a lead | [FP-LAND-6.1](../specs/LANDS.md#6-through-holes) | §4.4.1, tables 4-1 and 4-2 |
| Hole by board thickness | [FP-LAND-6.3](../specs/LANDS.md#6-through-holes) | §4.4.1, table 4-3 |
| Pad around a hole | [FP-LAND-6.2](../specs/LANDS.md#6-through-holes) | §4.4.2, table 4-4 |
| Paste over a whole exposed pad by default | `spec.rs`, `family.rs` | §5.3 |

Two values come from other editions:

| What the library uses | Rule | Source |
| --- | --- | --- |
| Optional fabrication and placement tolerances | [FP-LAND-1.8](../specs/LANDS.md#1-a-pair-of-lands) | IPC-7351B, June 2010, §3.1.5 |
| Largest default corner radius, 0.25 mm | `package.rs` | IPC-7351C |
| Bends and straight ends of axial leads | [FP-FAM-8.1](../specs/FAMILIES.md#8-through-hole-forms) | J-STD-001 |

## Where the library departs from IPC-7352

- The inner edges are measured from the least heel span by default, not the greatest one of equation
  3-6 (FP-LAND-1.3). `heels = "equation"` follows the equation.
- The toe of a low chip does not fall below that of the least level (FP-LAND-2.4).
- The outer fillet of inward and castellated terminals is called the toe. Tables 3-6 and 3-8 call it
  the heel.
- Lands of neighbouring leads are kept 0.125 mm apart (FP-LAND-4.3), which is this library's choice.
- The size of a slot for a flat lead (FP-LAND-6.8) is this library's own rule, made from the hole for a
  lead.
- The 0.2 mm between lead lands and an exposed pad (FP-LAND-4.1) is KiCad's, not IPC's.

## Adding a value

Add the value and its rule to the specification, in your own words, and one row here with the section
or table number. Do not copy the standard's sentences, figures or whole tables into this repository.

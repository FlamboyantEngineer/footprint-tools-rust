A package spec is an object with these keys. Unknown keys are errors. `units` (`mm`, `inch` or `mil`) applies to `dims` only; every other length is in millimetres, whatever `units` says.

Schematic symbols have a separate Rust type, `footprint_tools::symbol::SymbolSpec`, with the `symbols` feature. Keep `drawing` and electrical pin names in the symbol spec. The package spec below maps pad numbers. Match them to the symbol's pin numbers.

Orientation: top view, X right, Y up, package centre at the origin, pin 1 at the top left, numbers counter-clockwise. `E`/`E1`/`E2` run along X and `D`/`D1`/`D2` along Y. A drawing turned the other way swaps D and E; a bottom view is mirrored.

- `jedec`: id of a built-in outline. It gives the family and every dimension; rows in `dims` win over it.
- `family`: needed without `jedec`. One of
  - `{"type":"chip","prefix":"RESC"}` (CAPC, CAPPC tantalum, INDC, FUSC): L W T t, b terminals narrower than the chip on top and under it
  - `{"type":"molded_flat","prefix":"SODFL"}` (DIOM, CAPMP, INDM a molded power inductor): D E A L Lp b c
  - `{"type":"gull_wing_dual","pins":8}` (SOIC, TSSOP, SOT-23): A A1 b c D E E1 e L, D3 E3 for metal in the top, E4 where a heat slug reaches the ends of the body with notches D4 deep (or stands out of them, D5 long over all) and A4 its thickness
  - `{"type":"gull_wing_quad","pins_x":16,"pins_y":16}` (QFP): A A1 b c D D1 E E1 e L
  - `{"type":"no_lead_dual","pins":8}` (DFN, SON) and `{"type":"no_lead_quad","pins_x":8,"pins_y":8}` (QFN): A A1 A3 b D E e L, with D2 E2 for the exposed pad, L1 the pullback of the terminals (L, from the edge of the body, contains it), E1 D1 a mold cap smaller than its frame
  - `{"type":"bga","rows":12,"cols":12}`: A A1 b D E e
  - `{"type":"melf","prefix":"RESMELF"}` (DIOMELF): L D t
  - `{"type":"can","prefix":"CAPAE"}` (aluminium electrolytic; XTAL; INDS a shielded power inductor, with `body.form` shielded, tower, corner or base): base E D, A, L span, Lp, b
  - `{"type":"dfn","prefix":"DIODFN","pins":2}` (2 to 4 terminals under a small body; TRXDFN, XTALDFN, OSCDFN): E D A L b e, e1 with 3 or 4, b1 L1 for the single one of 3, L1 terminal 1 of 2, e2 from the middle to the right terminals when they are off centre, b3 T metal up the ends
  - `{"type":"chip_array","prefix":"RESCAXE","pins":8}` (RESCAV concave; DIOCAV, DIOCAF, LEDCAV, LEDCAF for diodes, bridges and LEDs on a small board): e E D A L b, b1 for wider corners, R radius of the half holes, with 2 pins of a diode or bridge E1 length of a raised middle and A3 height of the ends; `{"type":"corner_concave","prefix":"OSCCC"}`: E D A L b
  - `{"type":"small_outline","prefix":"SOJ","pins":28}` (J-leads; SOTFL flat, SOL inward, DIPB butt, CFP flat pack): e b E E1 D A c, E2 between J-lead contacts, b2 their width at the body, L for the others; LEDSOL and LEDSOFL are an LED in a white housing with a round opening D1 or a rectangular one E3 D3
  - `{"type":"chip_carrier","prefix":"PLCC","pins_x":7,"pins_y":7}` (LCC, CQFP): e b b1 E E1 E2 D D1 D2 A, b1 the lead width at the body; LCC: e b L E D A, R of its half holes, h h1 its cut corners. `A1` of a package with J-leads can be the height of the leads at the body, as standards have it (over 0.45 A), with A3 the standoff under the body
  - `{"type":"tab","prefix":"TO","pins":3}` (DPAK, D2PAK, SOT-89; leads left, tab right): e b c L E E1 D A, E2 D2 metal of the tab, L3 beyond the body, b3 its width there, c2 its thickness, D4 b4 its wings at the sides, b2 L2 wider part of the leads at the body, b5 L4 stub of a cut lead; A1 = 0 for flat leads
  - `{"type":"grid_array","prefix":"LGA","rows":8,"cols":8}` (CGA, BGAS, PGA; `staggered`, `square`): A A1 b D E e
  - `{"type":"axial","prefix":"RESAD"}` (DIOAD, CAPPAD, JUMP; `vertical`): b L D, e hole spacing, L2 lead length below the board; `{"type":"radial","prefix":"CAPPRD"}` (CAPRD, CAPRB disc, CAPRR box, LEDRD and LEDRR lamps, `pins` 3 or 4 for several colors, XTALR): b e A, D or L W, L2, and with 4 `pins` e1 for a square of leads
  - `{"type":"dual_in_line","prefix":"DIP","pins":8}`: e eA b b1 c E1 D A A1 L, b3 for half leads at the ends; `{"type":"single_in_line","prefix":"SIP","pins":8}` (ZIP with odd pins at the front, TO for TO-92, RESSIP a dipped resistor array with b1 the pins at the board): e b c D E1 A A1 Q, e1 stagger, e2 pitch at the body
  - `{"type":"flange","prefix":"TO","pins":3}` (TO-220, TO-247, bridges in line; `lying`, `face_down`): e b c D A H H1 P Q Q1 L1, Q to the near side of the leads, b1 b2 lead widths at the body, D2 width of narrower metal, R R1 Q2 notches, e1 or e2 stagger of the even or odd pins; `{"type":"round_can","prefix":"TO","pins":8}` (TO-39, TO-99, TO-3; BR for a square or round bridge, with E its side): D D1 A b e, F1 flange thickness, j k tab
  - `{"type":"header","prefix":"HDRV","rows":2,"pins":5}` (HDRRA right angle; HDRSV and HDRSRA sockets; HDRBV and HDRBRA box headers; SMHDRV, SMHDRSV, SMHDRBV SMT, with VR at the end for a single row that starts on the right): e A, b side of the pins (0.64 at a pitch of 2.54 unless given), D E A2, L below the board, A3 one spacer (`body.spacers`; A and A2 are without them); `{"type":"test_point","prefix":"TPC"}`: b D A
  - `{"type":"custom","prefix":"QFN50P"}`: every pad in `pins.extra`, body from A A1 A3 D E, with D2 E2 for the exposed pad
- `dims`: the datasheet's table. A row is `[min, nom, max]`, `[min, max]`, a number (basic) or text such as `"0.50 BSC"`, `"0.20 REF"`, `"1.75 MAX"`.
- `aliases`: `{"L":"Lp"}` when the datasheet uses another symbol for a row.
- `source`: `{"document","page","revision","outline"}` of the package drawing.
- `name`: footprint name. Leave it out for the IPC name. `description`: one line.
- `pins`: `numbers` (all positions in order), `missing` (`["8","E5:H8"]`: no pad and no lead, and a closed opening in a socket), `rename` (`{"9":"EP"}`), `merge` (`[{"pins":["5","6"],"number":"5","leads":"fused"}]`), `overrides` (`{"4":{"size":[x,y],"offset":[x,y]}}`), `extra` (more pads), `exposed`.
- `pins.exposed` (the family needs D2 and E2 for it): `number`, `at`, `size`, `chamfer`, `paste_grid` (`[columns, rows]`), `paste_size`, `paste_pitch`, `paste_coverage` (without any of these the whole pad gets paste), `vias` (`{"drill","diameter","pitch"}` or `{"drill","diameter","positions":[[x,y]]}`; one of the two is needed), `omit`.
- `pins.extra[]`: `number`, `at`, `size`, `rotation`, `shape` (rect, roundrect, oval, circle), `radius`, `drill` (plated hole), `no_paste`. A free-form pad gives `boxes` (`[[x0,y0,x1,y1]]`, joined) instead of `at` and `size`. `mask_defined` is the copper under the mask around a mask-defined opening, or `metal` its boxes. `terminals` (`[{"edge":"left","at":y,"width":[min,nom,max],"length":[min,nom,max]}]`) draws the metal of the 3D model.
- `footprint`: `drawn` (`{"outer","inner","width"}`, the land pattern the datasheet recommends for a leaded family), `ipc` (`{"density":"A|B|C","heels":"goals|equation"}`), `tags`.
- `footprint.through`: holes of a through-hole family: `hole` and `pad` diameters, `solder` (`flow` or `paste`) and `board` thickness. Without it they follow the lead.
- `footprint.holes`: `[{"at":[x,y],"diameter":d}]`, unplated holes for pegs and screws.
- `model`: `file` (a supplied STEP, VRML or STL model to use instead of the generated one), `rotation` (`[x,y,z]` degrees) and `offset` (`[x,y,z]`), both found by the contacts when left out, and `colors` (`{"body":"#2c2c30","pin_*":"#c4c6ca"}`): part ids to `#rrggbb`. A key ending in `*` is for every id that starts that way, and the longest key wins. The ids are the solids of a generated model, or those the part list gives for a supplied STEP file. Match the listed parts to a photo by their boxes and pads: parts with pads are metal contacts, the largest one is the housing.
- `body`: `color`, `lead_color`, `marking_color` (`#rrggbb` or a name such as `red`), `form` (axial: dog_bone, cylinder, glass, can; lamps: dome, flat_top, side_view; flange: open_tab, metal_back, full_pack, metal_case; round can: window, lens; INDS: shielded, tower, corner, base), `spacers` under an upright header or socket (0 to 8), `cut_corner` of an LED housing (1 to 4), `feet` = false for a film capacitor box flat on the board, `finish` of a lamp (clear, diffused, opaque), `bands` (`["red","violet","gold"]`; without it a resistor gets those of the values `resistance`, `tolerance` and `tempco`, and `[]` is none; an inductor INDAD takes them too).
- `markings`: `[{"name":"part","text":"{part}"}]` with `values` (`{"part":"TPS1689"}`): what is printed on the body. A line can have `face` (top, front, back, left, right; the usual side of the part without it) and `color`. LEDs take none.

Lands follow IPC-7352 from the package dimensions. When the datasheet draws an example board layout, use its lands: `footprint.drawn`, or the `custom` family for pads of unequal shape.

Example, a QFN-32 whose datasheet gives its own thickness and exposed pad:
{"jedec":"QFN-32-5x5-0.5","dims":{"A":[0.8,0.85,0.9],"D2":[3.35,3.45,3.55],"E2":[3.35,3.45,3.55]},"pins":{"exposed":{"number":"33","chamfer":0.4,"paste_grid":[3,3]}},"values":{"part":"ACME42"},"markings":[{"name":"part","text":"{part}"}]}

For a mechanical part use the `custom` family without `pins.extra`, `D2` or `E2`. Give the body width `E`, depth `D` and height `A`. Add unplated mounting holes with `footprint.holes` if needed. With no lands a supplied model uses its own origin and orientation unless `offset` or `rotation` is given.
{"name":"Spacer_6x4","family":{"type":"custom"},"dims":{"A":2,"D":6,"E":4}}

Example, two pads of a custom package:
{"family":{"type":"custom","prefix":"QFN50P"},"dims":{"A":[1.3,1.4,1.5],"A1":[0,0.02,0.05],"A3":"0.2 REF","D":[4.9,5,5.1],"E":[5.9,6,6.1]},"pins":{"extra":[{"number":"1","at":[-2.875,0.5],"size":[0.65,0.25],"terminals":[{"edge":"left","at":0.5,"width":[0.2,0.25,0.3],"length":[0.35,0.45,0.55]}]},{"number":"2","boxes":[[-3.2,-0.6,-2.55,-0.35],[-2.8,-1.2,-2.55,-0.35]]}]}}

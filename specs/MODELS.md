# 3D bodies, leads and markings

Main tests: the tests of [`src/model.rs`](../crates/footprint-tools/src/model.rs),
[`src/solid.rs`](../crates/footprint-tools/src/solid.rs) and
[`src/resistance.rs`](../crates/footprint-tools/src/resistance.rs),
[`tests/package/settings.rs`](../crates/footprint-tools/tests/package/settings.rs) and
[`tests/package/coincident.rs`](../crates/footprint-tools/tests/package/coincident.rs).

## 1. Solids

- **FP-BODY-1.1** A model is a list of named, coloured solids. Every one is closed and faces outward,
  except the marking ink, which is a sheet: flat, or around a body for the bands of an axial or MELF part.
- **FP-BODY-1.2** The names are `body`, `substrate` (BGA), `cover`, `mask_1` and `mask_2` (metal-covered BGA), `base`, `top`, `lid`, `flange`, `back`, `tab` and
  `heatsink`, `seam`, `side_1`, `side_2`, `glaze`, `stub`, `rail_2`, `bar_1` onwards and `corner_1` onwards for other pieces of a body, those of section 6, `polarity_band`, `polarity_stripe` and `polarity_mark`, `pin_<number>` for every lead with its pad's
  number, `pin1_mark`, `marking_<name>`, and `paddle`, `tie_bar`, `die`, `resistive` and `pellet` inside (section 7). Several leads of one pad share a name.
- **FP-BODY-1.3** Each solid has a material: body, metal, substrate or marking.
- **FP-BODY-1.4** Default colours: black mold compound; tan for chips with a `CAP` prefix; near black
  for other chips; the warm gray `#66615E` for chip and molded inductors and beads; white ceramic for resistor arrays and tan for `CAP` ones; dark ceramic for bodies with
  a metal lid, for ceramic grid arrays and for `CDIP`, whose seam is grey; metal for cans, lids, covers and flanges; red for
  `LED` lenses; matte tin for leads, gold for those of headers, of ceramic bodies with a lid and of metal cases on a flange, which are gold too; solder for balls. `body.color`, `body.lead_color` and
  `body.marking_color` replace them, given as `#rrggbb`, `[r, g, b]`, `[r, g, b, a]` or a name: the
  colours of the resistor code, `amber`, and `clear`. A colour that
  does not read, here or in `markings`, is an error: a component outside 0 to 1, or a text that is
  neither a name nor six hexadecimal digits after one `#` or none.
- **FP-BODY-1.11** Standoffs and spacers are plated with the finish `matte-tin` of the material library
  ([REFINE.md](https://github.com/FlamboyantEngineer/pcb-viewer-rust/blob/dev/specs/REFINE.md)), `Solid::plating`: its colour,
  and less shine than other metal. `body.lead_color` or a colour in `model.colors` replaces the plating with
  the usual metal of that colour.
- **FP-BODY-1.5** `model.colors` colours single solids of a generated model by name. See
  [SUPPLIED-MODELS.md](SUPPLIED-MODELS.md#3-parts-and-colours).
- **FP-BODY-1.8** `Model::moved` moves a model with the surfaces that its facets stand for. A marking on the top
  moves with it; one on another side counts from the middle of that side and stays.
- **FP-BODY-1.9** `Solid::joined` makes one closed solid of several that overlap or touch with their faces. Sides that go on
  in each other become one, and curved surfaces stay exact. It has the name and the look of the first.
- **FP-BODY-1.10** Two solids of another colour never show a face in the same place, where a viewer cannot tell which
  is in front and they flicker. Metal at a side of a body stands out of it by 0.005 mm, as in 2.3, and a body with metal
  under it is as much above the board, also when `A1` is 0. Every built-in outline is checked at its three picks, and
  with its inside.

## 2. Leads

- **FP-BODY-2.1** A gull-wing lead leaves the body at the parting line, runs level, slopes down through
  two bends, and has a foot of the picked length that ends at half the picked span. No part of the
  lead goes beyond the span. The foot is measured from the corner where the undersides of slope and
  foot meet, drawn sharp. The slope is 8 degrees from upright, so that the foot is as long at the
  gauge plane, and the rest of the room is level; it leans more only where the foot is too short for
  its bend. The foot lies flat on the board, where standards let it tilt up to 8 degrees. It differs
  from the picked `L` in two cases:
  - More than stands out of the body, `(E - E1) / 2` at the pick, is cut to that without a note. Some
    built-in outlines have such a foot at `Max`.
  - A foot too short to bend the lead in the room there is grows, to 1.12 thicknesses at most. When
    not even that much stands out, the lead is a wall as thick as it stands out.

  A span that is not wider than the body has no lead: `model::check` returns `Error::Invalid` with the
  dimensions, and so does generating at that pick.
  The wide part of a lead with a shoulder ends where its first bend begins at the latest.
- **FP-BODY-2.2** Bends are arcs of a 16-sided circle with a centre-line radius of up to 1.25 times the
  thickness. Where there is no room, or the inner side would have no radius, the corner is plain.
  The bends of round leads and of square pins shade smoothly.
- **FP-BODY-2.3** A no-lead terminal is a box from the body edge inward, `A3` thick, at most 90 % of the
  height. It stands out of the side by 0.005 mm so that it shows. It goes on up to a body that stands
  higher than that, and so does the exposed pad.
- **FP-BODY-2.4** A ball is a sphere that touches the board and is cut flat where it meets the body, at
  `A1`. One with `A1` above 0.985 `b` is wider so that it reaches the body, and one with `A1` above
  1.15 `b` is a column of the diameter `b`. In the mesh it has 8 sides and 3 bands, for packages with many
  balls to stay light; STEP files have the true sphere.
- **FP-BODY-2.5** End caps and the ceramic between them have rounded edges: 12 % of the shorter of width
  and height, at most 0.1 mm.
- **FP-BODY-2.6** An exposed pad is a box, or a prism with a cut corner when it has a `chamfer`. On a
  gull-wing package it is flush with the bottom of the body, 0.005 mm out of it, but never more than
  0.095 mm above the board, and goes 0.1 mm into the body. A slug that reaches the ends of the body
  ([FP-FAM-2.10](FAMILIES.md#2-bodies)) is a prism as thick as it is.
- **FP-BODY-2.7** The lead of a molded flat package is a bar on the board. Under a body whose `A1` is
  above the lead's thickness it also rises, one thickness wide, just inside the body's side into its
  bottom.
- **FP-BODY-2.8** J-leads, inward leads, wires and pins are drawn along their middle line with rounded
  bends, round or flat as the lead is. An inward lead begins far enough inside of the body, and its foot is at
  least a little longer than the lead is thick, for that. They end `L` below the board's surface when they go through it.
  A bend of a square pin is three flat strips that shade as one round surface and are an exact cylinder
  in STEP.
- **FP-BODY-2.9** The leads of the forms in [FAMILIES.md](FAMILIES.md#7-surface-mount-forms) follow the
  picked dimensions. Holes, and the pitch and row spacing between them, are nominal at every pick.
- **FP-BODY-2.10** A J-lead curls in under the body in a half circle about the line on which it stands. Its
  wide part ends 1 mm above the board, or at the curl where that is higher. On a carrier with four sides
  the curl ends 0.05 mm before the last lead of the side around the corner: with picks that bring it
  nearer, the lead stands further out. Beside each bend of a J-lead or an inward lead there are at least 1.1
  thicknesses of it: a lead that is thick for its height or its span goes higher or further in for that.

## 3. Pin 1 mark

- **FP-BODY-3.1** `pin1 = { kind = "dot" }` is a disc 0.01 mm high on the flat of the body top, with an optional
  `diameter` (12 % of the shorter side, 0.25 to 1 mm, but at most 60 % of the flat top) and
  centre `at` (near the corner of the body where [pin 1](FOOTPRINT.md#1-drawing) is, as on the
  silkscreen). `{ kind = "none" }` leaves it out. The height of a package is that without the mark: a
  model at `Max` is 0.01 mm higher than `A`.
- **FP-BODY-3.2** Without `pin1` there is a dot, except on parts without polarity, on the
  [outlines](OUTLINES.md) that have none, and on cans, cylinders, headers and flange-mounted parts,
  which show it by a band, a stripe, a tab, their shape or the square pad. The dot of a dipped array is
  on its front.

## 4. Markings

- **FP-BODY-4.1** `markings` lists lines of text, each with a `name`, a `text`, and optionally `at`,
  `height` (of capitals), `rotation`, `bold`, `color` and `face`.
- **FP-BODY-4.2** `{key}` in a text is filled from `values`. `values` passed to the generator win over
  the spec's. A key without a value stays as written: `{YYWW}`.
- **FP-BODY-4.3** `part` is the footprint's name when it has no value.
- **FP-BODY-4.4** Lines without `at` are stacked around the centre, the first on top, 1.6 heights
  apart (1.6 times the mean of two heights that differ). Lines with `at` take no part in the stack.
  Lines without a height share one that fits the longest line on 80 % of the body's length and
  the stack on 55 % of its width (80 % on a chip), between 0.1 and 1.2 mm.
- **FP-BODY-4.5** On two-row gull-wing packages, and two-row no-lead ones longer than wide, text reads
  along the rows of pins, turned by 270 degrees. `body.marking_direction = "across"`, or the setting
  `markings`, turns it to 0. Every other package reads along X.
- **FP-BODY-4.6** The ink lies 0.012 mm above the surface, over the pin 1 mark. Letters are
  strokes with round ends, 14 % of the height wide, or 20 % in bold, merged into outlines with holes.
- **FP-BODY-4.7** The model reports each line as placed: name, template, text, side, centre, height,
  rotation and the keys it uses.
- **FP-BODY-4.8** `face` is the side of the body a line is on: `top`, `front` (-Y), `back`, `left` (-X)
  or `right`. Lines of the same side are stacked together (4.4), on the part of the side that is free
  of holes, slopes and stripes. `at` counts from the middle of that part, or on the top from the
  footprint's origin.
- **FP-BODY-4.9** Without `face` a line is where such parts are usually printed:

  | Body | Usual side | Other sides |
  |---|---|---|
  | Flat on the board, and a round part lying on it | top | front and back when round |
  | Capacitor in a sleeve | front | top, back, left; the stripe is on the right |
  | Aluminum capacitor on the board, metal can, drum choke, round bridge | top | all around |
  | Round part standing on one lead | front | all around |
  | Disc, box on radial leads, `single_in_line` | front | back of a disc; every side and the top of a box |
  | `flange`, standing | front, below the hole and the tab | none |
  | `flange`, lying | top: the plastic, or the metal of one on its face | none |
  | Socket, box header | right, or the top when it opens sideways | left of a socket |
  | Pin header | top between two rows or behind right-angle pins, else right | right and left when straight |
  | Socket for a dual-in-line package | right | every other side, not the top |

- **FP-BODY-4.10** Text on a round side is wrapped around it, up to the opposite side.
- **FP-BODY-4.11** Text is light, or near-black where the surface under the middle of its side is about
  as light. `body.marking_color` and a line's `color` win.
- **FP-BODY-4.12** Lamps, LED housings and wire jumpers take no markings. A line on such a body, or on a
  side that the body does not offer, is an error that names the sides there are.

## 5. Resistance codes

- **FP-BODY-5.1** A `chip` whose prefix starts with `RES` and is longer than 1.45 mm, and that has no
  `markings`, carries the code of the value `resistance` at `tolerance` percent (default `1`, also for a blank one). Without a
  `resistance` it is blank, and `tolerance` alone says nothing.
  `{resistance_code}` gives it to a marking of the spec. A marking with an empty text, or an empty
  `resistance`, leaves the part blank.
- **FP-BODY-5.2** A resistance is a number with an optional `m`, `R`, `k`, `M` or `G`, which may stand
  for the decimal point, and an optional ohm sign or word: `4700`, `4.7k`, `4k7`, `0R05`, `10 mΩ`.
  Anything else is an error.
- **FP-BODY-5.3** Looser than 1 % the code has two digits and a multiplier: `103`, `4R7`, `R47`. At 1 %
  and tighter it has three: `1002`, `49R9`, `R050`.
- **FP-BODY-5.4** On a chip shorter than 1.8 mm (0603), 1 % and tighter gives the EIA-96 code, `01C`,
  for a value of the E96 series, and the three-character code for others.
- **FP-BODY-5.5** A value that needs a third digit gets it at any tolerance. More than three
  significant digits, or a value outside 0.1 mΩ to 1 TΩ, is an error. Zero is `0`.

## 6. Round parts and lamps

No standard gives these shapes. Their proportions are measured on photographs of common parts. STEP
files have the true surfaces: cylinders, balls and tori.

- **FP-BODY-6.1** `body.form` chooses another form than the usual one of an axial, MELF or lamp body.
  One that the family does not have is an error.

  | Form | Usual for | What it is |
  |---|---|---|
  | `dog_bone` | axial `RES`, `IND` | Domed ends over the metal caps, 0.3 of the length each with the slope, then a waist thinner by 0.25 mm all around, or by 0.1 of the diameter where that is less |
  | `cylinder` | other axial and MELF | Rounded edges |
  | `glass` | axial and MELF `DIO` under 2.1 mm | Clear, with two copper-red studs, the chip between them and a black band |
  | `can` | axial `CAPP` | Black sleeve, rolled in near pin 1, and a metal end |
  | `dome`, `flat_top` | round lamps: `dome` | The top of the lens |
  | `side_view` | none | A rectangular lamp with a lens on its front |
  | `open_tab` | flange-mounted, such as a TO-220 | A metal flange that sticks out of the plastic |
  | `metal_back` | TO-247 and others with plastic around the screw hole | Metal in the back of a plastic body, which lines the screw hole 0.2 mm thick |
  | `full_pack` | TO-220F | Plastic all over, thinner around the screw hole |
  | `metal_case` | TO-254 to TO-267 | A gold case on a gold flange as wide, with four round edges and round leads |
  | `window`, `lens` | none | Glass flush in the top of a round can, or a dome of it |

- **FP-BODY-6.2** A round resistor has the colour bands of IEC 60062 for the values `resistance`,
  `tolerance` (default `1`) and, for a sixth band, `tempco` in ppm/K. Looser than 2
  % there are two digits where they are enough, else three. Zero is one black band, and no
  `resistance` or an empty one gives none. A value without a code is an error. `body.bands` lists up to 6 colours
  instead, or none with `[]`. An inductor can have such a list too, and has no bands without it. The
  lacquer is blue with five bands and more, beige with fewer. The solids are `band_1` to `band_6`
  from pin 1.
- **FP-BODY-6.3** A glass body shows `stud_1`, `stud_2` and `chip`. `body.color` tints the glass.
- **FP-BODY-6.4** A lamp is `diffused`, or `clear` or `opaque` with `body.finish`. The alpha of a
  `body.color` with one wins. A clear lamp without a colour is water-clear. Lenses that light goes
  through show the lead frame, `frame_1` onwards. In a through-hole lamp of any lens shape the light is in the
  middle of a round reflecting `cup`, on its axis: `chip_1`, or one chip for each colour. The cup is on
  the lead of pin 1, the cathode, or on pin 2 of a lamp with 3 or 4 leads in a row, and touches no other
  lead. Where the lamp shines to the side, so does the cup. A lamp too low for them is drawn without, with
  the note `codes::NO_ROOM_INSIDE`.
- **FP-BODY-6.5** `CAPPRD` has a sleeve rolled in around the seal, a metal `top` inside its edge, with
  the score lines of a `vent` above 6 mm, and a stripe with minus signs, `minus_1` onwards, over pin 2.
  The can of a `CAPAE` is bare. Discs have rounded edges and a `coating` down their leads,
  blue for `VAR`, black for `THRM`, yellow for `FUS` and tan for others. `INDRD` is a drum with a waist. A film
  capacitor (`CAPRR`) is a box with rounded edges on small feet, `foot_1` onwards.
- **FP-BODY-6.6** The housing of an LED on the board has a wall in steps, `wall_1` and `wall_2`, around
  the `filling`, the `chip_1` onwards and a `window` of resin, yellow with phosphor unless
  `body.color` says otherwise.

## 7. Inside the package

Outline drawings do not show the lead frame and the die. Their shapes follow pictures of common
frames, and their sizes are estimates from the package around them, but for what the spec gives.

- **FP-BODY-7.1** The table `inside` of the spec adds the lead frame and the die to the model; without it
  nothing is added. `leadframe = false` leaves the die alone. It is for the plastic packages of the
  families `gull_wing_dual`, `gull_wing_quad`, `no_lead_dual`, `no_lead_quad`, `small_outline`,
  `chip_carrier`, `dual_in_line`, `tab`, `molded_flat`, `dfn`, `single_in_line` and `flange`; for `bga`
  and a `grid_array` with a substrate, which the die is on; and for a `custom` one named as a QFN, SON or
  DFN. Passive parts, lamps and round diodes are in 7.10 to 7.15, ceramic DIPs in 7.18, metal cases with a
  flange in 7.19, ceramic grid arrays in 7.20, crystals and oscillators in 7.21, metal cans in 7.22,
  ceramic chip carriers and flat packs in 7.23, sockets for pin headers in 7.24, and
  threads in 8.1.
  Any other package gets a note and no inside. The footprint and the outside of the model stay as they
  are.
- **FP-BODY-7.2** `die` is its size and `die_at` its middle, X and Y from the footprint's origin. On a
  `flange` that stands, the second number is along Z. `die_thickness` is 0.25 mm unless given, or half
  of the room over what the die lies on where that is less. The usual place is the middle of the body,
  or on a `flange` that of the metal between the leads and the hole. The usual size is 0.7 of the
  exposed pad each way, 0.6 of the metal of a `flange`, 0.35 of the shorter side of a DIP both ways, 0.75
  of the room between the leads of a can, or 0.45 of the body, or what fits there. A die that does not
  fit into the body is an error that says how much room there is, when the spec gives any of the three, see 7.27.
- **FP-BODY-7.3** Solids of different pins never touch each other.
- **FP-BODY-7.4** The die lies on the exposed pad where there is one; on the single lead of a side, as on
  a SOT-23 or SOT-223, which widens to a plate; or else on a `paddle`. A paddle below the leads is
  held by a `tie_bar` to each side without leads, or to each corner. The leads run in towards it,
  closer together at their ends, and stop short of it by 0.05 of the body's shorter side, at most 1 mm.
- **FP-BODY-7.5** With the lead frame, a lead and what continues it inside are one solid, named after its
  pin. A flat lead that ends at the underside of the body, or hardly above it, goes up into it first. So are
  an exposed pad or a flange and the paddle, rim and bars on it. A paddle and its bars without a pad are one
  solid that belongs to no pin, as the die does.
- **FP-BODY-7.6** Every solid is closed, and the inside is within the body. An opaque body hides it in
  exported files.
- **FP-BODY-7.7** The exposed pad of a no-lead package has a rim at its top and tie bars from there, all
  of them half as thick as the pad, where the terminals leave room.
- **FP-BODY-7.8** On a `flange` the middle lead of an odd number, or the first of two, goes to the metal.
  The others end beside it in a wider pad. Where the plastic covers the metal but for its back, a
  paddle is the rest of it, one solid with the `flange`. The metal has a pocket around a lead
  that is as far back as its face, 0.1 mm wider on every side.
- **FP-BODY-7.9** The body is hollow where the die is and, with the lead frame, where any metal is: then no
  two solids share space, and what is around the die and the metal touches them everywhere. With the die
  alone the leads reach into the body, as they do without `inside`.
- **FP-BODY-7.10** With `inside`, the body of a resistor, capacitor, inductor, fuse or varistor is one block,
  hollow where its terminals are, whatever pieces it is drawn as. A note says so. The end caps of a chip are
  then a coat of 0.05 mm on the ends of the block, at most 0.2 of their shortest side, in place of solid metal.
- **FP-BODY-7.11** A chip resistor or an array has a `resistive` element for each pair of terminals at the
  top of its ceramic, from one terminal to the other, 0.7 of their width and 0.01 mm thick. `die`,
  `die_at` and `die_thickness` are for it, and `die_at` moves those of an array together.
- **FP-BODY-7.12** In a `molded_flat` diode the lead of pin 1 carries the die, and the other goes over it as
  a clip that lies on it.
- **FP-BODY-7.13** A `CAPMP` capacitor has a `pellet`, which `die`, `die_at` and `die_thickness` are for. A
  wire goes to it from the lead of pin 1, the anode, and the frame of the cathode lies on it.
- **FP-BODY-7.14** An in-line bridge of four leads has a plate on each: the plus, both of the alternating ones
  and the minus. Two dies are on the first, and one on each of the next two. A clip goes from a die to
  the plate of the next lead in the circuit. `die` is the size of each, and their places are fixed.
- **FP-BODY-7.15** The chip that is drawn in a lamp or a glass diode is its `die`, with the size it is drawn
  with, and the metal under it, with the cup of a through-hole lamp, is one solid with its lead. With four
  leads in a square, the plate of either side stands on both leads there. A lamp in a housing gets plates
  under its dies. Any other round diode has its die between two studs on its leads.
- **FP-BODY-7.16** A `single_in_line` part has an upright frame with the die on its front. Its middle lead of
  three, five or seven, or the first of two, is one piece with the metal under the die. A full pack has the
  metal of its flange inside the plastic.
- **FP-BODY-7.17** The die of a `dfn` package is on a ledge from the terminal that is alone on its side, or
  from the first, towards the others.
- **FP-BODY-7.18** A DIP is a `dual_in_line` package, also a ceramic or a side-brazed one, or a
  `gull_wing_dual` one with a pitch of 2.54 mm and a body over 3 mm high. Its paddle is a small pad on two
  bars that go to the ends of the body. The leads next to the ends go in, turn, and run along the body to
  the ends of the pad; those in the middle go to its sides. Leads that stand under the body go up in it to the
  height of 0.45 of it first. Ceramic is hollow over the pad.
- **FP-BODY-7.19** A `flange` part with a metal `body` is a hollow case. The die is on the flange. Every lead
  goes through the wall in an `insulator`, a ring of ceramic, and ends in the hollow: none touches the case.
- **FP-BODY-7.20** The ceramic of a `bga` or a `grid_array` is a `substrate`, the interconnect board, up to
  half of its height, and a frame on it that the lid closes. The die is on the board in the hollow under
  the lid.
  Under a metal cover (FP-FAM-2.11) the die is on the laminate, and the cover is hollow around it. A raised cover
  is as thick everywhere as its brim. A flat one stands on a foot 12 % of its shorter side wide, with a roof half as
  thick as it is high. Without a `die_thickness` the die reaches up to the cover, which takes its heat; the paste
  between them is not drawn.
- **FP-BODY-7.21** A crystal (`XTAL`) has a `quartz` in place of the die, which `die`, `die_at` and
  `die_thickness` are for. In ceramic it lies on two `mount` pieces at one end of the hollow under the lid.
  In a can its two leads go through the base in an `insulator` of glass each and hold it as clips: a disc
  that stands where the can is over 6 mm high, or else a strip that lies. A lead between them is the contact
  of the can and ends in the base. An oscillator (`OSC`) has the
  `quartz` and a `die`, which the three are for: in ceramic the die is in a pit under the quartz, and in a
  can both are on a `substrate` that the leads go through.
- **FP-BODY-7.22** A `round_can` of the prefix `TO` or with two screws is a hollow cap on a header, one solid
  with its `flange` and its `tab`. The header of a round one is a cup of sheet, up to 0.4 of the height of the
  cap, that an `insulator` of glass fills; that of the other is a thick plate. Every lead goes through it in
  glass, touches no metal, and ends over it. The die is on the header, in the middle. Under a `window` the cap
  is open.

- **FP-BODY-7.23** A `chip_carrier` of the prefix `LCC` or `CQFP` has a stepped hollow under its lid. The
  floor is covered by a gold `paddle` with the die on it, 0.62 of the floor each way unless `die` says
  otherwise. On the shelf around it every lead has a finger, level with the ceramic, that goes on through
  the wall as one solid with the lead: from the lining of its half hole, or from its end in the glass. The
  fingers of a side are closer together where the shelf is shorter than the row of leads. The gold `seam` under
  the lid is a ring.
- **FP-BODY-7.24** In a `header` that is a socket (`HDRSV`, `HDRSRA`, `SMHDRSV`) every pin goes on as a flat fork, one
  solid without a joint and of one thickness from its tail to its tips, in the proportions of a maker's drawing. The
  strip widens along the row into two tines with heads that touch the pin. Their curves have few faces. Each stands in
  a cavity of the housing, behind the opening, held by its tail. A socket has no die: `die`, `die_at` and
  `die_thickness` get a note, as does `leadframe = false`, which leaves the contacts out. So does a housing without
  room for them, which stays as it is without `inside`.
- **FP-BODY-7.25** The tines are drawn as they are with a pin between them: a flat on each, half as long as the pin
  is wide, is as far from the middle as the side of the usual pin of that pitch, 0.64 mm at 2.54 mm. A header put on the
  socket thus touches the contacts over an area and shares no space with them. There is room for a pin up to 0.73 of
  the height of the housing.
- **FP-BODY-7.26** `contact = "simplified"` draws every contact with the fewest faces that still touch the pin on two
  sides: straight tines and a square slot, with the pin, the cavity and the thickness of 7.24. It is for a light mesh.
  The tines touch the pin over their whole length, so the area is several times that of the usual `"fork"`. Any
  other package gets a note.
- **FP-BODY-7.27** A package that has no room for the usual die, or for what a passive part has instead, is drawn
  without an inside, with a note. So is a can whose leads have no room for glass around them, as they are too
  near to its wall or to each other, and a DIP whose leads are hardly under its body. It is an error when the
  spec gives `die`, `die_at` or `die_thickness`.

## 8. Threads

- **FP-BODY-8.1** A thread is a smooth hole of its minor diameter, as drilled, or a smooth stud of its nominal one. The table
  `inside` draws the turns, with nothing else to give, and a spacer gets a note. So the model that is shown is
  light and [the one for analysis](EXPORTS.md#4-two-models-of-one-part) has the thread. `die` and the like do not apply.
- **FP-BODY-8.2** A drawn thread has the basic profile of ISO 68-1, right-handed and with one start: flanks at 60 degrees,
  a crest of an eighth of the pitch, and the minor diameter 1.0825 pitches under the nominal one inside,
  1.2269 on a stud. It has 16 facets a turn, fewer than the other round parts, shaded round. The pieces are planar faces in STEP as well, and
  the part stays one closed solid. A chamfer leads into it, a blind hole goes on
  below the depth of the thread by three pitches where 0.5 mm of metal stays under it, and a stud longer than six pitches has a groove at its foot.
- **FP-BODY-8.3** The profile has no tolerance and no clearance: a screw and a standoff of the same thread touch along
  their flanks.

- **FP-BODY-8.4** Every other circle of a standoff or a spacer has 24 sides, in the model that is shown as in the one for
  analysis: the body, the peg, the pins, the smooth hole or stud and their chamfers. They are shaded round, and exact in STEP.

## Known gaps

- Bond wires are not drawn, nor the inside of chip diodes, `TO-276`, chip, round and
  square bridges, and sockets for a dual-in-line package. The contacts of a socket for a pin header are estimates, as is
  the size of the flat that touches the pin, and they are not drawn as they are without one. A ceramic PLCC of MO-087 has the inside of a molded one. The layers and vias of a substrate are not drawn.
- The lead of a can or a case that is welded to its metal is drawn isolated as the others: which one it is
  depends on the part, not on the outline.
- Logos and images cannot be marked. Text uses the glyphs of one stroke font.
- Bodies are boxes with draft and sharp edges, where standards allow small radii. The optional bevel
  along pin 1 of an SOIC, ejector marks, and notches other than those of a heat slug are not drawn.
- Leads of `custom` through-hole parts are not generated, apart from `lead_height`. Use a
  [supplied model](SUPPLIED-MODELS.md).

# Pin map, extra pads and the exposed pad

Main tests: [`tests/package/rules.rs`](../crates/footprint-tools/tests/package/rules.rs),
[`tests/package/settings.rs`](../crates/footprint-tools/tests/package/settings.rs), and the tests of
[`src/pinmap.rs`](../crates/footprint-tools/src/pinmap.rs).

## 1. Positions

- **FP-PIN-1.1** Every key of `pins` names a position by its default id: `"7"`, or `"C3"` on a BGA or other grid. An
  id that the package lacks is an error, except in 1.4.
- **FP-PIN-1.2** The keys apply in the order `numbers`, `missing`, `merge`, `rename`, `overrides`,
  `no_lead`, whatever their order in the file.
- **FP-PIN-1.3** `numbers` gives a pad number for every position in default order. Its length must be
  the count of positions. An empty string or `-` removes the position.
- **FP-PIN-1.4** `missing` removes positions: no land and no lead, and the opening of a socket for
  that pin is closed. `"C3:F6"` is a rectangle of BGA rows and columns, its corners in any order. An entry must remove at least one position.
- **FP-PIN-1.5** `no_lead` keeps the land and leaves the lead out of the 3D model.
- **FP-PIN-1.6** `rename` changes the number of a pad. Two pads may share a number; that joins them. A
  blank number is an error.

- **FP-PIN-1.7** An id is not always the number that is printed on the pad: an outline can have `numbers` of its
  own, as `SOT-23` has, whose pad 2 is position 3. A key of `merge`, `rename`, `overrides` or `no_lead` for a position without a pad gets a
  note, and so does one that is also the number of another pad. Both name the position and the pad. What the
  key does stays the same.

## 2. Merged pins and overrides

- **FP-PIN-2.1** `merge` joins the listed positions into one pin. The first position in the group’s list
  that remains after `numbers` and `missing` gives the pin its id and, unless `number` is supplied
  and nonblank, its pad number. Separate lands and leads keep their physical order.
- **FP-PIN-2.2** `pad = "bbox"` (default) makes one land over the bounds of the lands. Balls of one row
  or column join into an oval, those of several into a rectangle with corners as round as the balls',
  at most 0.25 mm. So the land covers theirs, and where it joins a whole rectangle of the grid it is
  no nearer to the others than they were. `pad = "separate"` keeps them, under one number.
  Pins that go through the board always keep a hole and a pad each, with a note.
- **FP-PIN-2.3** `leads = "separate"` (default) keeps the 3D leads. `leads = "fused"` makes one lead as
  wide as the group, from the outer side of its first lead to that of its last, when they are flat leads of one form that
  leave the same side. Otherwise they stay separate, with a note. The wider part of a lead, such as the shoulder of a J-lead,
  reaches out of the fused one as far as out of a single one. Terminals with half holes keep the lining of each, and the metal under and
  over the body goes on between them.
- **FP-PIN-2.4** A position in two groups is an error. Members that are missing are left out.
- **FP-PIN-2.5** `overrides` changes one pin: `size` of its land, `offset` of its centre, `shape`,
  `land_width` along the row, `lead_width` of the 3D lead, and `lead_offset`, which shifts the lead and its
  land along the row. A ball, column,
  land or pin of a grid moves with the `offset`; the lead of a row stays. The lining of a half hole has
  the width of its hole in a wider terminal. A `lead_width` for a lead that has none along a row, such as an
  end cap, a ball or a pin through the board, and a `land_width` for a land in no row change nothing, and a note says so.
- **FP-PIN-2.6** With `lead_width` and neither `size` nor `land_width`, the land's width changes by the
  difference to the nominal width of that lead, which keeps the side fillets.
- **FP-PIN-2.7** `rename`, `overrides` and `no_lead` of a merged pin go by its first position. Entries
  for its other positions, or for removed ones, have no effect and get the note of 1.7.
- **FP-PIN-2.8** A land that is not larger than its round hole both ways, as after an override of `size`, is
  an error.

- **FP-PIN-2.9** A land that is a ring takes a `size` that is the same both ways and larger than the opening of the ring. The
  land of a block with pins, whose outline goes around its holes, takes none. Anything else is an error, unless a `shape`
  comes with it.

## 3. Extra pads

- **FP-PIN-3.1** `pins.extra` adds pads to any family and holds all pads of a `custom` one. A pad has a
  `number`, a centre `at`, a `size` before its `rotation`, and a `shape`: `rect`, `roundrect`, `oval`
  or `circle`. Without a shape the setting for pad corners decides, and a drilled pad is a circle.
  A circle whose sides differ, on this or any other land, is an oval.
- **FP-PIN-3.2** The corner radius of a round rectangle is `radius`, at most half the shorter side.
  Without it, it is a quarter of the shorter side, at most 0.25 mm.
- **FP-PIN-3.3** `drill` makes a plated through hole, with copper and mask openings on both faces and no
  paste. It is smaller than the shorter side of its copper. `slot_length` makes the hole a slot of that
  length and `drill` wide, turned by `slot_rotation` from the X axis of the pad. It is longer than wide,
  and copper surrounds both ends even at rounded corners. On a free-form pad the slot must fit
  inside the first copper box, including its growth under the mask, and clear every edge of the
  finished copper polygon. An extra pad may have a blank number, as a mechanical one that no net reaches.
- **FP-PIN-3.4** `boxes` gives a free-form land as a union of boxes `[x0, y0, x1, y1]` in footprint
  coordinates. It replaces `at`, `size`, `rotation` and `shape`, even for a single box or a drilled
  pad. A single box also respects `corner_radii`. The boxes must join into one piece
  without a hole. The joined outlines of the copper and any separate opening must each retain
  positive area after rounding to whole nanometres and removing straight edges.
- **FP-PIN-3.5** The corners of a free-form land are rounded to `radius`, by default a quarter of the
  narrowest box, at most 0.25 mm. `corner_radii` lists corners with another radius as
  `[x, y, radius]`, matched within 0.001 mm.
- **FP-PIN-3.6** `mask_defined = m` takes the land as given for the mask opening. The copper reaches
  `m` beyond it, and mask and paste keep the given size. Of a free-form land, each box grows by `m`
  before they are joined, so that the copper closes a slit up to `2 m` wide. Copper that closes around
  a hole is an error.
- **FP-PIN-3.7** `metal` gives the copper of a mask-defined free-form pad as its own union of boxes. It
  needs `boxes`, and then `mask_defined` is not used. With a `drill` the mask opens so on both faces.
- **FP-PIN-3.8** `no_paste` leaves the paste out.
- **FP-PIN-3.9** `terminals` draws bottom terminals in the 3D model, joined into one piece: a body
  `edge` (`left`, `bottom`, `right`, `top`), the centre `at` along it, `width` and `length` as
  dimension rows, and optionally `setback` from the edge and the `radius` of the inner end. They
  follow the pick and are as thick as `A3`, by default 0.2 mm, at most 90 % of the body's top.
- **FP-PIN-3.10** `lead_height` draws a box of that height over the land's bounds, including any
  copper under the mask, in the 3D model. Under
  a pad turned by another angle than a quarter it is turned too. A note lists the numbered extra pads of
  a grid that have neither it, terminals nor a hole.

## 4. The exposed pad

- **FP-PIN-4.1** The land is the nominal `E2` by `D2`, or `pins.exposed.size`, centred at `at` or on the
  package. The 3D pad follows the picked `E2` and `D2`. Both rows are needed: with one of them, or with
  any key of `pins.exposed` but `omit` and neither row, the other is an error. A chip, a molded flat
  package and a BGA have no exposed pad, nor has a `small_outline`, and a note says that `pins.exposed` is not used.
- **FP-PIN-4.2** Its number is `number`, or, absent or blank, one past the family's count of
  positions. In a custom package it is one past the highest numeric pad, or past the count of pads when none is numeric.
- **FP-PIN-4.3** Its corners are rounded to `radius`, by default a quarter of the shorter side, at most
  0.25 mm. The setting `exposed_pads = "square"` turns this off.
- **FP-PIN-4.4** `chamfer` cuts the pin 1 corner of the 3D pad. The land gets an angled corner only
  with the setting `exposed_pin1_corner`: `chamfer`, or 20 % of the shorter side up to 0.5 mm.
  `chamfer` is less than the shorter side. The corner is the top left one, whatever the numbers of the
  pads are.
- **FP-PIN-4.5** Without a paste option, or with only `paste_coverage = 1`, the whole land gets paste.
- **FP-PIN-4.6** Any other paste option divides the paste into windows. `paste_grid` is their count
  `[columns, rows]`, by default as many as fit on the land at `paste_pitch`, or without that the side
  divided by 1.25 mm, rounded, 1 to 32 each way. Windows that reach past the land are an error. `paste_pitch`
  is by default the land divided evenly, and `paste_size` what gives `paste_coverage`, by default 0.5.
- **FP-PIN-4.7** `omit` leaves the pad out although the table has `D2` and `E2`.

## 5. Thermal vias

- **FP-PIN-5.1** `pins.exposed.vias` gives `drill` and `diameter`, and either `pitch` for a grid that
  fills the pad, or `positions` from the pad's centre. With neither it is an error. A position whose hole
  is not within the pad is kept, and a note names it.
- **FP-PIN-5.2** A via is a plated round pad with the exposed pad's number, open to the mask on both
  faces, without paste.
- **FP-PIN-5.3** The setting `vias = "always"` adds a grid of 0.3 mm holes in 0.6 mm pads at 1.1 mm
  pitch where the spec has none. `"never"` leaves all out.
- **FP-PIN-5.4** `via_drill` and `via_diameter` of the settings replace the spec's. With only the drill
  given, the ring around it keeps its width. After those settings, the drill and diameter must
  each be between 0.001 and 1000 mm. The diameter must exceed the drill after rounding both to
  whole nanometres for the board.

## 6. Paste corners

- **FP-PIN-6.1** The setting `paste` chooses rounded or square paste openings for rectangular lands,
  apart from the corners of their copper. Drawn shapes other than rectangles keep their own.
- **FP-PIN-6.2** `footprint.paste_margin` grows (or, negative, shrinks) the paste of the family's lead
  lands on every edge, those of balls too. One that leaves no paste on a land is an error.

## Known gaps

- Pads that share a number are not reported. Shield tabs and joined copper do so on purpose.
- Blind and buried vias, slots, pads on the bottom face and castellated pads are not supported here.
  [`explicit`](EXPLICIT.md) takes slots.

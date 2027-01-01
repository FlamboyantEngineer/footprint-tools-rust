# Explicit land recommendations

Main tests: [`tests/package/explicit/mod.rs`](../crates/footprint-tools/tests/package/explicit/mod.rs). Example:
[`examples/explicit_qfn.rs`](../crates/footprint-tools/examples/explicit_qfn.rs).

`explicit` builds a board from a land pattern that the caller already has. It needs no feature. The
house style, the density level and the spec file do not apply.

## 1. Conventions

- **FP-EXP-1.1** Lengths are integer nanometres. Angles are whole degrees counter-clockwise, except a
  slot's angle. X points right and Y up, seen from the component face.
- **FP-EXP-1.2** Everything but `placement.origin` is in the package's own frame.
- **FP-EXP-1.3** Nothing is calculated, rounded, styled, recentred or merged. Text, nets, vias and 3D
  models are not added.
- **FP-EXP-1.4** `revision.schema` must be 1. `revision.label` is the caller's and is not read.
- **FP-EXP-1.6** With the feature `serde` a recommendation is stored and read back whole, in the layout of
  `revision.schema`. An unknown key is an error; `holes`, `keepouts`, `minima`, `artwork`, `placement`,
  `pickup`, `model` and a land's `drill` can be left out.

## 2. Input

- **FP-EXP-2.1** Every contact has one land with the same id, compared exactly, and the reverse. Ids
  and positions of contacts are unique. `first_contact` names one of them. For a mechanical
  part, leave `contacts`, `lands` and `first_contact` empty. The body and free holes still
  define the artwork. There is no first-contact mark.
- **FP-EXP-2.2** `Mounting::Surface`: no land has a drill or a mask opening on the opposite face.
  `Mounting::Through`: every land has a plated drill, round or slotted, and no paste.
  `Mounting::Mixed`: each land follows the rules of its kind, such as the pegs of a connector's shell
  beside its surface contacts.
- **FP-EXP-2.3** A land is a rectangle, oval, circle, octagon, rounded rectangle or one custom polygon
  whose bounds are its size. Chamfered and trapezoid shapes are refused.
- **FP-EXP-2.4** A custom polygon and a keep-out have straight segments, closed rings and at most 8
  voids. A custom land takes no mask margin and no paste inset other than 0.
- **FP-EXP-2.5** Paste is none, an inset per edge, or 1 to 64 windows placed from the land's centre
  before its rotation.
- **FP-EXP-2.6** Free holes are unplated and go through the board. They may be slots.
- **FP-EXP-2.7** Body, land, window and drill sizes are even, so that their edges lie on the grid.

The limits are constants of `explicit::limits`:

| Constant | Value |
| --- | --- |
| `MAX_POSITION` | 500 mm: positions, body size and height |
| `MAX_FEATURE` | 100 mm: contacts, lands, windows, drills |
| `MAX_MARGIN` | 10 mm: margins and minima |
| `MIN_COURTYARD` | 0.12 mm |
| `CONTACTS` | 1 to 2048 for an electrical package, none for a mechanical footprint |
| `WINDOWS_PER_LAND`, `MAX_WINDOWS` | 1 to 64, 2048 in all |
| `MAX_HOLES`, `MAX_KEEPOUTS`, `MAX_VOIDS` | 32, 32, 8 |
| `RING_SEGMENTS` | 3 to 64 |

## 3. Checks

- **FP-EXP-3.1** The copper and the mask opening of a surface land contain its contact grown by the
  tolerance. The drill of a through land contains it instead, and the mask opening the drill.
- **FP-EXP-3.2** The copper leaves `minima.annular_ring` around a drill.
- **FP-EXP-3.3** Paste lies on copper that the mask leaves open.
- **FP-EXP-3.4** Copper, mask openings and paste openings keep `copper_clearance`, `mask_web` and
  `paste_web` among their own kind. Free holes keep `copper_clearance` from copper, mask openings and
  each other, and keep-outs from copper and holes.
- **FP-EXP-3.5** Straight outlines are measured exactly, in integers. A curve is flattened within
  500 nm and adds 501 nm to every distance it takes part in, so that a marginal fit fails.
- **FP-EXP-3.6** The first failure is returned: its `rule`, the `subject`, the `other` feature if there
  is one, and a sentence.
- **FP-EXP-3.7** The nominal pattern is checked for both populations, paste included.
- **FP-EXP-3.8** A void of the copper around a free hole is part of what a contact stands on, as a peg goes
  through it, and that ring may come up to its own hole. Every other land keeps `copper_clearance` from it.

## 4. The board

- **FP-EXP-4.1** Pads come in the order of `lands`, then one anonymous paste pad for every window, in
  land and window order.
- **FP-EXP-4.2** `Population::DoNotPopulate` gives the same board without paste, and marks the
  component as not fitted.
- **FP-EXP-4.3** The fabrication layer has the body, stroke 50 µm. The silkscreen has a rectangle,
  stroke 100 µm, around everything at `copper_clearance` plus 100 µm. The courtyard, stroke 50 µm, is
  `courtyard_margin` (0.25 mm by default) further out.
- **FP-EXP-4.4** The first contact's mark is a dot of 90 µm radius on the silkscreen rectangle, at its
  left or right edge when the land lies at least as far from the origin in X as in Y, else at its top
  or bottom edge. `first_contact_mark = false` leaves it out.
- **FP-EXP-4.5** A package on the bottom side is mirrored in its own Y, then turned, then moved.
- **FP-EXP-4.6** `verify` builds the board again and compares. A difference is `Rule::BoardDiffers`
  with the first part that differs.
- **FP-EXP-4.7** `pickup_to_board` and `model_to_board` map the pickup point and points of the 3D model
  through the placement.
- **FP-EXP-4.8** The same input always gives the same board.

## 5. From a generated footprint

- **FP-EXP-5.1** `from_generated` gives the recommendation of a package that `generate` made: its
  contacts, lands, mask, paste, unplated holes, body with the end caps of a chip, and height, in whole nanometres. `build` and
  `verify` accept that of every [built-in outline](OUTLINES.md) at every density level, but for blocks at a
  right angle (5.4).
- **FP-EXP-5.2** A contact is the seated part of the lead at the picked dimensions, as far as the land
  covers it, so a ball's is as large as its land. Its tolerance is 0, as the calculated lands already
  allow for the package's. The first contact is `1` or `A1`, and is marked when the part has a polarity.
- **FP-EXP-5.3** The mask opening is as large as the land where the spec gives no margin. Turned, free-form
  and mask-defined pads are kept. Angled corners become a polygon.
- **FP-EXP-5.4** Thermal vias, mask openings of another shape than their land and paste that is larger than its
  land are refused. So is
  a pad on several lands, as that of a block at a right angle, and everything else that breaks a limit of this
  profile, by `build`.
- **FP-EXP-5.5** The origin is that of the [component](COMPONENT.md#7-from-a-generated-package) of the package and of
  its STEP file, `Generated::body_origin`.

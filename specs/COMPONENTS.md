# Component models

Main tests: [`tests/component/main.rs`](../crates/footprint-tools/tests/component/main.rs). Examples:
[`component_drawing.rs`](../crates/footprint-tools/examples/component_drawing.rs) and
[`component_ecad.rs`](../crates/footprint-tools/examples/component_ecad.rs).

`component` makes a 3D model whose contacts are named, from a dimensioned drawing or from an existing
ECAD model. It opens no file or address, and one source never stands in for the other. Only reading
model files needs a feature.

## 1. Conventions

- **FP-COMP-1.1** The origin is the centre of the body on the seating plane. X points right and Y up
  seen from above, Z away from the board. The board side and the pocket of a tape are transforms on
  top of it.
- **FP-COMP-1.2** Drawings and geometry are integer nanometres, meshes millimetres.
- **FP-COMP-1.3** An error names the rule and what broke it: a contact, dimension, solid, face, model
  or part.

## 2. From a drawing

- **FP-COMP-2.1** `build` takes a template, contacts with ids and centres, a first contact and
  dimensions. `Template::dimensions` lists the ones that each template needs; others are refused.
- **FP-COMP-2.2** A dimension has three certain readings in order. The minimum, nominal and maximum
  selections take no overrides. A custom one takes at least one, within its limits, and leaves the
  rest nominal. Differences between two dimensions stay within the bounds given for them.
- **FP-COMP-2.3** The solids are blocks and full balls: `body`, the rest of the housing, then
  `pin-<id>-<feature>` in contact order. They touch but do not intersect, and two contacts never
  touch.
- **FP-COMP-2.4** `validate` checks geometry from anywhere against its drawing, down to every solid.
- **FP-COMP-2.5** `measure` gives exact volumes and the gross, joined, covered and exposed area of
  every face.

## 3. From an ECAD library

- **FP-COMP-3.1** `from_ecad` applies the scale of a model's entry, its turns about X, Y and Z, and
  its offset, once. Parts keep their ids, names and colours.
- **FP-COMP-3.2** `Placement::Given` leaves the models there and only reports the fit.
  `Placement::Inferred` turns and moves them onto the contacts.
- **FP-COMP-3.3** The result says which contacts are met and how closely, which other ways around fit
  as well, and what contradicts the placement. `Supplied::check` refuses a contact that nothing
  stands on, a contradiction and, where pin 1 matters, more than one way around.
- **FP-COMP-3.4** A role stays unknown unless the caller gives it. Volumes, dimensions and limits are
  not derived from a mesh.
- **FP-COMP-3.5** At most 32 models, 4096 parts, 4 million triangles and 256 MiB.

## 4. Drawing and marking

- **FP-COMP-4.1** `meshes` gives one mesh per visible solid with its name, role, contact, colour and
  material slot. Body, terminals and unknown parts show independently. An empty view is refused.
- **FP-COMP-4.2** `mark` lays characters of 5 × 7 pixels in the middle of the top of the solid `body`,
  6 pixels apart, and a dot of 0.72 pitch radius one pitch from the edges in the corner of the first
  contact. Pixels are 0.92 of their pitch wide. The ink is flat, 0.001 mm above the body.
- **FP-COMP-4.3** The pitch is the smallest of 1/16 of the width, 1/11 of the depth and 0.17 mm. Below
  0.02 mm, or when the text is wider than the body, the marking is refused.
- **FP-COMP-4.4** `View::with` adds a marking only where its body is visible.

## 5. Files

- **FP-COMP-5.1** `glb` keeps vertices in millimetres, Z up. The root node alone turns them Y up and
  scales them to metres. There is one material per slot and colour, named `slot_<number>`.
- **FP-COMP-5.2** `step` writes AP214 with one closed solid per block or ball, in order and by name.
  A ball is a full sphere of eight faces with a vertex on each pole. Colours are those of the roles.
  Markings are not in it. The same geometry gives the same bytes.
- **FP-COMP-5.3** `step` takes 1 to 256 solids. Names are 1 to 128 ASCII letters, digits, `-`, `_` or
  `.`, each once. Sides and radii are at least 0.002 mm, and everything is within 1 m of the origin
  and spans at most 1 m.

## Known gaps

- Bends are square steps. Coplanarity other than 0 and staggered ball grids are refused, and headers
  have two columns.
- A supplied model takes no marking, as its top may not be flat, and is not written as STEP again.

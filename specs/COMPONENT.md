# Component models

Main tests: [`tests/package/component/`](../crates/footprint-tools/tests/package/component/mod.rs). Examples:
[`component_drawing.rs`](../crates/footprint-tools/examples/component_drawing.rs) and
[`component_ecad.rs`](../crates/footprint-tools/examples/component_ecad.rs).

`component` is the 3D side of [`explicit`](EXPLICIT.md): for a caller that has every contact and
dimension of a drawing, or a model somebody else made. The house style and the spec file do not apply.
A manufacturer's model for a generated footprint is [another thing](SUPPLIED-MODELS.md).

## 1. Conventions

- **FP-COMP-1.1** The origin is the centre of the body on the seating plane. X points right and Y up,
  seen from above, and Z away from the board.
- **FP-COMP-1.2** Drawings and exact geometry are integer nanometres. Meshes, supplied parts and
  diagnostics are millimetres.
- **FP-COMP-1.3** Contacts are `explicit::Contact`s: 1 to 2048, with unique ids of 1 to 64 bytes.
  `first_contact` names one of them.
- **FP-COMP-1.4** Nothing is read from disk or network. One source never stands in for the other.
- **FP-COMP-1.5** An `Error` has the `Rule` that failed, its `Subject`, the other party when the rule is
  between two things, and a sentence. The first problem found is returned.
- **FP-COMP-1.6** Drawings, geometry and prepared meshes need no feature. Model files need `models`
  (VRML, STL) or `step` (STEP, IGES).
- **FP-COMP-1.7** With the feature `serde` a host stores drawings, pinouts, exact geometry, looks and
  styles, and the types of a [reel](CARRIER.md), and writes reports, diagnostics and errors. Names are in
  snake case, lengths the integer nanometres or the millimetres of the type. A key that is not known is
  an error. Meshes and views have files of their own.

## 2. From a drawing

- **FP-COMP-2.1** A `Drawing` has a name, a revision, a `Template`, the contacts and the
  dimensions that `Template::dimensions` lists, each once. `coplanarity` may be left out:

  | Template | Package | Dimensions besides `body_width`, `body_depth`, `height`, `pitch`, `coplanarity` |
  | --- | --- | --- |
  | `GullWing` | formed leads on two or four sides | `contact_length`, `contact_width`, `standoff`, `lead_thickness` |
  | `WrappedChip` | a chip with wrapped ends | `contact_length`, `contact_width`, `contact_thickness` |
  | `NoLead` | terminals under the body's edge | the same, and with an exposed pad `exposed_side`, or `exposed_width` (X) and `exposed_depth` (Y) |
  | `BallGrid` | full balls on a grid | `ball_diameter` |
  | `Header` | two columns of posts through a housing | `housing_height`, `post_size`, `tail_length` |

- **FP-COMP-2.2** A dimension has a minimum, nominal and maximum reading, 0 to 500 mm and in order. A
  basic one has a single value. `Dimension::feature` and `Dimension::datum` tell what its id measures, and
  from where.
- **FP-COMP-2.3** `Dimension::minus` bounds the difference to another dimension. It is checked for the
  values selected.
- **FP-COMP-2.4** `Selection::Pick` takes the minimum, nominal or maximum of every dimension.
  `Selection::Custom` takes given values within the limits, and the nominal of the others. A value
  taken is an even number of nanometres, so that edges lie on the grid.
- **FP-COMP-2.5** `coplanarity`, when given, is 0: every contact stands on the seat. Contacts lie on the pitch.
- **FP-COMP-2.6** `build` gives blocks and balls: `body` first, then the features of each contact in
  contact order, named `pin-<id>-<feature>`. Bends are square steps. No coordinate lies farther out
  than `Drawing::reach`, 20 mm unless changed.
- **FP-COMP-2.7** The result is centred on the origin, from the seat (or the tail of a post) to
  `height`. One feature of every contact stands on the seat, centred on it and of its size within
  twice its tolerance. Solids touch but do not intersect, all are connected to the body, and those of
  two contacts do not touch.
- **FP-COMP-2.8** `validate` checks geometry from anywhere against a drawing: that it was made from it
  and from the values selected, the rules of 2.7, and that every solid is the one `build` gives.
- **FP-COMP-2.9** `Primitive::piece`, and the same of a `SolidReport`, says which piece a solid of
  `build` is, such as a foot, riser, flank or post, by its name, role and contact. It is `None` for a
  solid named otherwise. `Piece::is_seated` says whether such a piece stands on the board.

## 3. Measuring

- **FP-COMP-3.1** `measure` gives the volume, shortest edge and surface of every solid, and of each
  face the whole area and what is `joined` to the same contact, `covered` between a contact and the
  body, and `exposed`. Volumes and areas are mm³ and mm², the shortest edge micrometres.
- **FP-COMP-3.2** It takes 1 to 2048 named solids within 1 m of the origin, from any source. Solids that
  intersect, and contacts that share a face, are errors.

## 4. From ECAD models

- **FP-COMP-4.1** `from_ecad` takes 1 to 32 `EcadModel`s: the entry on the component (scale, then turns
  about X, Y and Z, then offset) with its embedded file, the bytes of a file, or meshes. A path in an
  entry is never opened. Entries that are not visible are left out. The block of an entry that has an
  outline and heights instead of a file is a part where it is drawn. `Supplied::notes` says what an IGES file lost.
- **FP-COMP-4.2** `Placement::Given` keeps the models where their entries put them, and a bad fit is
  only reported. `Placement::Inferred` turns and moves all of them together until their contacts meet
  the pinout's, by the search of [SUPPLIED-MODELS.md](SUPPLIED-MODELS.md#2-placement), and is an error
  when they do not.
- **FP-COMP-4.3** `Pinout::through` names the contacts that go through the board. The others stand on it,
  and a part can have both, such as a socket with tabs. `Pinout::holes` are the unplated holes and slots for pegs, of through-hole and surface parts.
- **FP-COMP-4.4** With `polarized`, a model that fits more than one way around is refused until a turn or
  a `Binding` of a contact chooses. A model that fits upright is not taken to be tipped over.
- **FP-COMP-4.5** A `Binding` says what a part is: its role and, but for the body, its contact. Without
  one, a part over one contact and no other gets that contact and no role. `bound` tells the two
  apart.
- **FP-COMP-4.6** A closed part that faces inwards is turned around, and `facing` says so. An open one
  keeps its faces.
- **FP-COMP-4.7** `Diagnostics` holds the pose that was added, where the way around comes from, other
  poses that fit, the distance of every match, the contacts that nothing stands on or belongs to, and
  conflicts: a seat more than 0.1 mm off the board, or a bound part that is not on its contact. Where
  several parts are bound to a contact, one of them on it is enough, and the others stand on no other
  contact. The seat of a part with pegs or pins is the lowest point over any contact on
  the board. Each part is looked at by itself, so a terminal that ends level with the body beside it stands
  on its contact, and so does a flat lead that goes on inside the body, when it is no wider than the contact.
  A through-hole part that was placed by its contacts may keep the standoff of its file
  ([FP-SUP-2.4](SUPPLIED-MODELS.md#2-placement)), which is no conflict. A generated package has no seat to report.
- **FP-COMP-4.8** `Supplied::check` refuses the first unmatched contact, conflict or, when pin 1 matters,
  ambiguous way around.
- **FP-COMP-4.9** At most 4096 parts, 4 million triangles and 256 MiB a file. Placed parts lie within
  500 mm of the origin.
- **FP-COMP-4.10** `Pinout::of_board` makes the pinout of a library footprint: a contact for each numbered
  pad with copper, as large as that or its hole, with its unplated holes. The first contact is `1` or `A1`, or
  else the first pad.
- **FP-COMP-4.11** `of_model` gives the embedded model of a library footprint as a view: a mesh for each part
  of a STEP file, or for each look of a VRML file, in the frame of the file, with the number of the one pad that it
  belongs to. Separate copies of a shared pin in a generated STEP assembly can be picked individually
  when their meshes are disjoint. `ModelFile::view` and `ModelFile::view_on_board` give the same
  for a file that is placed.

## 5. Drawing them

- **FP-COMP-5.1** `meshes` draws a `Component` of either source, one closed, outward mesh for each solid
  of a drawing, and the surface of each supplied part. A supplied part is named `model-<n>-<id>`, its
  model counted from 1.
- **FP-COMP-5.2** `Appearance` gives a colour and a material slot for the body, terminals, exposed pad,
  balls, unknown parts and, if wanted, the first contact. Supplied parts keep their own colours unless
  `source_colors` is off.
- **FP-COMP-5.3** `Visibility` shows the body, the terminals and the unknown parts, each or not. A view
  without anything visible is an error, and so is a colour that is not within 0 to 1, here and in
  a marking.
- **FP-COMP-5.4** `mark` lays characters of 5 × 7 pixels in the middle of the top of the solid `body`,
  6 pixels apart, and a dot of 0.72 pitch radius one pitch from the edges in the corner of the first
  contact. Pixels are 0.92 of their pitch wide. The ink is flat, 0.001 mm above the body.
- **FP-COMP-5.5** The pitch is the one asked for, or the smallest of 1/16 of the width, 1/11 of the depth
  and 0.17 mm, and smaller for a longer text that would not fit the width so. Below 0.02 mm, or when the
  text is larger than the body, the marking is refused.
- **FP-COMP-5.6** `View::with` adds a marking only where its body is visible.
- **FP-COMP-5.7** `mark_text` is `mark` without the dot and needs no first contact. It refuses a text
  without ink.
- **FP-COMP-5.8** `text` writes with the stroke font of the generated models in the middle of the top, along
  X, with the cap height asked for, or as large as 85 % of the top takes and at most 1.2 mm.
- **FP-COMP-5.9** `print` puts polygons with holes on the top, such as a logo, in millimetres of the package.
  Ink beyond the top is refused.
- **FP-COMP-5.10** `View::by_finish` joins the meshes of one finish and material, for a scene that repeats a
  part many times. It no longer tells the contacts apart.

## 6. Files

- **FP-COMP-6.1** `glb` keeps vertices in millimetres, Z up. The root node alone turns them Y up and
  scales them to metres. There is one material per slot, colour and look, named
  `slot_<number>`. Metal is a metal in it.
- **FP-COMP-6.2** `step` writes AP214 with one closed solid per block or ball, in order and by name.
  A ball is a full sphere of eight faces with a vertex on each pole. Colours are those of the roles.
  Markings are not in it. The same geometry gives the same bytes.
- **FP-COMP-6.3** `step` takes 1 to 2048 solids. Names are 1 to 128 ASCII letters, digits, `-`, `_` or
  `.`, each once. Sides and radii are at least 0.002 mm, and everything is within 1 m of the origin
  and spans at most 1 m.

## 7. From a generated package

- **FP-COMP-7.1** `from_generated` gives the model that `generate` made of any family as a supplied part:
  every solid bound to its contact, rounded leads included, in the colours of the spec. Markings belong
  to the body. The lands of one lead with one number are one contact, as large as all of them.
- **FP-COMP-7.2** Its bounds are those of the picked dimensions. Its origin is `Generated::body_origin`, the
  middle of the largest body with what sticks out of it. A tab or a row of pins at one side leaves that off the
  origin of the footprint. Its STEP file, about the same origin, comes from `export::step` of
  `Generated::model_about_body`, as it has no exact blocks. `Generated::model` is in the frame of the
  footprint, for a library with both.
- **FP-COMP-7.3** `drawn` gives the generated model as a view, in the place it has on its footprint, for
  every package, also one whose pads share a number. Each mesh has the number of its pin. The slots
  are 0 for the body, 1 for metal, 2 for markings and 3 for a substrate. `Faces::All` has every face but
  the walls of the body that metal or the die lies against, whose own surface is there. `Faces::Seen`
  leaves out all that another solid covers, for a body that stays opaque. What is inside a package, and metal
  beside its body such as the flange of a TO-220, has no contact and no role.
- **FP-COMP-7.4** `from_generated` looks for no other turns: the package stands as it was made. Its
  `Diagnostics::alternatives` is empty, also when the package is symmetric. `from_ecad` lists them.

## 8. Styles of pins

For highlighting and selecting. A change of style needs neither a new model nor new meshes.

- **FP-COMP-8.1** A `Style` mixes a colour into that of a mesh by its `strength`, and multiplies the alpha
  by its `opacity`. The default one changes nothing.
- **FP-COMP-8.2** `PinStyles` has a style by contact id for single pins, and one each for the other pins,
  for the body with its markings, and for the rest. A pin's style holds for every mesh with its id. An id
  that the component does not have changes nothing.
- **FP-COMP-8.3** `View::finishes` gives the finish of every mesh in the order of the view's meshes. A
  value outside 0 to 1 is an error.
- **FP-COMP-8.4** `View::pick` gives the nearest mesh that a ray meets, passing through what its style
  or its own colour makes invisible.
- **FP-COMP-8.5** With the feature `models`, `View::scene_model` gives a model for the 3D scene with one
  mesh for each mesh of the view that has triangles, in the same order, with its contact as its pin.
  Meshes that look the same share a material. `Look::of` makes metal shine and all else matt.
- **FP-COMP-8.6** `wettable` gives a view of [elements](ELEMENTS.md#3-wettable-surfaces) and their wettable
  surfaces: one mesh for each surface in the color of its class, with its pin, then the elements that have
  none in their own colors. Metal of the pins that is covered is left out. Styles, `pick` and
  `scene_model` work with it as with any view.
- **FP-COMP-8.7** `View::pick_in` is `pick` for a view that a scene shows moved, turned and scaled.
- **FP-COMP-8.8** `View::restyled` gives the colours that styles change, by the number of the mesh in
  `scene_model`.

## Known gaps

- Bends, fillets and mold draft are not modelled. The [families](FAMILIES.md) have them.
- A supplied model has no volume, dimensions or limits: it is a surface somebody else made. It takes no
  marking, as its top may not be flat, and is not written as STEP again.
- J-leads, staggered pins and headers of other than two columns have no template. The
  [families](FAMILIES.md) make them, for 7.1.
- `fptool` does not use this module. The previewer uses sections 7.3 and 8.

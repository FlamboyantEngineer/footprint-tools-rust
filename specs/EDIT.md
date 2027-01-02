# Editing a footprint of a library

Main tests: the tests of [`src/edit.rs`](../crates/footprint-tools/src/edit.rs),
[`tests/package/edits.rs`](../crates/footprint-tools/tests/package/edits.rs) and
[`tests/library/edits.rs`](../crates/footprint-tools/tests/library/edits.rs).

`edit::apply(board, edit, file)` changes a footprint that a library reader gave as an
`ecad_model::Board`. It returns a new board and leaves the given one alone. `update_footprint` of
`kicad_tools::library` and of `altium_tools::write` put the difference into the library file.

## 1. The edit

- **FP-EDIT-1.1** A `FootprintEdit` is a value for `serde`, JSON or TOML. What it leaves out stays as it
  is. Unknown keys do not parse.
- **FP-EDIT-1.2** Lengths are millimetres, X right and Y up, and angles degrees counter-clockwise. Every
  number is finite and at most 1000 in size.
- **FP-EDIT-1.3** Everything that cannot be done is an `EditError` with a sentence, and nothing is
  changed then. An edit that changes nothing is an error too.
- **FP-EDIT-1.4** `edit::schema()` is the JSON Schema of an edit, with the limits of its numbers and the
  names of the shapes, for a model that writes one. It says of colours what that of a spec does.
- **FP-EDIT-1.5** An `EditError` has the kind of its reason, and the key of the edit and the item of its list
  when one of them is wrong. It can be written as data.

| Key | Meaning |
| --- | --- |
| `name` | New name; characters that are not safe in a file name become `_` |
| `description` | New description |
| `pads` | Changes to pads, in this order |
| `add_pads` | New pads: `number`, `center`, `like`, and optionally `size`, `rotation`, `drill`, `slot_length` and `slot_rotation` |
| `remove_pads` | Numbers of pads to take out |
| `remove_drawings` | Drawings to take out, by their index in `edit::describe` |
| `clear_layers` | Layers to take all drawings from |
| `add_drawings` | New lines and shapes, as `footprint.drawings` of a [spec](FOOTPRINT.md#1-drawing) |
| `remove_holes` | Centers of unplated holes to take out |
| `add_holes` | New unplated holes and slots, as `footprint.holes` of a [spec](FOOTPRINT.md#1-drawing) |
| `model` | `index`, `file`, `rotation`, `offset`, `scale`, `colors`, `finishes`, `remove_marks`, `areas`, `remove` |

## 2. Pads

- **FP-EDIT-2.1** `numbers` names the pads by the numbers they had before the edit, so that numbers can
  be swapped. A repeated number in one list selects each pad only once. `*` is every pad with a number.
  A number that the footprint lacks is an error that lists
  those it has.
- **FP-EDIT-2.2** `at` chooses the pad within 0.005 mm of that place, among several of one number. Where pads
  of one number and different kinds share it, as an exposed pad and the via in its middle, it is the
  largest one before the edit, or both where one as large is on each face. An earlier resize in the same edit cannot redirect a later change to the via.
- **FP-EDIT-2.3** `new_number`, `center`, `shift`, `outward`, `size`, `rotation`, `shape`, `corner`,
  `drill`, `slot_length` and `slot_rotation` apply in this order. `center` is for one pad. `outward` moves away from the origin along the
  axis on which the pad is farther out, or towards it when negative, but not to it or over it. A new
  number is not blank.
- **FP-EDIT-2.4** `shape` is `rect`, `round_rect`, `circle` or `oval`. `corner` is the radius of a round
  rectangle as a part of the shorter side, 0 to 0.5. A pad keeps that part when only its size changes,
  and one that had none gets 0.25. `corner` with another shape is an error.
- **FP-EDIT-2.5** A circle that is given two different sides becomes an oval. Asking for a circle with
  two different sides is an error.
- **FP-EDIT-2.6** A custom, chamfered or trapezoid pad takes a new size or corner only together with a
  new shape, and one of copper areas (FP-EDIT-2.13) takes none. A pad with another shape on some layers (a pad stack) takes no new size, shape or corner.
- **FP-EDIT-2.7** `drill` changes the hole of a pad that has one. The straight part of a slot keeps its
  length. `slot_length` makes the hole a slot, longer than wide after rounding to nanometres,
  or changes the slot. Only an explicit 0 makes it
  round. `slot_rotation` turns a slot from the X axis of the pad. A half turn of the slot alone
  changes nothing. Sizes and holes are at least 0.001 mm,
  and after a new size, shape, corner or hole a plated pad has copper all around its hole. Checks
  against rounded edges include the hole offset and both ends of a slot. In a pad stack the same
  check applies to each rectangular, rounded, oval or circular land at its own offset.
- **FP-EDIT-2.8** Pads of one number but of different kinds, such as an exposed pad and its vias, or a pad
  and a stencil window beside it, are not
  given one size, shape, corner or hole, whichever other pads the edit names. `at` chooses among them.
- **FP-EDIT-2.9** A new pad copies everything else from the largest pad with the number `like`, the first of
  several as large, as it was before the edit. Size is that of the box around the copper, not of the
  anchor of a free-form pad. The copy and its openings inherit neither the net nor the original file's pad IDs.
  With `drill`, the copy of a pad without a hole is a plated
  through-hole pad: copper and mask openings on both faces, no paste and no openings of its own.
- **FP-EDIT-2.10** A mask or paste opening of its own shape is a pad without copper or drill, or a filled
  drawing on a mask or paste layer, as an Altium library has it.
  A hole on mask layers stays independent of any surrounding pad. An opening belongs
  to the smallest numbered pad that contains it, to 0.1 mm, a pad without a hole first, or else to the only
  pad that it surrounds. The pad has copper on a face that it opens, and its number where the opening has one.
  An opening over several pads is of none of them, where the vias within a pad do not count. It moves, turns,
  is copied, gets the new number and is removed with that pad. When several edits move the pad, the opening follows
  from the original position and rotation to the final ones without intermediate rounding.
  A rectangular paste opening in the middle of a rectangular pad, not larger than it, keeps its part of the width and
  height when the pad gets a new size: an Altium library has a pad with a paste ratio like that.
  A resize that would leave such an opening with zero width or height on the board grid is refused.
  Otherwise a new size or shape for a pad with such openings is an error.
- **FP-EDIT-2.12** `remove_holes` takes out the unplated holes within 0.005 mm of each place, which is an
  error where there is none. The center includes any drill offset rotated with the pad.
  `add_holes` comes after it, so that a hole can be changed.
- **FP-EDIT-2.13** Altium has no pads of a free shape: a library holds a small pad and areas of the exact shape on
  copper, mask and paste. Filled copper areas that touch a numbered pad on its layer, or each other, are that pad's: they
  move, turn, are copied and are removed with it, and its size, shape and corner do not change. Its
  center is that of the small pad. A via in a pad has no part in this. Where several pads are on one area, an
  edit has to move all of them as one piece or remove all of them, and none of them is copied: anything
  else is an error. So is a copy with a new hole. `altium_tools` does not change areas in
  place: `update_footprint` refuses such an edit whole, and `put_footprint` with `replace` writes it.
- **FP-EDIT-2.11** Removing every numbered pad can leave a mechanical footprint. Removing
  pads or models must leave at least one pad, hole, graphic or model.

## 3. The 3D model

- **FP-EDIT-3.1** `file` replaces the models by one that is placed as [SUPPLIED-MODELS.md](SUPPLIED-MODELS.md#2-placement)
  says. The caller reads the file and passes its bytes. This needs the feature `models`, and `step` for
  STEP files.
- **FP-EDIT-3.2** Without `file`, `rotation` and `offset` replace those of the first model, and `colors`
  are written into it when it is an embedded STEP file. One of another format, such as IGES, is a STEP file
  then, and its entry says so. The other models stay.
- **FP-EDIT-3.3** `remove` takes all models out. Another key beside it but `index` is an error.
- **FP-EDIT-3.4** `edit::apply_with_warnings` also returns what to check: that a new model fits more than
  one way around, unless the edit gives its rotation, and what a new IGES model lost when it was converted. A `Warning` is data, and as text a sentence.
- **FP-EDIT-3.5** `index` chooses one of several models, counted from 0 as in `edit::describe`: only that one
  is replaced, changed or taken out. `scale` is the size against that of the file along its X, Y and Z, not
  0. A new file with it needs a rotation and an offset.

## 4. Drawings

- **FP-EDIT-5.1** `add_drawings` draws lines and shapes at any place, open or filled, on the layers and
  with the limits of FP-ART-1.17. They come after the drawings that are there.
- **FP-EDIT-5.2** `remove_drawings` takes out drawings by their index in the footprint as it was read, an
  unknown one being an error. `clear_layers` takes out all that are on a layer. Both come before
  `add_drawings`, and texts stay. A drawing is changed by removing it and adding the new one.

## 5. Helpers

- **FP-EDIT-4.1** `outline` gives the numbered lands and the unplated holes of a board as a `Footprint`,
  to place models on it and to list their parts. Drilled lands and unplated holes use the drill center
  rounded to whole nanometres after rotation. The copper stays at its original position. A free-form pad
  is the box around its copper, with the areas of FP-EDIT-2.13. Openings are no lands, with a number or without.
- **FP-EDIT-4.2** `changes` lists the differences of two versions for people, one line for pads that
  changed alike and one for each layer whose drawings changed. Identical pads and drawings are
  matched one for one, so extra copies count even if the library reorders them. Equivalent
  pad rotations and slot axes still match after reordering.
  A slot is told by its width, length and axis on the footprint, including the turn of the pad.
  Opposite turns of the pad and slot leave the axis unchanged. A pad turn is told from where to
  where, and a whole turn makes no difference. Layers, mask, paste and nets are
  `other settings`. A description has one line, also when the file keeps it in two places or had one of them
  empty. Copper areas, tracks and texts that came or went have a line for each layer, except the hidden
  text of a property that changed, and vias and holes
  without a pad one each. What else differs, such as the height, is one line, so that the list is
  empty only where nothing differs but turns and order.
- **FP-EDIT-4.3** `edit::describe` gives the name, the description, the pads, the drawings and the models of a footprint
  in the units and the words of an edit. A pad described so and put into an edit changes nothing. It
  also has what an edit cannot give: the offset of a hole, unplated holes, openings without
  copper, and shapes of their own by their name (`PadShape::as_str` of `ecad-model`). A pad with areas of
  FP-EDIT-2.13 has a shape of its own. Only the separate
  openings of FP-EDIT-2.10 that are pads have `opening` set. A drawing that
  FP-ART-1.17 cannot say, such as an ellipse, has the box around it instead. A model has its scale when it
  is not 1, whether it is hidden and its opacity. The models for simulation are listed apart, and an edit
  leaves them alone. `edit::contact_count` counts distinct nonempty pad numbers exactly as
  `FootprintDescription::contacts` does, including case and leading zeroes.
- **FP-EDIT-4.4** `diff` gives the differences of `changes` as data: a `Change` for all pads that changed
  exactly alike, with the numbers of the pads and the values before and after.

## Known gaps

- Silkscreen, fabrication and courtyard do not follow the pads. Texts cannot be changed.
- Mask and paste settings and layers cannot be changed, nor pads without a number other than with the
  pad they belong to.
- `fptool` and the previewer have no command for it.

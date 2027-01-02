# Supplied 3D models

Main tests: [`tests/package/supplied.rs`](../crates/footprint-tools/tests/package/supplied.rs) and the tests of
[`src/parts.rs`](../crates/footprint-tools/src/parts.rs).

A model that a manufacturer supplies can take the place of the generated one. `supplied::fit` works
on triangles and needs no feature. Reading files needs `models`, and STEP and IGES files `step`.

## 1. Files

- **FP-SUP-1.1** STEP, IGES, VRML 2 and STL files are read, by their extension, STEP also with the triangles of AP242.
  Compressed files (`.stpz`, `.stepz`, `.stp.gz`, `.wrz`), in ZIP or gzip, are unpacked and renamed `.step` and `.wrl`. The files
  of a STEP assembly (`.stpa`) become one `.step` file, `.p21` is renamed `.step` and `.vrml` is renamed `.wrl`.
  A file with no extension or an unknown one, such as a `.zip` archive with one model in it, is told by its contents,
  and its name gets the extension of its format: `part.zip` becomes `part.step`.
  `supplied::plain_model` applies these rules to an embedded model. Part lists and library
  writers also identify a model when the reader left its format unknown.
- **FP-SUP-1.2** A STEP or IGES file without the feature `step` is an error that says so, including
  when its contents alone identify the format.
- **FP-SUP-1.3** The file goes into the board and the libraries with its bytes unchanged, unless it
  was compressed, is an IGES file or the spec colours its parts, gives it finishes or takes marks off it.
- **FP-SUP-1.4** `ModelFile` reads its file once, to place it on several footprints, to colour it and to
  list its parts (`ModelFile::parts`). It keeps the last colouring.
- **FP-SUP-1.5** `supplied::to_step` makes a STEP file of a placed VRML or STL model, with its place,
  names, colours and finishes. Triangles that lie in one plane become one flat face. The faces are surfaces, not
  solids: such files are seldom closed. A STEP model stays as it is, unpacked when it
  was compressed. Embedded STEP files also get the plain file names of FP-SUP-1.1 when the bytes
  are already unpacked. A converted file such as `part.iges.gz` becomes `part.step`.
  With the model it returns the notes of the conversion, which are those of FP-SUP-1.8 for an IGES file.
- **FP-SUP-1.6** A STEP file whose names are in another encoding than UTF-8 is read and coloured, and keeps
  the bytes of its names.
- **FP-SUP-1.8** An IGES file (`.igs`, `.iges`) becomes a STEP file when it is opened, with its exact surfaces, its loose
  faces joined into solids, its colours and its names. From then on it is that file, with the extension `.step`: in
  libraries, for colours, finishes and marks, and for the names of parts. `ModelFile::notes` says so, and what could not be
  read, with the code `footprint.model.left-out`. The same notes are in what `library::altium` and `component::from_ecad` return. How it is converted is in the [specification](https://github.com/FlamboyantEngineer/pcb-viewer-rust/blob/dev/specs/IGES.md) of `pcb-scene3d`.
- **FP-SUP-1.7** A refusal is a `ModelError`: a `ModelReason` for the program and a sentence for the user.

## 2. Placement

- **FP-SUP-2.1** A model is turned about X, then Y, then Z, in degrees, and then moved by the offset in
  millimetres. The board's surface is at height 0.
- **FP-SUP-2.2** With both `rotation` and `offset` the model is placed as given, and whether it fits is not
  checked. A file that is no model is refused all the same; without the feature `step` a STEP file has only
  to start as one, allowing a byte order mark, spaces and leading comments. Every angle and offset is a finite number of at most 1000, or the model is refused.
- **FP-SUP-2.3** On footprints with lands, without `rotation` the 24 quarter turns are tried.
  With `rotation` only that turn is tried. An `offset` given alone replaces the one found.
  Without lands, `place` and `place_on_board` use the model's own frame. Each missing transform
  defaults to zero and no contact fit is returned.
- **FP-SUP-2.4** On a footprint with plated holes, the model is cut at each level from its lowest point
  up. Every piece of a cut must stand in a hole of its own, plated or not. Only where that fails may
  pieces share a hole: the prongs of a forked leg, which fit into it together and count as one. The
  highest cut with the most pieces gives the position, and the first level where something fits no hole is the seating
  plane. Leads that fit their holes up to the body show no standoff. So the height of the file is kept when its Z = 0 lies
  between that plane and the tips of the leads, more than 0.1 mm above these, with a pin in every plated hole there and
  at most 0.25 mm from where it is found. This is not for contacts on lands beside the pins. Where the footprint also has lands without a hole, the contacts beside the pins begin at the
  seating plane, and count when every such land has one. A drilled land whose middle lies in a larger land of its number without a hole is a via, such
  as a thermal via of an exposed pad: it is no hole for a pin.
- **FP-SUP-2.5** That fit needs a piece in every plated hole and at most 0.25 mm from any hole's centre.
  Of the ways to put the pieces into holes, the one that fills the most plated holes counts, then the
  one with the smallest error.
- **FP-SUP-2.6** On a footprint without plated holes, and for a model without pegs in 2.9, the contacts within 0.1 mm of the lowest point
  are centred on the lands as a whole. When the file's own X and Y differ from that by at most 0.25 mm and pass the
  same check, they are kept: a tab and its leads have unequal goals, so the middle of their lands is not that of the part.
  Where the lands are centred on the origin they are only kept when the error is not larger by more than 0.01 mm.
  Every contact must lie on a land and every land must have one,
  except the vias of 2.4. A chip whose body and terminals
  lie in one plane is one piece on both of its two lands, and takes most of their width. A contact where lands overlap is on all of them. One contact may stand on several
  lands when all of the footprint's have one number.
- **FP-SUP-2.7** The best fit has the most contacts, then the smallest error with the contacts centred. A model that fits
  both ways up along one axis of its file has the positive end of that axis up, whatever the errors: metal on
  its top can look like terminals. Between two axes errors within 0.1 mm are equal. Then the one counts whose contacts
  cover the most of the lands, by more than 15 %, as the side of a round part touches its land in a line. What is
  still equal stands with Z up, else with Y up.
  `alternatives` counts the other turns that fit as well, within 0.01 mm, or better: check pin 1 when
  it is not 0. `Fit::warning` is the sentence for the user.
- **FP-SUP-2.8** When no turn fits, the result is an error that asks for a rotation and an offset. With a given `rotation`
  it names that one, and asks for the offset or for no rotation.
- **FP-SUP-2.9** Pegs need `footprint.holes`, or nothing fits. On a footprint without plated holes, the
  pegs of a surface part are followed up from their tips as in 2.4 and give the position, at most
  0.25 mm from the centres of their holes. Where something that stands in no hole begins, every other
  contact within 0.1 mm must lie on a land and every land must have one. A hole may stay empty. A body wider than the
  hole of its own peg, as that of a standoff, stands on the land around that hole.
- **FP-SUP-2.10** `fit_board`, `place_on_board` and `parts::of_supplied_on_board` take the board of a
  library footprint instead of a `Footprint`, and go by the holes its pads really have: slots with
  their length and direction, and holes beside the middle of their copper.
- **FP-SUP-2.11** A search takes at most 1,000,000,000 steps, about one for every triangle, hole or land
  looked at, which is some seconds. A model that needs more is an error that asks for a rotation and an
  offset, as is one that is not finite or reaches farther than 1 km.
- **FP-SUP-2.12** `fits` and `fits_board` give the best fit and then the `alternatives` that are as good, for a
  user to turn the model around.

## 3. Parts and colours

- **FP-SUP-3.1** `parts::of_model` lists the solids of a generated model, `parts::of_supplied` those of
  a placed STEP file. A part has an id, the name and colour in the file, its bounds on the footprint
  and the numbers of its pads.
- **FP-SUP-3.2** The id in a generated model is the solid's name. In a STEP file it is a number, `1`,
  and `1.1`, `1.2` for what stands on the faces of solid 1, such as pins and pegs. The same file always
  gives the same ids. All placements of a shared STEP solid have one id and take the same colour.
  To edit the colour of one generated pin, set it before export or write with `export::step::write_flat`.
- **FP-SUP-3.3** A part belongs to a drilled pad when it reaches more than 0.1 mm below the board inside
  its hole, or lies within the land seen from above. The land of a surface pad belongs to one part of those that come
  within 0.1 mm of it: the one with the largest product of two shares, that of its underside up to that height which
  is on the land and that of the land which this covers. So neither a low body nor the lead of the next land takes it.
  Where no part has an underside there, as balls and round terminals may not, it is the smallest part.
- **FP-SUP-3.4** `model.colors` maps ids to colours. A key that ends in `*` is for every id that starts
  with the rest. The exact id wins, then the longest key.
- **FP-SUP-3.5** A key that names no part is an error that lists the ids. So is a colour that does not
  read: a component outside 0 to 1, or a text that is not `#` and six hexadecimal digits.
- **FP-SUP-3.6** Without `model.file` the colours are for the generated model. With it, the file must
  be STEP, and the colours are written into it.

## 4. Finishes and marks

What the finishes and marks are, how they are recommended and what changes in the file is specified in
[REFINE.md](https://github.com/FlamboyantEngineer/pcb-viewer-rust/blob/main/specs/REFINE.md) of `pcb-viewer-rust`.

- **FP-SUP-4.1** `ModelFile::survey` lists the colours of a STEP, IGES or VRML model with the metal or standard plastic
  that each most likely stands for, and the writing and signs on it with whether they should go.
- **FP-SUP-4.2** `model.finishes` maps colours to finishes, `model.remove_marks` names the marks that go. Without them
  the model stays as it is: nothing is reshaded or removed that the spec does not name.
  `SuppliedModel::recommend` fills in the recommended ones where the spec has neither; an empty map or list
  is a decision, and stays. A colour from `model.colors` was chosen on purpose, so it becomes a recommended
  metal but keeps its own shade where a plastic is recommended.
- **FP-SUP-4.3** The colours of the parts come first. The finishes then go by the colours that the model has with
  them, which are those of the survey.
- **FP-SUP-4.4** A colour, finish or mark that is not there is an error that lists those there are. An STL model has
  neither finishes nor removals.
- **FP-SUP-4.6** `model.areas` gives bodies, volumes and faces a metal or plastic whatever their colour, for a model
  that comes in one colour: a list of tables with `pieces` (`1`, `1.2`, `1.*`, `f12`, `f12-f40`), `finish` and an
  optional `name`. They go over the finishes by colour, and a later one over an earlier one. `ModelFile::pieces` lists
  what can be named. A piece that is not there is an error.
- **FP-SUP-4.5** The place on the footprint is found with the file as it was given.

## Known gaps

- Two pins of a wrong part can pass for a forked leg when one hole has room for both and every hole
  has a pin.
- glTF, OBJ and native CAD files are not read.
- A surface part whose body starts at the height of its contacts needs `rotation` and `offset`: the
  two are one piece in every cut.
- A part that fits upside down and has the negative end of an axis up in its file is put on its head. It counts among the
  `alternatives`.
- A part of leads whose file has neither the board's height nor a wide section of the leads at Z = 0 stands with its body on the
  board. Its standoff needs `offset`.
- Only quarter turns are searched. Another angle needs `rotation`.
- A supplied model is one size: it does not follow the pick.
- A model is not scaled. A file in other units than it states does not fit.

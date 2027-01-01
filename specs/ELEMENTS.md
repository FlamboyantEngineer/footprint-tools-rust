# Elements

The solids of a [generated model](MODELS.md) one by one, for a simulation that gives each a material
and a mesh. `footprint_tools::elements`.

- **FP-ELEM-1.1** `of` gives every solid but the markings as an element of one kind: `Die`; `Resistive`,
  the element of a chip resistor; `Pellet`, that of a tantalum capacitor; `Quartz`, that of a
  crystal; `Frame`, the paddle, its tie bars, the mounts of a quartz and the flange or header that a die
  lies on; `Pad`, the exposed one; `Lead`, also one that has the number of the pad; `Ball`;
  `Metal`, any other metal of the body; `Substrate`, of laminate or ceramic; `Insulator`, the ceramic
  or glass around a lead in a metal case; `Encapsulant`, the mold compound of a package that
  has a die; and `Housing`, any other body, such as the block that a passive part is. The solder mask of a
  substrate under a metal cover is part of the `Substrate`.
- **FP-ELEM-1.2** An element of a pin has its number. A lead and what continues it inside the package are
  one element. Elements with the same number are one conductor.
- **FP-ELEM-1.3** The id of an element is its own in the package, `die`, `encapsulant`, `lead_3`, then
  `lead_3_2` for another of the same, and stays the same when the package is generated again.
- **FP-ELEM-1.4** Every element is closed. `surface` gives its vertices and triangles without gaps, in
  millimetres. With the lead frame no two elements share space, and the encapsulant is hollow where the
  others are. Without it the leads reach into the body: there the first in the list has the volume. The die,
  the resistive element, the pellet or the quartz comes first, then metal, the substrate, and last the encapsulant.
  The hollow of a ceramic or metal case is no element: it is what the others leave free.
- **FP-ELEM-1.5** `model` gives elements to the [exporters](EXPORTS.md). A STEP file has one solid for each,
  by its id and in the order of the list, which holds for a mesher that does not read the names.
- **FP-ELEM-1.6** `Kind::name` is the word that starts the ids, and `Kind::ALL` lists the kinds. As data a kind is its
  name, and so are the facing, finish, reach and class of a surface and the flanks, in small letters.

## 2. Volumes

- **FP-ELEM-2.1** `Element::volume` is what an element encloses, in mm³: that of the exact ball, or else of its
  facets. `volumes` gives that of each in their order with shared space counted once, for the first (1.4),
  so that the sum is the volume of the package.

## 3. Wettable surfaces

- **FP-ELEM-3.1** `wettable` gives the metal of the pins (`Lead`, `Pad` and `Ball`) that no other element
  covers, as triangles in the place they have on the footprint. The hollow of a case is not outside, and
  its metal is left out.
- **FP-ELEM-3.2** A surface has one pin, one element, one finish, one reach and one way that it faces: `Down` to the
  board, `Up`, `Out` of the body along the lead, `In` to the body, or `Side`. On a gull wing `Out` has the
  toe and `In` the heel. A contact that leaves no side of the body, such as a ball or a pin of a grid, has
  only `Down`, `Up` and `Side`. Halfway between two, `Down` and `Up` come first, then `Out` and `In`.
- **FP-ELEM-3.3** The finish is `Cut`, bare metal that may not take solder, where a lead was cut from its
  frame or wire after plating: the tip of a gull wing or a flat lead, the inner end of a lead folded under
  the body, the blunt ends of other leads, and the metal of a plastic no-lead package at the side of its
  body. With `Flanks::Wettable` the last is `Plated`, as all else is.
- **FP-ELEM-3.4** `area` is in mm². `area_up_to` is that of the part no higher over the board than a
  joint, and `heights` gives the lowest and the highest point.
- **FP-ELEM-3.5** `plating_up_to` is the volume of a coat of a given thickness on that part, in mm³: the
  finish that melts into the joint. Metal that is `Cut` or `Beyond` has none. A ball melts as a whole: that is its volume.
- **FP-ELEM-3.6** The elements can be those of any model, made by the caller from closed solids. Without a
  generated package a pin has only `Down`, `Up` and `Side`, and all of it is `Plated` and in `Joint`.
- **FP-ELEM-3.7** The reach is `Joint` where solder of the board can get, and `Beyond` where it is too far up
  the lead. The limit of a gull wing, a J-lead or a lead folded under the body is half a
  thickness under the lead where it leaves the body: the top of the foot, the toe, the heel and the riser are
  within it, and the shoulder is beyond. A pin through the board is within it below the board's upper side,
  and every piece of its lead above that is beyond, whether it is one element with the pin or not. Where
  several leads have one number, each surface has the limit, the ends and the directions of the lead that it
  is on. All other metal is within it. A surface that goes over the limit is split there.
- **FP-ELEM-3.8** `Surface::class` puts all of this in one word: `Beyond` for what is out of reach, else `Cut`
  for bare metal, else the way that it faces. `SurfaceClass` has a name and a color for each, for a legend.
  `component::wettable` [draws them](COMPONENT.md#8-styles-of-pins).

## Known gaps

- The die and the lead frame are [estimates](MODELS.md#7-inside-the-package), and only there with `inside`
  in the spec. Bond wires, die attach and plating are not modelled.
- An element has no material properties: its kind says what it is, not which compound or alloy. The simulation
  has those, and the thickness and the alloy of the plating.
- The limits of FP-ELEM-3.7 are where a joint ends at most. How high one gets is for the simulation, as is
  the fillet of a pin on the upper side of the board.
- Round leads have up to 5 % less volume and area than true ones, by their facets. The area of a
  ball is up to 15 % less, and its volume is exact.
- Steps and dimples of wettable flanks are not drawn, only their finish differs.
- The metal of a tab or a flange that has no pin number is in no surface, even if a part is soldered by it.
- The surfaces of the contacts of a connector have the ends for the other half too: tell them by height.
- A supplied model is not taken apart by `of`. Its [parts](SUPPLIED-MODELS.md) have names and colours.

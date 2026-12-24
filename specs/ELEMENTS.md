# Elements

The solids of a [generated model](MODELS.md) one by one, for a simulation that gives each a material
and a mesh. `footprint_tools::elements`.

- **FP-ELEM-1.1** `of` gives every solid but the markings as an element of one kind: `Die`; `Resistive`,
  the element of a chip resistor; `Pellet`, that of a tantalum capacitor; `Quartz`, that of a
  crystal; `Frame`, the paddle, its tie bars, the mounts of a quartz and the flange or header that a die
  lies on; `Pad`, the exposed one; `Lead`; `Ball`;
  `Metal`, any other metal of the body; `Substrate`, of laminate or ceramic; `Insulator`, the ceramic
  or glass around a lead in a metal case; `Encapsulant`, the mold compound of a package that
  has a die; and `Housing`, any other body, such as the block that a passive part is.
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

## Known gaps

- The die and the lead frame are [estimates](MODELS.md#7-inside-the-package), and only there with `inside`
  in the spec. Bond wires, die attach and plating are not modelled.
- An element has no material properties: its kind says what it is, not which compound or alloy.
- A supplied model is not taken apart. Its [parts](SUPPLIED-MODELS.md) have names and colours.

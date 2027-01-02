# The previewer

Main tests: the tests of
[`crates/footprint-viewer/src/lib.rs`](../crates/footprint-viewer/src/lib.rs).

`fpview` shows a footprint in 2D and its 3D model side by side. The same app builds for the web.

## 1. Starting

- **FP-VIEW-1.1** `fpview [spec.toml|spec.json|datasheet.pdf|EXAMPLE|PACKAGE]` opens a file, an example
  by its title, or a package by any [name](NAMES.md). Without an argument, or with an unknown one, it
  opens an 0603 resistor, and says why the name is unknown. For a file that cannot be read it says why.
- **FP-VIEW-1.2** `scripts/build-web.sh` builds the web version into `dist/web`: `index.html`,
  `footprint_viewer.js` and `footprint_viewer_bg.wasm`. It needs a web server and WebGL 2, and nothing
  from the network.
- **FP-VIEW-1.3** On the web, `?spec=` names the example or the package: `index.html?spec=MS-012-AA`,
  `?spec=SOJ127P1118X376-32N`. A text with an equals sign is a spec in TOML. `index.html#MS-012-AA`
  opens a package as well.
- **FP-VIEW-1.4** `scripts\demo-web.cmd` builds and serves the web version on Windows.

The window has the packages in a dock on the left, the properties in a dock on the right and the two
views between them. The docks and their widgets are those of rusty-components.

## 2. The properties

- **FP-VIEW-2.1** The dock on the right has "Properties", sections of rows whose filter keeps the rows
  with its text, and "Spec". One of a few choices is picked from segments, all of them in view. A row
  that differs from the usual value has a mark.
- **FP-VIEW-2.2** "Sizes" chooses the least, nominal or greatest pick of the 3D model.
- **FP-VIEW-2.3** "Footprint" has the settings of [FOOTPRINT.md](FOOTPRINT.md#4-house-style). The density
  level is not offered where it changes nothing: for drawn lands, or a level set by the spec.
- **FP-VIEW-2.4** Every marking value has a field. A value typed there wins over the spec's text until
  another spec is opened.
- **FP-VIEW-2.5** The bar over the views says the name, the IPC name when it differs, the pad count (vias
  included) and the body size.
- **FP-VIEW-2.6** "Spec" has the spec as TOML. The views follow 0.2 s after the last key. An error stands
  in the bar over the views, which keep the last footprint that worked.
- **FP-VIEW-2.7** The [notes](CONVENTIONS.md#3-generation) of the generator stand first in the
  properties, and their number is on the tab.
- **FP-VIEW-2.8** Every dimension that the family reads has fields for its least, nominal and greatest
  value in millimetres, filled with the values used. An emptied row takes the outline's values again.
  The kind of package, where the family makes several from the same dimensions, its counts, switches and
  prefix, and the form, lens, colors and bands of the body are
  rows as well. A change is written to the spec, whose comments are then gone, and the views follow
  as in 2.6. The third button of the bar opens the package again with the usual values and settings.
- **FP-VIEW-2.9** "Pins" of a header or socket has a button for each pin, in the rows and columns that the
  pins have in the 2D view. It removes the pin with its pad
  (`pins.missing`), or puts it back. A header made shorter forgets the removed pins it no longer has.
- **FP-VIEW-2.10** "Markings" has the lines of text on the body, one field more than there are lines, up
  to four. An emptied last line is gone. "Side" offers the sides of the body that take text, and "Text
  color" replaces the usual color. The code that a resistor has on its own stands there as
  `{resistance_code}`. A resistor whose spec has no resistance shows that of 10k as an example, to
  edit. Emptied fields print nothing, on a resistor too. A package that takes no text says so.
- **FP-VIEW-2.11** "Holes" of a part with pins through the board has the drill, the length of a slot and
  the pad diameter of the pins, `footprint.through.hole`, `slot_length` and `pad` of the spec. An emptied one is that for the pin again.
- **FP-VIEW-2.12** "Mounting" of a package with a flange has it upright, lying on its flange or lying on
  its face. A built-in outline gives way to the one that is mounted so, with its own leads.
- **FP-VIEW-2.13** "Inside", where the package can have one, has nothing, the die, or the frame and the
  die, with the size, the thickness and the center of the die (`inside` of the spec). A chip resistor has
  its resistive element there, a tantalum capacitor its pellet, and a crystal its quartz. A socket for a pin header has nothing
  its contacts or simplified contacts, without sizes. A standoff has its thread there.

## 3. The views

- **FP-VIEW-3.1** The 2D view shows copper, holes, silkscreen and the courtyard. Solder mask, solder
  paste and fabrication are off at first.
- **FP-VIEW-3.2** The 3D view leaves 1 mm around the courtyard and artwork, including the reference. Solder
  paste is off at first. The projection is perspective or orthographic. "Wireframe" shows the package as
  the edges of its triangles, seen through, and is off at first.
- **FP-VIEW-3.3** Another package fits both views again. Another setting or pick keeps them.
- **FP-VIEW-3.4** A cross in the 2D view marks the footprint's origin, at the same size at any zoom.
- **FP-VIEW-3.5** The views are beside each other, or one above the other where they have more height than
  width, with a handle between them. In a window under 960 points wide the docks are bars at the
  edges, whose panes open over the views. Choosing a package closes them.
- **FP-VIEW-3.6** The bottom left corner of the 3D view says how many triangles the package's model
  has. The board and the footprint are not counted, and hiding layers does not change it.
- **FP-VIEW-3.7** Each view has "Layers" at its top right, which folds: a row for each layer with an eye
  that shows or hides it, its color and its name. The model of the package has no color there. A right click on a row offers "Show only this layer",
  which Alt-click does too, "Show all" and "Hide all". A click on a name draws that layer over the others
  in 2D, and shows or hides it in 3D. The next package keeps the choice. It is the layer list of
  `ecad-egui`, with its names and keys.
- **FP-VIEW-3.8** The pin under the pointer lights up in both views, with its pads, and a tooltip has its
  number. A click selects it, or no longer when it was the only one. With Shift, Ctrl or Cmd it is added
  or taken away. A click beside the pins selects none. The next package keeps the numbers it has.
- **FP-VIEW-3.9** "See-through body" fades the body, its lid or metal cover and its markings, and the pointer reaches the pins
  through it. It is switched on when a package gets a die, or a socket its contacts.
- **FP-VIEW-3.10** "Wettable surfaces" shows the [surfaces of the pins that solder can wet](ELEMENTS.md#3-wettable-surfaces)
  of the detailed model, each in the color of its class, without the markings. A legend at the bottom right
  has the classes that the package has and the area of each, on the selected pins or on all of them.
  Selected pins keep their colors there, and the others fade. It is off at first, the next package keeps it,
  and a supplied model has none.

## 4. Dropped files

- **FP-VIEW-4.1** A `.toml` or `.json` spec replaces the current one. A TOML comment that resembles a model
  header does not override the spec extension.
- **FP-VIEW-4.2** A PDF becomes a [draft](EXTRACTION.md), with "Spec" open and its notes in the
  properties.
- **FP-VIEW-4.3** A STEP, IGES, VRML or STL file is placed on the footprint shown, in place of the generated
  model, until "Use the generated model" is pressed or another package is opened. One in a ZIP archive, or with an
  extension that tells nothing, is known by [its contents](SUPPLIED-MODELS.md#1-files). The properties say
  how it was placed, and that an IGES file was converted.
- **FP-VIEW-4.4** A spec that names a model file asks for it to be dropped. The previewer does not open
  it by itself. Of files dropped together the models are opened last, so that a spec and its model may
  come in any order.
- **FP-VIEW-4.5** Any other file, a spec that is not UTF-8 or a JSON spec that does not read leaves the
  spec, the values and the model as they are, and the bar over the views says why.

## 5. The packages

- **FP-VIEW-5.1** "Packages" in the dock on the left has the [catalogue](OUTLINES.md#1-use), every type of package that can be made, by
  group: at least one for each family and each form of [name](NAMES.md). Parts with a look of their own
  (resistors, diodes, LEDs) are grouped by part and packages that hold anything (SOT, QFN, TO) by package,
  and what mounts on the surface comes first in a group. A type is a shape: its sizes, pin counts and
  finishes are rows below it. A type unfolds the [built-in outlines](OUTLINES.md) that it has, each of
  which is in one row; the chip sizes are below every type of chip that has none of its own, and arrays
  are below the type of their parts. Outlines that are the same package under other names share a row with
  all their names, and a transistor that lies is in the row of the one that stands. A row is named after
  the size where the id is no common name. A type with one package opens it. The examples follow.
- **FP-VIEW-5.2** The arrows in the bar over the views, or the up and down arrow keys, open the packages
  one after the other. The settings and the pick stay.
- **FP-VIEW-5.3** The filter keeps the packages that have all of its words in their title, name,
  description, type or group, or in the usual words for the type ("tantalum"), and those are the ones
  walked through.
- **FP-VIEW-5.4** Enter in the filter opens the likeliest package for a [name](NAMES.md), or else the first
  one left in the list. Without either, the bar says why there is none.

## Known gaps

- The pins of a supplied model are not highlighted in 3D, only their pads in 2D.
- Nothing can be saved or exported from the previewer. Copy the spec's text and use `fptool`.
- glTF and OBJ models are not read.
- The theme is always dark.

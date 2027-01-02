# Exports

The main tests are in [`src/export/step.rs`](../crates/footprint-tools/src/export/step.rs),
[`src/export/wrl.rs`](../crates/footprint-tools/src/export/wrl.rs),
[`tests/package/settings.rs`](../crates/footprint-tools/tests/package/settings.rs) and
[`src/ecad.rs`](../crates/footprint-tools/src/ecad.rs).

All writers return bytes or text and cannot fail. Heights are measured from the board's surface.

| Format | Function | Holds | Units, axes |
| --- | --- | --- | --- |
| STEP AP214 | `export::step::write` | named, coloured solids | mm, Z up |
| VRML 2 | `export::wrl::write` | named, coloured shapes | 2.54 mm, Z up |
| glTF 2 binary | `export::glb::write` | named nodes, materials | m, Y up |
| STL binary | `export::stl::write` | geometry only | mm, Z up |
| SVG | `export::svg::write` | the footprint | mm, Y down |
| Board | `ecad::to_board`, `library_board` | the footprint with its model, for the KiCad and Altium writers | nm |

## 1. 3D models

- **FP-FILE-1.1** STEP: every closed shell is a `MANIFOLD_SOLID_BREP`, or a
  `BREP_WITH_VOIDS` with the shells of the hollows in it, with the name of its solid. A hollow belongs to the
  innermost piece that is around it. A frame does not enclose what lies in its opening, even if
  it is the only possible enclosing piece by its bounding box. Flat,
  cylindrical and spherical faces are exact, not faceted. The core of a tower inductor, which goes from round to
  square, is written as flat facets.
- **FP-FILE-1.2** STEP: marking ink is a surface, not a solid. Colours are on the items, with
  their transparency when it is not zero.
- **FP-FILE-1.3** STEP: `StepInfo` gives the product name, the description and the time stamp. An empty
  name becomes `package` and an empty time stamp 2000-01-01, so that output is reproducible.
  Letters outside ASCII are written with the control directives of ISO 10303-21, in the product and in
  the solids: `\X2\00E4\X0\` for one of the basic plane and `\X4\0001F600\X0\` for one above it.
  Control characters become `_`.
- **FP-FILE-1.4** VRML: one unit is 0.1 inch, as KiCad reads it. Every solid is a named shape. Curved
  ones carry normals. KiCad draws a polygon as a fan of triangles from its first corner, so a face that is not
  convex is written as triangles. Shapes and materials use distinct `DEF` names in the same file.
- **FP-FILE-1.5** glTF: one node and mesh per solid, one material per colour and plating. Leads are metallic. The
  root node turns the model to Y up.
- **FP-FILE-1.6** STL: all solids in one mesh, without names and colours.
- **FP-FILE-1.7** `export::safe_name` makes a name safe for files: `/ \ : * ? " < > |` and control
  characters become `_`, everything else stays, blanks at the ends aside.
- **FP-FILE-1.8** VRML and glTF only draw, so they leave out what no one can see: faces inside or against
  other solids, such as the ends of leads in a body, and solids inside others. A face that is partly
  inside is cut back where that takes no more triangles. Clear solids and ink hide nothing. STEP and STL
  keep every solid closed, because programs that measure or cut a part need that.
- **FP-FILE-1.9** `export::step::write` stores matching metal `pin_*` solids once in a STEP assembly.
  Each occurrence has the original pin name and a placement. Pins may differ by a translation or
  a quarter turn, half turn or three-quarter turn about Z. Shape, colour, opacity and plating must
  match. The body, markings and any unmatched pins stay together. Without repeated pins the file
  stays flat. `export::step::write_flat` always writes separate solids in model order for tools
  that need an independent solid id for each pin. Every product has an id of its own: where several
  shapes have one name, those after the first get `_2`, `_3` and so on behind it, and keep the name.
  Compare ids after replacing control characters and skip suffixes already in use.
- **FP-FILE-1.10** The colour of a plating ([FP-BODY-1.11](MODELS.md)) in STEP, and its material in VRML, has the id of the
  finish as its name, so that the 3D viewers show it as that. glTF has its metalness and roughness.

## 2. Footprint drawing

- **FP-FILE-2.1** The SVG shows copper, the mask opening (dashed), paste, holes and slots, silkscreen,
  fabrication and courtyard, pad numbers and the footprint's name, at 60 pixels per millimetre.
- **FP-FILE-2.2** A pad without a mask margin of its own is drawn with 0.05 mm.
- **FP-FILE-2.3** An exposed pad with an angled corner is drawn with its other corners rounded, as the
  libraries have it.
- **FP-FILE-2.4** Characters that XML forbids become U+FFFD in the drawing's text.

## 3. Boards and libraries

- **FP-FILE-3.1** `ecad::to_board` gives an `ecad_model::Board` with one component, `REF**`, at the
  origin. Mask or paste of another shape than the copper becomes a pad without copper.
- **FP-FILE-3.2** Unplated holes and slots become unplated pads of their size. Name, height, description and keywords are on
  the component.
- **FP-FILE-3.3** `ecad::library_board` attaches the generated model as a STEP file inside the board.
- **FP-FILE-3.4** `ecad::preview_board` and `ecad::mounted` fit a 1.6 mm thick board around the
  courtyard and the footprint geometry together. The margin extends past the pads, holes, mask
  and paste openings, strokes and visible lettering on copper, silkscreen, mask and paste on
  either face. Hidden text and fabrication labels do not enlarge the board.
- **FP-FILE-3.5** `kicad_tools::write::footprint` writes such a board as `.kicad_mod`, and
  `altium_tools::write::pcblib` several of them as one `.PcbLib`. `fptool` does both, see
  [CLI.md](CLI.md#3-libraries).
- **FP-FILE-3.6** The board shows the designator, `REF**`, where the footprint has `${REFERENCE}`, as the
  board that `kicad_tools` reads back does. The `.kicad_mod` has `${REFERENCE}`.
- **FP-FILE-3.7** For a board containing one footprint, `ecad::pads_for_pins` gives the zero-based
  indices in `Board::pads` of every copper pad matching any supplied physical pin number. It
  compares nonblank strings exactly, preserving case and leading zeroes. Each index occurs once
  in board order, including split lands and thermal vias sharing a number. Unplated holes and
  pads without copper are excluded. `ecad::mounted` preserves these indices.
- **FP-FILE-3.8** `ecad::number_pads` replaces the texts of a board by the number of each pad, in its
  middle, for a picture. The largest of several pads with one number gets it.

## 4. Two models of one part

- **FP-FILE-4.1** `Spec::for_rendering` gives the spec of the simplified model, without `inside`, and
  `Spec::for_analysis` that of the detailed one, with the `inside` of the spec or an estimated one. The
  footprint and its name are the same for both.
- **FP-FILE-4.2** `ecad::analysis_model` gives the detailed model as `<name>.analysis.step`, for
  `Component::analysis_models`, without markings and color bands. It is `None` for a package whose inside is
  not drawn, and for a passive part that is one block: the model that shows it serves for both, but for
  what is named `marking_*`, `band_*` or `*_mark` there.
- **FP-FILE-4.3** `analysis.file` names a detailed model for any package. It is read and placed as a
  [supplied model](SUPPLIED-MODELS.md), and can go beside a generated or another supplied one.
- **FP-FILE-4.4** `kicad_tools` stores it in the footprint without a 3D model entry, so that KiCad does not
  draw it, and reads both back. `SceneOptions::models` of `pcb-scene3d` chooses which to show.

## 5. Library folders

`library::kicad` (feature `kicad`) and `library::altium` (feature `altium`) give the files of a library
in memory, as paths in its folder with their contents, and [diagnostics](CONVENTIONS.md#3-generation) for
what it does not hold. They write nothing. `fptool` writes them, see [CLI.md](CLI.md#3-libraries).

- **FP-FILE-5.1** A KiCad library `X` has `X.pretty/<name>.kicad_mod` for each part, and in `X.3dshapes` a
  STEP and a VRML model for each pick, with `_min` and `_max` behind the names of those two.
- **FP-FILE-5.2** The footprints look for their models in `KicadOptions::model_dir`, which is
  `${KIPRJMOD}/X.3dshapes` when nothing else is given. `embed` also stores the nominal model inside.
- **FP-FILE-5.3** Two parts that need different files of one path, whatever its case, are an error. The
  same contents are one file. Every footprint linking to that file uses the spelling of the first
  path, including its case. An Altium library is one file that knows footprints by name. Two parts with one
  name are both in it, also when they are the same, and the second is named `<name>~1`. A note with the code
  `altium.lib.name-changed` says so.
- **FP-FILE-5.4** A supplied model takes the place of the generated ones under its own file name. An Altium
  library holds STEP models only, so another format is converted, with a diagnostic. KiCad reads STEP, IGES and
  VRML files but no STL: such a model is converted for its libraries too, with the same diagnostic
  (`footprint.library.model-converted`). Both libraries identify embedded files before deciding
  whether to convert them. Unpacking a STEP archive alone needs no conversion diagnostic. A model for
  analysis goes into the KiCad footprint and not into an Altium library, which a diagnostic says once.

## Tested with

Windows 11, 22 December 2026. The editor and board rule checks remain open.

| Tool | Version | Result |
| --- | --- | --- |
| KiCad CLI | 10.0.2 and 11.0.0-rc1 | Each plotted all 44 linked and 44 embedded footprints to SVG. On 11, linked and embedded STEP renders matched and differed from the board without a model. |
| FreeCAD | 1.0.2 | Loaded minimum, nominal and maximum STEP files for five packages. The physical solids were closed and valid. Body dimensions agreed with the JSON reports to 0.001 mm. Marking text is a surface. |
| Altium Designer | 26.3.0.6 installed | Checked the generated PcbLib with the Rust reader only. A pad and model edit preserved the other 43 footprints. An editor save is still needed. |

## Known gaps

- Mask margins that a package does not state are left to the board's design rules.
- An Altium library does not get the reference text of the fabrication layer.
- Package exports contain the footprint. The optional [symbol API](SYMBOLS.md) builds the
  schematic symbol separately.

# Changes

What a program that uses these crates has to change, and what it can use now.

## Unreleased

Errors and notes are data that a host can act on: a wrong field has its path, a note has a stable code. A generated
part fits its body, or the spec is refused. Folders of KiCad and Altium libraries come from the library, not only
from `fptool`.

### Smaller STEP files

Generated packages share the geometry of repeated pins. Each pin keeps its name on its assembly
occurrence. For a separate solid definition per pin, use `export::step::write_flat`. The STEP
files of component drawings and simulation elements still give each solid its own definition.

### Files in a PDF

`pdf::Document::files` lists the files attached to a PDF, and `file_bytes` reads one.

### IGES models

A supplied model can be an `.igs` or `.iges` file, with the feature `step`: it is made a STEP file when it is opened, so
that KiCad and Altium libraries get exact solids. `ModelFile::notes` says what was converted and what could not be read.

`supplied::to_step` gives the model and these notes, `(Model3d, Vec<Diagnostic>)`, where it gave the model alone.
`component::Supplied::notes` and `edit::Warning::ModelLeftOut` say what a model lost.

### Metal covers

`body.form` of a `bga` or a `grid_array` can be `raised_cover` or `flat_cover`: a flip chip under a metal cover. The
built-in outlines `FCBGA-…` are such packages. `Form::rows` lists the rows of the dimension table that a form reads
besides those of its family, and `Spec::form` gives the form with that of the built-in outline. `spec::Form` and
`package::BodyKind` have new variants: a `match` over them needs these too.

### Crystals with a ceramic lid

`body.form = "ceramic_lid"` makes a crystal or an oscillator black ceramic with a lid of ceramic, sealed with glass. The
built-in outlines `XTAL-5032-2`, `XTAL-6035-2` and `XTAL-8045-2` are such crystals, with two terminals. `spec::Form` has
the new variant `CeramicLid`. In KiCad's style a crystal with concave terminals is now called `Crystal_SMD_…`, as the
others are, not `Crystal_Array_Concave_…`.

### Standoffs and spacers

`Family::Standoff` (`standoff`) is a threaded standoff or a plain spacer that is soldered on, with the built-in outlines
`STANDOFF-…` and `SPACER-…`: M1.6 to M4, with a stud, hanging below the board or at a right angle. The land is a ring
and its paste is split. The thread is drawn with `inside`, so in the model for analysis. A `match` over these needs new
variants: `LandShape::Ring`, `package::Shape::Bored`, `package::Shape::Joined` and `solid::CurveShape::Thread`. A component joins the lands
that one lead has under one number, where it refused them.

These parts have the finish `matte-tin` of the material library, in `solid::Solid::plating` and
`component::NamedMesh::plating`, new fields that a program giving every field needs, as is `model::Palette::plating`.
`component::Look::of` and the exports follow it.

### Feedthrough capacitors

`Family::ChipFeedthrough` (`chip_feedthrough`) is a chip capacitor with a terminal at each end and one on each long
side, with the built-in outlines `FEEDTHROUGH-…`. Its pads are 1 to 4; `pins.rename` gives both sides one number for a
symbol with three pins. A `match` over the families needs the new variant.

### Balls

Balls have half as many sides: 8 on a generated package and 16 on a component of a ball grid drawing. Volumes and
STEP files are exact as before; the area that `elements::wettable` gives for a ball is up to 15 % small.

### Faces in one place

No two solids of another colour show a face in the same place any more, where they flickered: recesses of convex
arrays, chip LEDs, bodies that lie on the board with metal under them, and others. Such a side or underside moved by
0.005 mm. The plastic of a `metal_back` lines the screw hole, 0.2 mm thick. Lands and names are the same; the flat of a round lamp with a flange is 0.01 mm further out, on the silkscreen too.

### Errors

| Before | Now |
| --- | --- |
| `Error::Invalid(message)` for one wrong field | `Error::Field { at, message }`; `Error::at()` gives the path of any error that has one. `Invalid` is for a spec as a whole. The sentences are the same |
| `Error::Invalid` without a family and an outline | `Error::NoFamily` |
| `Error` from `supplied::{fit, fit_board, place, place_on_board, triangles, to_step}`, `ModelFile` and `parts::of_supplied` | `supplied::ModelError`, with a `reason`. `Error::Model` holds it, so `?` still works |
| `Error` from `edit::apply` and `apply_with_warnings` | `edit::EditError`, with the reason and the entry of the edit. Its sentence no longer starts with `invalid spec:` |
| `String` from `drawing::{draft, draft_at, read}` | `drawing::DraftError`; `to_string()` gives the sentence |
| `PdfError` | Has `Damaged { page }` and `FileTooLarge { name }`, for an attached file over `pdf::MAX_FILE_BYTES` |

`Error`, `ModelReason`, `EditReason`, `PdfError` and `explicit::Mounting` are `#[non_exhaustive]`: a `match` needs a
`_` arm.

### Notes

These were sentences (`Vec<String>`) and are data now.

| Where | Now |
| --- | --- |
| `Generated::notes`, `table::Extracted::notes`, and the notes of `drawing::draft` and `table::draft_spec` | `ecad_model::Diagnostic`. `message` has the sentence, the codes are in the module `codes` |
| `lookup::Candidate::notes` | `lookup::Note`; `to_string()` gives the sentence |
| The warnings of `edit::apply_with_warnings` | `edit::Warning`; `to_string()` gives the sentence |
| `part::GENERATOR_NOTE`, `part::MODEL_FIT` | The code of each note; `codes::MODEL_FIT` |

### Specs and footprints

| Before | Now |
| --- | --- |
| `part::draw(symbol, footprint, files)` | `part::draw(symbol, footprint, files, &Settings::default())` |
| `part::Files { model }` | Has `analysis` too: end the literal with `..Files::default()` |
| `Drawn::model_parts(file) -> Vec<Part>` | `Result<Vec<Part>, Error>`: a STEP file that does not read is an error, not an empty list |
| A `Settings` literal with every field | Has `silk_width`, `fab_width`, `courtyard_width`, `text_height`, `least_gap`, `exposed_clearance` and `drill_step`: end it with `..Settings::default()` |
| `jedec::all() -> Vec<Outline>` | `jedec::outlines() -> &'static [Outline]` |
| `jedec::find(id) -> Option<Outline>` | `Option<&'static Outline>` |
| `family::{bga_row_name, bga_row_index}` | `spec::{bga_row_name, bga_row_index}` |
| `LandPair::keep_heels_from(half)` | `keep_heels_from(half, clearance)`, with `LandPair::EXPOSED_CLEARANCE` as before |
| The modules `family` and `pinmap`; `footprint::{build, DrawOptions, SilkOutline, Pin1Silk}` | Private: use `generate_with` |
| `explicit::Mounting` of a part with surface lands and holes | `Mounting::Mixed` |
| `Table::value_or(symbol, pick, default)` | Gone: `table.get(symbol).map_or(default, \|row\| row.pick(pick))` |

Results that differ without a compiler error:

- A row or grid of contacts that is longer than its side of the body is refused. So are a prefix that chooses the
  leads and is not known, or is in small letters, a pad no larger than its hole, and terminals that meet.
- A resistor without a `resistance` is blank. It had the code of 10k. `part::draw` takes the value of the symbol.
- `export::safe_name` keeps blanks, brackets and letters of every language, so files and footprints of such names have
  other names than before.
- Names in KiCad style have the class of tantalum capacitors, fuses, varistors, thermistors and beads.
- A draft from a datasheet has no markings and no values.
- A package without room for the usual die is made without one, with a note. It was an error.
- `footprint.paste_margin` changes the paste of a `bga` too. It had no effect there, without a note. The paste of a
  BGA without it is as before. One that leaves no paste on the lands is an error, as for the other families.
- A staggered BGA (`BGAS`), or a `grid_array` with the prefix `BGA`, has the body of a full one: a substrate of at most
  0.36 mm, where it had 0.6 mm, and from 18.5 mm up a ledge around the mold cap. The bodies of `LGA`, `CGA` and `PGA` are as before.
- Rows of a table in inches or mils that is read from a PDF are rounded to a nanometre, as those of a spec: 175 mil is
  4.445 and not 4.444999999999999.
- Names in STEP files keep their letters outside ASCII, which became `_`. They are written with the escapes of
  ISO 10303-21, as `Geh\X2\00E4\X0\use`.
- A solid that is cut or joined can have a hole on the other side of an edge that a corner of the hole is exactly on.
- `spec::schema()` has every `body.form`, `ceramic_lid` too, and refuses a mounting hole of diameter 0, as the spec
  itself does. `edit::schema()` says that a color can be a name.
- Descriptions of chips from `lookup` name the kind of part, as `Chip capacitor 0402 (1005 metric)`.

### Component models, reels and edits

| Before | Now |
| --- | --- |
| `component::Pinout::mounting` | `Pinout::through`, the ids of the contacts that go through the board. Empty for surface mount |
| `component::Reading`, `Dimension::readings: [Reading; 3]` | `[Coord; 3]` |
| The fields `Dimension::feature` and `datum` | Methods that give an `Option` |
| `View::scene_model(\|mesh\| roughness)` | `scene_model(component::Look::of)`, or a closure that gives a `Look` |
| `component::mark(geometry, glyphs, finish)`, `mark_text` | The pitch goes before the finish: `None` lets the text shrink to fit. `Marking::pitch` is an `Option` |
| A `NamedMesh` literal | Has `material` |
| `component::MAX_STEP_SOLIDS` | `component::MAX_SOLIDS` |
| `carrier::Presentation::{Known, Unknown, Conflicting}` | `Presentation { up, rotation }` |
| A `carrier::Package` literal | Has `polarized`: `true` is as before |
| Literals of `edit::ModelEdit`, `ModelDescription` and `FootprintDescription` | Have `index` and `scale`; `scale`, `hidden` and `opacity`; `analysis_models` |
| A turn or another setting in `edit::changes` | Says from where to where; mask, paste, layers and nets are "other settings" |

`component::from_generated` no longer looks for other turns that fit, which took about half of its time:
`Diagnostics::alternatives` of such a part is empty. A part `from_ecad` has its list as before. A footprint with one
surface land that nothing stands on gives a component with that contact in `Diagnostics::unmatched`; it was a panic.

### PDF

`Document::render` takes `longest_side` as that of the whole page, up to 65,536 pixels, so a region can be drawn
sharper. The picture itself has at most 4096 a side. `Document::with_limits` sets what a file may cost.

### New

- `package::Land::new`: a plain land, to end a literal with `..Land::new(number, center, size, shape)`.
- `solid::hex`: a colour as `#rrggbb`.
- `kinds`: the kinds of packages with an id, a name and a group, for a form. `Family::{label, prefixes, part}`.
- `spec::schema()`: the JSON Schema of a spec.
- `library::{kicad, altium}` (features `kicad` and `altium`): every file of a library folder with its path.
- `jedec::catalog`: the outlines by group and type.
- The feature `serde`: generated parts, land recommendations, component models and reels as data.
- `Generated::{body_origin, model_about_body}`, `Model::moved` and `Solid::moved`: one origin for a component, its STEP
  file and its lands.
- `part::Files::analysis` and `Drawn::analysis`: a detailed model beside the one that is shown.
- `component::{of_model, text, print, Look}`, `Pinout::of_board` and `View::{restyled, pick_in, by_finish}`;
  `ModelFile::{view, view_on_board}`.
- `supplied::{fits, fits_board}`: all ways that a model fits.
- `edit::diff`: the differences of two footprints as data.
- `Solid::joined`: one solid of several that overlap or touch.
- `elements::Kind::{ALL, name}`.

### Corrections

- The lands of `TO-276-…` and `MO-364-…`, and of the second row of `MO-247-…` and `MO-257-…`, follow a changed `D` or `E` as their
  metal does. A body that is too small for them is an error at that row.
- `pdf::Document::file_bytes` refuses a file whose LZW, run length, hexadecimal or base 85 data is cut off, also behind another
  filter. Files in a text form over Flate of more than 65 kB are read, which were refused as too large.
- `lookup::find` reads `C0402C`, `R0603F` and other chip sizes with the letter of a series, and `RC0603` and `CC0603`.
- A row of `dims` that the note calls not used changes nothing. Some changed the lands, the body or the 3D model: `D` of a
  box capacitor, `b` of a chip LED, `A2` and `E1` of a chip array and others. `Family::rows` lists more rows that are read:
  those of a heat slug with narrow ends for quad flat packs, `F1` `j` `k` of a can with two pins, `D1` `D3` `E3` of `LEDM`, `L1` of `SOL`, `e1`
  of round radial parts, and the exposed pad and slug of a gull wing with two leads.
- `pins.numbers` and the `number` of a merged pin hold on the outlines `MO-247-…`, which named the pads `A1`, `A2` all the same.
- Every row that a package reads is checked for its order and its least value, `h` and `h1` of an `LCC` and the rows of
  standoffs too. `L2` of an axial or a radial part cannot be 0.
- `paste_coverage`, `body.parting`, `footprint.ipc.fabrication`, `placement` and `ball_land_ratio`, the measures of `footprint.drawn` and the value
  `tolerance`, are errors outside their range. They were replaced by another number without a note. A blank `tolerance` is the default.
- `spec::schema()` names every row that a family reads, and takes tables in mil over 1000.
- The default draft of a body with folded leads is at most 10 % of its shorter side, so that a high one has a top. Errors
  about it no longer name `body.draft` when the spec has none, and a land without room beside the exposed pad names `D2` or `E2`.
- Fused pins are one lead in every form: castellated terminals are joined and keep their half holes, and J-leads no longer
  run into the next pin. Leads that cannot be one get the note `codes::LEADS_APART`.
- `pins.overrides.<id>.lead_width` changes the land and the lead alike in every family with leads in rows. Elsewhere, and for a
  `land_width` without a row, it gets the note `codes::UNUSED_KEY`.
- A key of `pins` that names a position without a pad, or the number of another pad, gets the note `codes::NO_POSITION` or
  `codes::OTHER_NUMBER`.
- Thermal vias outside of the exposed pad get the note `codes::VIA_OUTSIDE`, and the note on narrowed lands tells the gap there is.
- A `size` that a ring land cannot have is an error at `pins.overrides.<id>.size`, before any file is written.
- The lands of a standoff or a spacer at a right angle are the same at every pick. The default hole for a peg, and the check of
  a given one, go by the largest peg.
- Molded parts whose terminals end about flush with the body keep them in STEP files.
- Shielded inductors of any size are one piece within their outline. A core (`D1`) without room for its shield is drawn smaller, with
  the note `codes::BODY_HELD`. A very narrow one no longer stops the generator.
- A table whose nominal terminals touch each other, or lie outside the body of a `dfn`, is refused with the row that is
  too large. Before, the lands were made narrower than the leads. The can of a capacitor may not be wider than its base.
- The lands of three-terminal `dfn` parts cover their terminals: a land is only shortened for one that it faces.
  `MO-340`, `MO-343` and some `MO-236` outlines have other lands.
- `footprint.ipc.fabrication` and `placement` also enlarge the lands of J-leads, `dfn`, `LGA` and the tab of a power
  package. Families without fillets get a note. `Ipc::pair_within` and `Ipc::around` take a `Dim` for it.
- Lead lands that are shortened beside the land of a tab or a plate get the note `footprint.lands.shortened`.
- Leads, exposed pads and tabs reach a body that stands higher than they are thick. Flat resistor arrays are as high as
  `A`, the plating of a concave array is in its holes also with `b1`, and a cut flat lead leaves its stub.
- Thick J-leads and folded leads, thin chips and cut corners beside a wide opening make closed solids. The leads of a
  `CQFP` leave it where both slabs of ceramic stay whole, with the note `footprint.spec.lead-exit`.
- A metal can (`round_can`, `TO`) with `pins` 2 or 3 has its pins on the places of four, so three are 90 degrees apart and
  the tab is beside pin 1, as in the built-in outlines. They were spread over the whole circle and did not fit a TO-18.
  A spec with `pins = 4` and one `missing` is as before.
- A bridge rectifier (`round_can`, `BR`) needs its side `E` or its diameter `D`, not both. Its `e` is the diameter of the
  pin circle, as it always was: the documentation called it the side of the square.
- Errors in place of parts that cannot be: a can wider than its flange or with pins beside it, a `DIPS` or `OSC` narrower
  than its rows, a dipped resistor array shorter than its row, and a right-angle header whose lowest row is in the board.
- The slots of a pin socket are along the wide side of its contacts.
- Leads of axial parts and jumpers end as far below the board as `L2` or `L` says. They were 0.2 mm shorter.
- The shoulders of slanted DIP leads end level on the board, and round `ZIP` pins with a low standoff have bends that fit.
- With `inside`: no lead touches metal of another pin in a TO-3P, a crystal with three leads or a can with little room, the
  die of a DIP as wide as its rows is in its body, flat leads under a higher body go on in it, and the tab of a can is
  one solid with its flange. A lead is always one solid.
- `elements`: the shoulder of a DIP lead is out of reach of solder without an `inside` too, and a lead with the number of
  another lead or of the exposed pad has its own kind and surfaces.
- `edit::apply` treats a pad that an Altium library holds as several items (a small pad, copper areas, mask and paste
  regions) as one: all of it moves, turns, is copied and goes. An edit that cannot be followed is refused.
- An opening follows the pad on its own face, one with the number of its pad is no contact any more, and the largest
  pad of a number is the one with the most copper.
- A model of another format than STEP that gets colours in a footprint is a STEP model there.
- `edit::changes` and `edit::diff` tell of copper areas, tracks, vias, holes, texts and other settings too:
  `Change::Items` and `Change::Settings`.
- The pin 1 mark of a part with its leads beside the body, such as a SIP, is on one side for every pick.
- A free-form pad with a hole and a mask opening of its own opens only that, on both faces.
- The plus sign of an electrolytic capacitor keeps clear of lands and holes; without a place it is left out, with the note
  `footprint.silkscreen.polarity-left-out`.
- A silkscreen pen wider than the body is no panic, and a courtyard is rounded outward also where the part lies on one side
  of the origin.
- `explicit::from_generated` refuses paste that is larger than its land; it was made as large as the land.
- A supplied model whose file has Y or X up stands on its lands, where a standoff, a chip or a tower inductor could be laid on
  its side.
- A supplied through-hole model keeps the standoff that it has in its file, and a surface model the X and Y of its file when its
  contacts are on the lands there.
- The refusal of a supplied model names the rotation that was given.
- `parts` gives a land to the lead that stands on it, not to a low body or the lead beside it.
- A supplied model in a `.zip`, or with an extension that tells nothing, is known by its contents and gets the
  extension of its format, also in the previewer. `.vrml` becomes `.wrl`.
- KiCad libraries have a supplied STL model as STEP, with the note `footprint.library.model-converted`. The feature `kicad`
  turns on `models`, and `library::Error::Model` is there with either library feature.
- The `.wrl` files have no concave polygons, which KiCad drew with webs between the bends of leads.
- In STEP files every product has an id of its own, and a hollow belongs to the piece that is around it.
- `lookup::find` gives the outline of exactly that id or name: `STANDOFF-M3-15` is not 1.5 mm high and `TO-5-2` is no
  `TO-52`.
- It gives the tab the number of a name with `TabPin2`, and a note lists words with a number that were not read.
- `LQFP-128_20x14mm_P0.5mm` and other names with the long side first are turned to the built-in outline.
  `Note::SidesGuessed` is there for every guess of how contacts share four sides.
- `SOIC-16W` gives the wide body first. `HTSSOP-16` and the like give the outlines with an exposed pad first, and
  `Note::PadLeftOut` says which have none.
- Leads of a body that is not built in reach as far as those of a built-in one of its width: a wide SOIC is 10.3 mm across.
- `SOT-426` is an outline of its own, with the middle lead cut off and the tab as 3. It was a name of `TO-263-5`.
- Names such as `SOT-23-5L`, `SOIC-16N` and `Package_SO:SOIC-8_3.9x4.9mm_P1.27mm` are read.
- Dimension tables: numbers of notes no longer replace a size, and inches in brackets are not read as millimetres.
  Ranges such as `4.80-5.00`, limits such as `+0.10 -0.05` and rows such as `D/E` are read. Rows that do not read or
  make no sense are named in a note, and an unnamed unit always is.
- A table with columns for several variants of a package says so (`codes::TABLE_VARIANTS`), and the first is read.
- Words of a PDF: a lowered index belongs to its symbol, as in `D2`, and a raised footnote mark is no digit of a number.
- A datasheet with several package drawings gives the first that reads, and names the others
  (`codes::DRAWING_ELSEWHERE`). Tables and drawings that would take minutes are refused or read in seconds.
- `drawing::draft_at` reads a page also when one behind it is unreadable (`codes::PAGE_UNREAD`).
- `pdf::Document::file_bytes` gives `BadFile` for a file that is cut off or packed in an unknown way.
- `datasheet::same_revision` knows `REV0` and `RevB`.
- `fptool` refuses an empty `--model`, and a `--lib` that is empty or names a folder. `extract --out` makes the folder.
- Unusual but possible sizes of parts with leads through the board make closed solids within the courtyard: a low standoff,
  thick wires, short leads, a hole at the end of the plastic of a TO-220, a low lamp and a short socket. What no part can have is
  refused by its row: an axial body thinner than its leads, a socket shorter than its contacts, a TO-3 wider than long, a `tab` with
  a span (`E`) under that of its body, and metal in the top larger than the body.
- The paste of a ring land that `pins.overrides.<id>.size` makes smaller stays on its copper.

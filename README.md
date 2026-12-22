# footprint-tools-rust

Generates PCB footprints and 3D package models from dimension tables: JEDEC and EIA outlines
built in, or a datasheet's own table. Every dimension has a minimum, nominal and maximum, and
every model is exported for each pick, so one spec yields the least-material, nominal and
most-material models over one IPC-7352 footprint at the density level
you choose.

- `crates/footprint-tools` (`footprint-tools`): the library (spec format, families, pin map, IPC land math, solids,
  markings, STEP/VRML/GLB/STL/SVG export).
- `crates/footprint-cli` (binary `fptool`): the command line.
- `crates/footprint-viewer` (binary `fpview`, and a web build): the previewer, the footprint in
  2D and the 3D model side by side, using the PCB viewer's GPU canvas and 3D view. Pick a spec,
  min/nom/max, edit markings or the spec itself, or drop a spec, a datasheet PDF or
  a supplied 3D model on it.
  `scripts/build-web.sh` builds the web version into `dist/web`.
  On Windows, `scripts\demo-web.cmd` (double-click it, or run it from any folder) builds the
  web version, serves it on http://localhost:8000 and opens the browser; it needs Rust and
  Python on the PATH and the sibling checkouts below.

```sh
fptool list
fptool extract datasheet.pdf --out draft.toml       # table or scale drawing -> draft spec
fptool generate a.toml b.toml --jedec SOT-23 --kicad lib --altium lib
fptool generate examples/specs/qfn-odd.toml --out out --set date_code=2451
fptool generate --jedec MS-012-AA --pick nom --format step,wrl
fptool generate --jedec 0805 --set resistance=4.7k --set tolerance=1
fptool generate --jedec MS-012-AA --kicad lib --naming kicad --pads square
fptool generate header.toml --model header.step --kicad lib --altium lib
```

`extract` reads a table with a MIN/NOM/MAX header, or a drawing in Texas Instruments' style that
prints its dimensions in place: a package outline, example board layout and example stencil to
scale, for packages whose terminals show in the bottom view (QFN, SON and the like). It lists what
to check in the draft; scanned pages cannot be read.

House style settings apply to every spec (`Settings` in the library, a panel in the previewer):

| Option | Values | Default |
| --- | --- | --- |
| `--density` (IPC-7352 density level) | `A` (most material), `B` (nominal), `C` (least), `all` | `B` |
| `--heels` (inner edges of calculated pads) | `goals`, `equation` | `goals` |
| `--naming` | `ipc`, `kicad` | `ipc` |
| `--pads` | `rounded`, `square` | `rounded` |
| `--exposed-pads` | `rounded`, `square` | `rounded` |
| `--paste` (solder paste openings) | `rounded`, `square` | `rounded` |
| `--exposed-pin1-corner` (angled corner on the exposed pad) | `yes`, `no` | `no` |
| `--silk-pin1-corner` (angled corner on the silkscreen outline) | `yes`, `no` | `yes` |
| `--markings` (direction on two-row packages) | `along`, `across` | `along` |
| `--vias` (in exposed pads) | `package` (those in the spec), `always`, `never` | `package` |
| `--via-drill`, `--via-diameter` | millimetres | the spec's |

Calculated lands follow IPC-7352 (equations 3-5 to 3-7 and tables 3-1 to 3-15, see
[docs/ipc-7352.md](docs/ipc-7352.md)), with one choice: `--heels goals` starts the gap between
lands from the least span between heels, so that the heel goal is met on every part, and
`--heels equation` from the greatest, exactly as equation 3-6 has it, for shorter lands; the density level sets their solder fillets and the
courtyard. An exposed pad gets solder paste on its whole land, for the assembler to divide and
reduce, unless the spec gives paste windows or a coverage. Lands a drawing gives (`pins.extra`, or `footprint.drawn` for a family's rows) are used as drawn at every level.

A spec's own `name`, pad `shape` or `body.marking_direction` (it differs between
manufacturers) wins over the settings.

Chip resistors of 0603 and larger carry their resistance code: four characters at 1 % and
tighter (EIA-96 on 0603), three above. Set `resistance` (default `10k`, empty for a blank part)
and `tolerance` (default `1`). Two-terminal resistors, inductors, fuses and non-polarized
capacitors get no polarity marks; `polarized = true` or `false` in a spec overrides that.

## Supplied 3D models

A manufacturer's own model (STEP, VRML or STL) can take the place of the generated one: give it as
`--model`, name it in the spec, or drop it on the previewer. It is turned and moved so that its
pins and pegs stand in the footprint's holes, or its contacts on the lands of a surface part, and
its seating plane is on the board. The file itself goes into the libraries
unchanged, or with the colors the spec gives its parts. A model that
does not fit is refused, and one that fits more than one way around is reported, so that pin 1 can
be checked.

```toml
[model]
file = "header.step"        # relative to the spec
rotation = [0.0, 0.0, 90.0] # both optional: found when left out
offset = [0.0, 0.0, 1.5]

[footprint]
holes = [{ at = [6.0, 2.0], diameter = 1.02 }] # unplated, for pegs and screws
```

Pegs need their holes in the footprint, or the part is taken to stand on them. In the library,
`supplied::fit` works on plain triangles; `supplied::place` reads VRML and STL files with the
`models` feature, and STEP files with `step`. [`molex-43045-0612.toml`](examples/specs/molex-43045-0612.toml) is a header to try it with.

Many manufacturers export a part as one gray solid. `fptool parts <spec> --model header.step` (in
the library, `parts::of_supplied` and `parts::of_model`) lists what the model is made of: solids,
and the pins, pegs and posts that stand on them, each with its place on the footprint and the pads
it belongs to. A spec colors them by id, and the colors go into the STEP file in the libraries as
well. A key ending in `*` is for every id that starts that way, and the longest key wins:

```toml
[model]
file = "header.step"
colors = { "1*" = "#2c2c30", "1.4" = "#c4c6ca", "1.5" = "#c4c6ca" }
```

Without a `file`, the ids are the solids of the generated model: `body`, `pin_1`, `pin_*`.

## Boards from an explicit recommendation

`footprint_tools::explicit` builds a board from a land pattern the caller already has, in integer
nanometres: contacts, lands, mask, stencil windows, drills, holes, keep-outs, minima and placement
go in, and exactly those come out as an `ecad_model::Board`, or an error that names the rule and
the feature. It never calculates, rounds or styles a land; the settings above do not apply.

```rust
let board = explicit::build(&spec, Population::Populated)?;
let unfitted = explicit::build(&spec, Population::DoNotPopulate)?; // same copper, no paste
explicit::verify(&spec, &board, Population::Populated)?; // rebuilds and compares
```

`pickup_to_board` and `model_to_board` map the pickup centroid and 3D model points through the
placement. The module needs no default feature and runs on `wasm32-unknown-unknown`. See
[`examples/explicit_qfn.rs`](crates/footprint-tools/examples/explicit_qfn.rs); the profile's
limits are the constants of `explicit::limits`.

## Features of the library

None is on by default: specs, footprints, generated models and their exports need none.

| Feature | Adds |
| --- | --- |
| `pdf` | `pdf`: reading a datasheet's pages, for `drawing::draft` and `table::extract` |
| `models` | `supplied::place` and `ModelFile`: supplied VRML and STL models |
| `step` | `models`, and STEP files with `parts::of_supplied` and colors for their parts |

`fptool` and the previewer have them all.

## Component models from drawings or ECAD libraries

`footprint_tools::component` makes the 3D side of the same thing: exact solids from a drawing
whose every contact and dimension is given, or an existing ECAD model placed over those contacts.
Both come out in the package frame (body centre on the seating plane, Z up) with each part named
and tied to its contact, and draw through the same call.

```rust
let package = component::build(&drawing, &Selection::Pick(Pick::Nom))?; // blocks and balls, in nm
component::validate(&drawing, &selection, &package)?; // geometry from anywhere, against the drawing
let areas = component::measure(&package.solids)?; // volume, shared and exposed area of every face

let placed = component::from_ecad(&models, &pinout, &placement)?; // and how well it fits
placed.check(true)?; // pin 1 matters: refuses a part that fits more than one way around

let step = component::step(&package)?; // AP214, one named solid each, balls as true spheres
let marking = component::mark(&package, &glyphs, ink)?; // 5 × 7 characters and a pin 1 dot
let view = component::meshes(&package.into(), &Appearance::default(), Visibility::default())?;
let glb = component::glb(&view.with(&marking), "name");
```

It needs no feature and runs on `wasm32-unknown-unknown`; reading model files takes `models` (VRML,
STL) or `step`. See [`examples/component_drawing.rs`](crates/footprint-tools/examples/component_drawing.rs)
and [`examples/component_ecad.rs`](crates/footprint-tools/examples/component_ecad.rs).

`footprint_tools::carrier::build_reel` seats such a component, from either source, in the first
pockets of its tape and draws the tape running off the reel. The caller gives the dimensions of
the reel and the tape, how the part lies in it and how large it can be; a part that does not fit
or whose orientation is not known is refused. See
[`examples/component_reel.rs`](crates/footprint-tools/examples/component_reel.rs).

The ecosystem crates are used from sibling checkouts: `pcb-viewer-rust` (`ecad-model`,
`ecad-draw`, `ecad-egui`, `pcb-scene3d`), `kicad-tools-rust` and `altium-tools-rust` (the
`.kicad_mod` and `.PcbLib` writers) and `rusty-components`.

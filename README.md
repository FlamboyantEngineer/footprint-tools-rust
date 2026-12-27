# footprint-tools-rust

[![CI](https://github.com/FlamboyantEngineer/footprint-tools-rust/actions/workflows/ci.yml/badge.svg)](https://github.com/FlamboyantEngineer/footprint-tools-rust/actions/workflows/ci.yml)

Generates PCB footprints and 3D package models from the dimension table of a datasheet. Name a
built-in JEDEC or EIA outline, or give the table with its minimum, nominal and maximum values. One
short spec gives an IPC-7352 footprint at the density level you choose, and a 3D model of the
smallest, nominal and largest part, for KiCad, Altium and mechanical CAD. There is a Rust library,
a command line tool (`fptool`) and a previewer (`fpview`, also for the web).

![Eight generated packages in 3D on their footprints: SOIC-8, LQFP-48, QFN-32, BGA, SOT-223, a 1206 resistor, an 0603 capacitor and a DPAK](docs/images/packages.webp)

| The land pattern of a QFN with left out and joined pins |
| --- |
| ![Land pattern with copper, paste windows, mask openings, vias, silkscreen, fabrication and courtyard, and a legend of the layers](docs/images/land-pattern.webp) |

| One SOIC-8 at the three IPC-7352 density levels |
| --- |
| ![The same SOIC-8 footprint three times: the lands and the courtyard get smaller from level A to level C](docs/images/density.webp) |

| The previewer |
| --- |
| ![The previewer: settings, markings and dimension table on the left, the footprint in 2D in the middle, the package in 3D on the right](docs/images/previewer.webp) |

## What it supports

| | Supported | Not supported |
| --- | --- | --- |
| Packages, surface mount | Chips, arrays, MELF, molded and tantalum parts, aluminium cans, crystals; SOIC, SOP, SOT, SOJ, QFP, PLCC, LCC, QFN, DFN; DPAK and other tabs; BGA, CGA, LGA | Connectors, other than as custom pads |
| Packages, through-hole | Axial and radial parts, DIP, SIP, ZIP, TO-92, TO-220 and the like, metal cans, PGA, pin headers and sockets, lamps, test points | Connectors other than pin headers and sockets |
| Built-in outlines | [2,102 JEDEC, JEITA, EIA and other outlines](specs/OUTLINES.md) | |
| Package names | [IPC names, common names and chip sizes](specs/NAMES.md), as a spec with every dimension to edit | |
| Footprint pins | Missing, joined, renamed and resized pins, free-form and mask-defined pads, exposed pads with paste windows and vias | |
| [Schematic symbols](specs/SYMBOLS.md) | Rust library with `symbols`. Named electrical pins, automatic layout or custom graphics and pin positions | Symbol commands in `fptool` or a symbol editor in `fpview` |
| Lands | IPC-7352 levels A, B and C, kept clear of the exposed pad, or the datasheet's own | Clearance checks between lands you place yourself |
| 3D | Leads, balls, body, pin 1 mark, text markings, resistance codes; or a supplied STEP, VRML or STL model | Logos; glTF or OBJ as input |
| Component models | [Exact solids from a dimensioned drawing, or ECAD models placed over their contacts](specs/COMPONENT.md), in one frame | Rounded bends in drawings |
| Library footprints | [Changes to the name, description, pads and 3D model](specs/EDIT.md), for KiCad and Altium | Changes to artwork, mask and paste |
| Datasheets | Dimension tables in PDF or text, and scale drawings of packages with captions, as a draft to check | Scanned pages |
| Output | KiCad and Altium libraries, STEP, VRML, glTF, STL, SVG, JSON | |

## Install

Use Rust 1.95 or later. Clone the repository and its five dependencies side by side.

```sh
for repo in footprint-tools-rust pcb-viewer-rust rusty-components kicad-tools-rust altium-tools-rust schematic-tools-rust; do
  git clone https://github.com/FlamboyantEngineer/$repo
done
cd footprint-tools-rust
python ../pcb-dev.py --help
python ../pcb-dev.py footprint build --release -p fptool -p footprint-viewer
```

For a standalone checkout without the launcher, use
`python scripts/clean-build.py build --locked --release -p fptool -p footprint-viewer`.
With the parent launcher, run the tool with `python ../pcb-dev.py footprint run --release -p fptool -- list`.
For a system installation, install the built binary on your PATH. The examples below
assume `fptool` is on PATH.

As a library:

```toml
[dependencies]
footprint-tools = { path = "../footprint-tools-rust/crates/footprint-tools" }
```

The crates are not on crates.io. Pin the commits of all six repositories in your CI, and read the
[changes](CHANGELOG.md) before you take newer ones.

Only `toml` is on by default. Package specs, footprints, generated models and their exports need no
feature; without `toml`, specs are read as JSON alone.

| Feature | Adds | Other crates built |
| --- | --- | --- |
| none | | 23 |
| `toml` (default) | Specs as TOML text | 28 |
| `pdf` | Reading the pages of a datasheet PDF | 74 |
| `models` | Supplied VRML and STL models | 31 |
| `step` | `models`, and supplied STEP models with colours for their parts | 109 |
| `serde` | Results as data for a host in another language, and stored [recommendations](specs/EXPLICIT.md) | Default set |
| `kicad` | [`library::kicad`](specs/EXPORTS.md#5-library-folders): the files of a KiCad library | 31 |
| `altium` | `models`, and `library::altium`: the files of an Altium library | 32 |
| `symbols` | [Schematic symbols](specs/SYMBOLS.md) from electrical pins and optional drawings, and `part::draw` for a symbol with its footprint | Default set |

## Command line

```sh
fptool list                                                        # the built-in outlines
fptool kinds                                                       # the kinds of packages, and the dimensions each needs
fptool find QFN50P500X500X90-33N --out qfn.toml                     # a spec from a package name
fptool generate --jedec MS-012-AA --out out                        # every format, min, nom and max
fptool generate examples/specs/qfn-odd.toml --set date_code=2451 --out out
fptool generate a.toml b.toml --jedec SOT-23 --kicad lib --altium lib   # libraries
fptool generate --jedec 0805 --set resistance=4.7k --density all --naming kicad
fptool extract datasheet.pdf --out draft.toml                      # a draft spec, to be checked
```

`--density`, `--heels`, `--naming`, `--pads`, `--vias` and others set the house style for every
footprint. [specs/CLI.md](specs/CLI.md) lists all options, defaults and files.

## Write a spec

A spec is TOML or JSON. It starts from an outline or a family, and gives the datasheet's rows and
what differs:

```toml
jedec = "QFN-32-5x5-0.5"

[dims]                          # the datasheet's symbols, in millimetres
A = [0.80, 0.85, 0.90]          # minimum, nominal, maximum
b = "0.20 0.25 0.30"            # or as it is printed
D2 = [3.35, 3.45, 3.55]
E2 = [3.35, 3.45, 3.55]

[pins]
missing = ["8", "9"]
merge = [{ pins = ["15", "16"], leads = "fused" }]

[pins.exposed]
paste_grid = [3, 3]
vias = { drill = 0.3, diameter = 0.6, pitch = 1.1 }

[values]
part = "ACME42"

[[markings]]
name = "part"
text = "{part}"
```

[`spec.md`](crates/footprint-tools/src/spec.md) is the short guide, for people and for language
models. [specs/SPEC-FORMAT.md](specs/SPEC-FORMAT.md) is the full reference, and
[`examples/specs`](examples/specs) has complete specs.

## Library

Generate a footprint and its 3D model, and write them:

```rust
use std::collections::BTreeMap;
use footprint_tools::{Pick, Spec, ecad, export, generate};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let spec = Spec::from_toml("jedec = 'MS-012-AA'\ndims = { A = '1.75 MAX' }")?;
    for pick in Pick::ALL {
        let made = generate(&spec, pick, &BTreeMap::new())?;
        let step: String = export::step::write(&made.model, &export::step::StepInfo::default());
        let glb: Vec<u8> = export::glb::write(&made.model, &made.footprint.name);
        // For the writers of kicad-tools-rust and altium-tools-rust:
        let board = ecad::library_board(&made);
    }
    Ok(())
}
```

To highlight a pin in a footprint preview, pass its physical pad numbers to
`ecad::pads_for_pins(&board, pin.pad_numbers())`. The returned indices into `board.pads`
include split lands and thermal vias and stay the same after `ecad::mounted`.

In 3D, `component::drawn` gives the generated model with one mesh for each piece of each pin.
`View::finishes` colours them by a `PinStyles`, for example `Style::tint(colour, 0.85)` for the
selected pins and `Style::faded(0.2)` for the body, without making the model again, and
`View::pick` says which pin is under the pointer. See
[specs/COMPONENT.md](specs/COMPONENT.md#8-styles-of-pins).

`[inside]` in a spec adds an estimated lead frame and a die to a package:

```toml
jedec = "QFN-32-5x5-0.5"

[inside]
die = [2.4, 2.4]        # optional, mm; centered unless die_at says otherwise
```

The die is carved out of the body. So is the lead frame, whose leads are one solid each with what
continues them inside; `leadframe = false` leaves the frame out. A chip resistor gets its resistive
element, a tantalum capacitor its pellet, a socket for a pin header the forks that hold the pins
(`contact = "simplified"` draws them with the fewest faces), and any other passive part is one block.

For simulation, `elements::of` takes the generated package apart: the encapsulant, the die, the frame
and every lead are closed solids that say what they are and which pin they belong to, each with a
watertight surface or as a solid of its own in a STEP file. `elements::volumes`
gives their volumes, and `elements::wettable` the metal of each pin that solder can wet.
`component::wettable` colours those surfaces for a 3D preview, which is used like that of
`component::drawn`; `SurfaceClass` has the names and colours for a legend. See
[specs/ELEMENTS.md](specs/ELEMENTS.md).

A library footprint can carry both: a simplified model that KiCad shows, and the detailed one for
analysis, which it stores and does not draw.

```sh
fptool generate --jedec MS-012-AA --kicad lib --analysis                      # with the lead frame and die
fptool generate part.toml --kicad lib --analysis-model detailed.step          # with a file of your own
```

Draft a spec from a table copied out of a datasheet. With the feature `pdf`, `pdf::pages` gives the
pages of a file instead:

```rust
use footprint_tools::{drawing, table::Page};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let text = "SOIC 8-PIN, MILLIMETERS\n\
                SYMBOL  MIN   NOM   MAX\n\
                A       1.35  1.55  1.75\n\
                e             1.27\n";
    let (spec, to_check) = drawing::draft(&[Page::from_text(1, text)], "datasheet.pdf")?;
    assert_eq!(spec.dims.get("A").unwrap().max, Some(1.75));
    Ok(())
}
```

`footprint_tools::explicit` takes a land pattern you already have, in integer nanometres, and builds
exactly that board or names the rule it breaks. See
[specs/EXPLICIT.md](specs/EXPLICIT.md) and
[`explicit_qfn.rs`](crates/footprint-tools/examples/explicit_qfn.rs).

## Mechanical parts

Use a custom body without extra or exposed pads for a spacer, cover or other mechanical part.
This example makes a 4 mm wide, 6 mm deep, 2 mm high spacer. Add `footprint.holes` for unplated
mounting holes. With no lands to align to, a supplied model keeps its own orientation and origin
unless you specify `model.rotation` or `model.offset`.

```toml
name = "Spacer_6x4"
family = { type = "custom" }
dims = { A = 2, D = 6, E = 4 }
```

A matching mechanical symbol uses `"pins":[]`. For a custom drawing, also give an empty
`drawing.pins` and at least one shape.

## Schematic symbols

Enable `features = ["symbols"]` on the `footprint-tools` dependency. Give
`footprint_tools::symbol::SymbolSpec` a symbol name and electrical pins. By default
`build` lays them out around a rectangle. Supply `drawing` to choose the artwork
and position every pin, for example to draw a capacitor with two vertical plates.

This example uses `serde_json = "1"`. The `#[cfg]` guard runs it when this library tests
the `symbols` feature. Remove the guard when copying it to a crate that enables the feature
on its dependency.

```rust
fn main() -> Result<(), Box<dyn std::error::Error>> {
    #[cfg(feature = "symbols")]
    {
        use footprint_tools::symbol::{SymbolSpec, build};
        use serde_json::json;

        let spec: SymbolSpec = serde_json::from_value(json!({
            "name": "C", "reference": "C",
            "pins": [
                {"numbers": ["1"], "kind": "passive"},
                {"numbers": ["2"], "kind": "passive"}
            ],
            "drawing": {
                "shapes": [
                    {"kind": "line", "start": [-0.5, -2], "end": [-0.5, 2]},
                    {"kind": "line", "start": [0.5, -2], "end": [0.5, 2]}
                ],
                "pins": [
                    {"number": "1", "at": [-2.54, 0], "direction": "right", "length": 2.04},
                    {"number": "2", "at": [2.54, 0], "direction": "left", "length": 2.04}
                ]
            }
        }))?;
        let drawn = build(&spec)?;
        assert_eq!(drawn.symbol.graphics.len(), 2);
        assert_eq!(drawn.symbol.pins.len(), 2);
    }
    Ok(())
}
```

The wire ends are at ±2.54 mm. Each pin extends 2.04 mm toward the centre to touch a plate.
The result holds the schematic symbol and any warnings. The caller can pass the symbol to a
KiCad or Altium library writer. For the JSON schema of `drawing`, call
`footprint_tools::symbol::drawing_schema()`. See [specs/SYMBOLS.md](specs/SYMBOLS.md)
for the supported shapes, coordinate system and limits.

## Editing a footprint of a library

`edit::apply` changes a footprint that a library reader gave: its name, description, pads and 3D
model. An edit is plain data, which also reads from JSON or TOML:

```rust
use ecad_model::board::Board;
use footprint_tools::edit::{self, FootprintEdit, PadEdit};

/// Longer lands, 0.1 mm further out, and what changed in words.
fn longer(footprint: &Board) -> Result<(Board, Vec<String>), edit::EditError> {
    let edit = FootprintEdit {
        name: Some("SOIC-8_long".into()),
        pads: vec![PadEdit {
            numbers: vec!["*".into()],
            size: Some([1.96, 0.6]),
            outward: Some(0.1),
            ..PadEdit::default()
        }],
        ..FootprintEdit::default()
    };
    let changed = edit::apply(footprint, &edit, None)?; // the bytes of a new 3D model, if any
    let lines = edit::changes(footprint, &changed);
    Ok((changed, lines))
}
```

`update_footprint` of `kicad_tools::library` and of `altium_tools::write` put only the difference
into the library. See [specs/EDIT.md](specs/EDIT.md).

## Component models from drawings or ECAD libraries

`footprint_tools::component` makes the 3D side of the same thing: exact solids from a drawing
whose every contact and dimension is given, or an existing ECAD model placed over those contacts.
Both come out in the package frame (body centre on the seating plane, Z up) with each part named
and tied to its contact where that is known, and draw through the same call.

```rust
use footprint_tools::Pick;
use footprint_tools::component::{
    self, Appearance, Drawing, EcadModel, Error, Finish, Geometry, Glyph, Pinout, Placement,
    Selection, View, Visibility,
};

fn drawn(drawing: &Drawing) -> Result<View, Error> {
    let selection = Selection::Pick(Pick::Nom);
    let package = component::build(drawing, &selection)?; // blocks and balls, in nm
    component::validate(drawing, &selection, &package)?; // geometry from anywhere, against the drawing
    let areas = component::measure(&package.solids)?; // volume, shared and exposed area of every face
    component::meshes(&package.into(), &Appearance::default(), Visibility::default())
}

/// STEP with one named solid each, and GLB of the package marked with 5 × 7 characters and a pin 1 dot.
fn files(package: Geometry, text: &[Glyph], ink: Finish) -> Result<(String, Vec<u8>), Error> {
    let step = component::step(&package)?;
    let marking = component::mark(&package, text, None, ink)?;
    let view = component::meshes(&package.into(), &Appearance::default(), Visibility::default())?;
    Ok((step, component::glb(&view.with(&marking), "name")))
}

fn supplied(models: &[EcadModel], pinout: &Pinout, how: &Placement) -> Result<View, Error> {
    let placed = component::from_ecad(models, pinout, how)?; // and how well it fits
    placed.check(true)?; // pin 1 matters: refuses a part that fits more than one way around
    component::meshes(&placed.into(), &Appearance::default(), Visibility::default())
}
```

It needs no feature and runs on `wasm32-unknown-unknown`; reading model files takes `models` (VRML,
STL) or `step`. See [specs/COMPONENT.md](specs/COMPONENT.md),
[`examples/component_drawing.rs`](crates/footprint-tools/examples/component_drawing.rs)
and [`examples/component_ecad.rs`](crates/footprint-tools/examples/component_ecad.rs).

`footprint_tools::carrier::build_reel` seats such a component, from either source, in the first
pockets of its tape and draws the tape running off the reel. The caller gives the dimensions of
the reel and the tape, how the part lies in it and how large it can be; a part that does not fit
or whose orientation is not known is refused. See
[`examples/component_reel.rs`](crates/footprint-tools/examples/component_reel.rs)
and [specs/CARRIER.md](specs/CARRIER.md).

## Supplied 3D models

A manufacturer's own model can take the place of the generated one. It is turned and moved until
its contacts stand in the holes or on the lands, and refused when they do not fit:

```sh
fptool generate header.toml --model header.step --kicad lib --altium lib
fptool parts header.toml --model header.step       # its parts, to colour them in the spec
```

```toml
[model]
file = "header.step"                               # relative to the spec
colors = { "1*" = "#2c2c30", "1.4" = "#c4c6ca" }   # optional, by part
finishes = { "#c0c0c0" = "metal", "#ffcf80" = "gold", "#101010" = "plastic-jet-black" }
remove_marks = ["W1"]                              # a maker's name or a watermark
```

`fptool survey header.step` lists the colours and the writing of a model, with a recommendation for each.
It also lists the bodies and volumes, for a model that comes in one colour:

```toml
[[model.areas]]
name = "Contacts"
pieces = ["1.*", "f12-f20"]                        # a body, volumes on it, faces
finish = "gold"
```

Without `areas`, `finishes` and `remove_marks` the model stays as its maker made it.

See [specs/SUPPLIED-MODELS.md](specs/SUPPLIED-MODELS.md).

## Previewer

`fpview` shows the footprint and the model side by side and follows every change of the spec. Drop
a spec, a datasheet or a 3D model on it. `scripts/build-web.sh` builds the web version into
`dist/web`; on Windows, `scripts\demo-web.cmd` builds, serves and opens it. See
[specs/PREVIEWER.md](specs/PREVIEWER.md).
Install the `wasm32-unknown-unknown` target and the exact wasm-bindgen CLI version in
`Cargo.lock` first. Use `python scripts/package.py --verify` to validate without publishing.
Add `--debug` for dev outputs or `--cold` for the standalone path. The wrapper
keeps the lease through wasm-bindgen and reads the WASM from the output
directory supplied by the runner. Staging uses a marked, checkout-local
`.footprint-web-*` directory. A later packaging run removes abandoned files
only after it verifies ownership, checks locks and recognizes every file.
Other files in `dist/web` stay in place.

## Documentation

- [specs/](specs/README.md): what everything does, with units, defaults, limits and known gaps.
- API: `python ../pcb-dev.py footprint doc -p footprint-tools --all-features --no-deps --open`
- [Changes](CHANGELOG.md): what a program has to change for a new version.
- [docs/ipc-sources.md](docs/ipc-sources.md): which IPC table or section each land pattern value comes from.

## Build and test

Use Python 3.11+ and check `python ../pcb-dev.py --help` for `footprint` before local builds.
With v2.2, local development and tests reuse shared incremental outputs.
Use `python ../pcb-dev.py footprint --full-debug test` when debugging.
Inspect storage with `python ../pcb-dev.py storage`. For CI or standalone work with the sibling
viewer available, replace `python ../pcb-dev.py footprint` with `python scripts/clean-build.py`
and pass `--locked` to each stage. This explicitly cleans the private target once per
invocation. Chain stages with `:::` to reuse intermediates. See [AGENTS.md](AGENTS.md).

```sh
python -B scripts/test-package.py
python ../pcb-dev.py footprint check -p footprint-tools ::: check -p footprint-tools --features pdf
python ../pcb-dev.py footprint check -p footprint-tools --features models ::: check -p footprint-tools --features step
python ../pcb-dev.py footprint check --workspace --all-features
python -B scripts/package.py --debug --verify
python ../pcb-dev.py footprint test --workspace --all-features
python ../pcb-dev.py footprint clippy --workspace --all-features --all-targets -- -D warnings
```

If you have an old private target, run the shared checks twice, then review
`python ../pcb-dev.py retire footprint`. For confirmed disposable output only,
run `python ../pcb-dev.py retire footprint --apply`. This leaves other libraries
and the shared cache alone.

[AGENTS.md](AGENTS.md) lists every check that CI runs. [docs/images](docs/images/README.md) says how
the pictures are made.

| Crate | Holds |
| --- | --- |
| [`crates/footprint-tools`](crates/footprint-tools) | The library |
| [`crates/footprint-cli`](crates/footprint-cli) | `fptool` |
| [`crates/footprint-viewer`](crates/footprint-viewer) | `fpview` and the web previewer |

## License

Licensed under either of [Apache License, Version 2.0](LICENSE-APACHE) or [MIT license](LICENSE-MIT)
at your option. Third-party material is listed in [THIRD-PARTY.md](THIRD-PARTY.md).

Unless you explicitly state otherwise, any contribution intentionally submitted for inclusion in the
work by you, as defined in the Apache-2.0 license, shall be dual licensed as above, without any
additional terms or conditions.

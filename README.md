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
  min/nom/max, edit markings or the spec itself, or drop a spec or datasheet PDF on it.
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
```

`footprint_tools::symbol` draws the schematic symbol of a part from its pin list: grouped by
function, or laid out like the symbol in the datasheet. `fptool symbol` adds symbols to KiCad
and Altium libraries:

```sh
fptool symbol examples/symbols/ti-tps1689.toml --kicad Parts.kicad_sym --altium Parts.SchLib
```

`extract` reads a table with a MIN/NOM/MAX header, or a drawing in Texas Instruments' style that
prints its dimensions in place: a package outline, example board layout and example stencil to
scale, for packages whose terminals show in the bottom view (QFN, SON and the like). It lists what
to check in the draft; scanned pages cannot be read.

House style settings apply to every spec (`Settings` in the library, a panel in the previewer):

| Option | Values | Default |
| --- | --- | --- |
| `--density` (IPC-7352 density level) | `A` (most material), `B` (nominal), `C` (least), `all` | `B` |
| `--naming` | `ipc`, `kicad` | `ipc` |
| `--pads` | `rounded`, `square` | `rounded` |
| `--exposed-pads` | `rounded`, `square` | `rounded` |
| `--paste` (solder paste openings) | `rounded`, `square` | `rounded` |
| `--exposed-pin1-corner` (angled corner on the exposed pad) | `yes`, `no` | `no` |
| `--silk-pin1-corner` (angled corner on the silkscreen outline) | `yes`, `no` | `yes` |
| `--markings` (direction on two-row packages) | `along`, `across` | `along` |
| `--vias` (in exposed pads) | `package` (those in the spec), `always`, `never` | `package` |
| `--via-drill`, `--via-diameter` | millimetres | the spec's |

The density level sets the solder fillets and the courtyard of calculated lands. Lands a drawing
gives (`pins.extra`, or `footprint.drawn` for a family's rows) are used as drawn at every level.

A spec's own `name`, pad `shape` or `body.marking_direction` (it differs between
manufacturers) wins over the settings.

Chip resistors of 0603 and larger carry their resistance code: four characters at 1 % and
tighter (EIA-96 on 0603), three above. Set `resistance` (default `10k`, empty for a blank part)
and `tolerance` (default `1`). Two-terminal resistors, inductors, fuses and non-polarized
capacitors get no polarity marks; `polarized = true` or `false` in a spec overrides that.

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

The ecosystem crates are used from sibling checkouts: `pcb-viewer-rust` (`ecad-model`,
`ecad-draw`, `ecad-egui`, `pcb-scene3d`), `kicad-tools-rust` and `altium-tools-rust` (the
`.kicad_mod` and `.PcbLib` writers) and `rusty-components`.

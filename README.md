# footprint-tools-rust

Generates PCB footprints and 3D package models from dimension tables: JEDEC and EIA outlines
built in, or a datasheet's own table. Every dimension has a minimum, nominal and maximum, and
every model is exported for each pick, so one spec yields the least-material, nominal and
most-material models over one IPC-7351B footprint.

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
fptool extract datasheet.pdf --out draft.toml       # dimension table -> draft spec
fptool generate a.toml b.toml --jedec SOT-23 --kicad lib --altium lib
fptool generate examples/specs/qfn-odd.toml --out out --set date_code=2451
fptool generate --jedec MS-012-AA --pick nom --format step,wrl
```

The ecosystem crates are used from sibling checkouts: `pcb-viewer-rust` (`ecad-model`,
`ecad-draw`, `ecad-egui`, `pcb-scene3d`), `kicad-tools-rust` and `altium-tools-rust` (the
`.kicad_mod` and `.PcbLib` writers) and `rusty-components`.

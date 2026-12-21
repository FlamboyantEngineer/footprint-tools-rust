# footprint-tools-rust

Generates PCB footprints and 3D package models from dimension tables: JEDEC and EIA outlines
built in, or a datasheet's own table. Every dimension has a minimum, nominal and maximum, and
every model is exported for each pick, so one spec yields the least-material, nominal and
most-material models over one IPC-7351B footprint.

- `crates/footprint-tools` (`footprint-tools`): the library (spec format, families, pin map, IPC land math, solids,
  markings, STEP/VRML/GLB/STL/SVG export).
- `crates/footprint-cli` (binary `fptool`): the command line.

```sh
fptool list
fptool generate examples/specs/qfn-odd.toml --out out --set date_code=2451
fptool generate --jedec MS-012-AA --pick nom --format step,wrl
```

The ecosystem crates (`ecad-model`, `ecad-draw`) are used from a sibling checkout of
`pcb-viewer-rust`.

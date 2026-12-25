# Specifications

Each file specifies one area. A requirement has an id, `FP-<AREA>-<n>.<m>`, and states one
behaviour that can be checked. A behaviour change updates its requirement and its tests in the
same commit. What is not supported is said so in the area it belongs to, under "Known gaps".

| File | Ids | Area |
| --- | --- | --- |
| [CONVENTIONS.md](CONVENTIONS.md) | `FP-CONV` | Units, coordinates, picks, generation as a whole, features |
| [SPEC-FORMAT.md](SPEC-FORMAT.md) | `FP-SPEC` | The package spec file: every key, its default and its meaning |
| [DIMENSIONS.md](DIMENSIONS.md) | `FP-DIM` | Dimension rows and tables, aliases |
| [FAMILIES.md](FAMILIES.md) | `FP-FAM` | Package families: the symbols they read, their pads and bodies |
| [OUTLINES.md](OUTLINES.md) | `FP-OUT` | Built-in JEDEC and EIA outlines |
| [NAMES.md](NAMES.md) | `FP-NAME` | From a package name to a spec, and the rows of a form |
| [LANDS.md](LANDS.md) | `FP-LAND` | Land sizes, density levels, courtyard excess, drawn lands |
| [PIN-MAP.md](PIN-MAP.md) | `FP-PIN` | Missing, merged and renamed pins, extra pads, exposed pad, paste, vias |
| [FOOTPRINT.md](FOOTPRINT.md) | `FP-ART` | Silkscreen, fabrication, courtyard, names, house style |
| [MODELS.md](MODELS.md) | `FP-BODY` | 3D bodies, leads, pin 1 mark, markings, resistance codes |
| [ELEMENTS.md](ELEMENTS.md) | `FP-ELEM` | The encapsulant, die, frame and leads one by one, their volumes and wettable surfaces |
| [SUPPLIED-MODELS.md](SUPPLIED-MODELS.md) | `FP-SUP` | A manufacturer's 3D model: placement, parts, colours |
| [EXPLICIT.md](EXPLICIT.md) | `FP-EXP` | Boards from an explicit land recommendation |
| [COMPONENT.md](COMPONENT.md) | `FP-COMP` | 3D models from a dimensioned drawing or an ECAD file, tied to their contacts, with markings and files |
| [EDIT.md](EDIT.md) | `FP-EDIT` | Changes to a footprint of a library |
| [SYMBOLS.md](SYMBOLS.md) | `FP-SYM` | Schematic symbols with named pins, automatic layout or custom drawings and pin positions |
| [PART.md](PART.md) | `FP-PART` | A symbol, its footprint and 3D model drawn together, with what to check |
| [CARRIER.md](CARRIER.md) | `FP-CAR` | A reel with loaded tape |
| [EXTRACTION.md](EXTRACTION.md) | `FP-PDF` | Draft specs from datasheet tables and drawings |
| [DATASHEET.md](DATASHEET.md) | `FP-SHEET` | Number, revision and parts of a datasheet, from its text |
| [EXPORTS.md](EXPORTS.md) | `FP-FILE` | STEP, VRML, GLB, STL, SVG, JSON, KiCad and Altium |
| [VALIDATION.md](VALIDATION.md) | `FP-VAL` | Limits and errors |
| [CLI.md](CLI.md) | `FP-CLI` | The `fptool` command line |
| [PREVIEWER.md](PREVIEWER.md) | `FP-VIEW` | The previewer, native and web |

## Related documents

- [`spec.md`](../crates/footprint-tools/src/spec.md) is the short guide that people and models
  write specs from. The library carries it as `spec::GUIDE`. [SPEC-FORMAT.md](SPEC-FORMAT.md) is
  the complete reference.
- [docs/ipc-sources.md](../docs/ipc-sources.md) names the IPC section or table behind each rule of
  [LANDS.md](LANDS.md).
- The API documentation: `python ../pcb-dev.py footprint doc -p footprint-tools --all-features --no-deps --open`.

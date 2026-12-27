# Schematic symbols

The feature `symbols` gives `footprint_tools::symbol`: the symbols of
[schematic-tools](https://github.com/FlamboyantEngineer/schematic-tools-rust), for a caller that makes
a [part](PART.md) of a symbol, a footprint and a 3D model. A host that only draws symbols uses
`schematic-tools` itself. See the [capacitor example](../README.md#schematic-symbols).

## 1. What it has

- **FP-SYM-1.1** `symbol` has the types and functions of `schematic_tools::symbol` under the same names,
  `SymbolEdit`, `apply`, `describe_shapes` and `ShapeDescription` of `schematic_tools::edit`, and its
  `schema` as `edit_schema`. They are the same types, not copies. Their
  [specification](https://github.com/FlamboyantEngineer/schematic-tools-rust/blob/dev/docs/spec.md) is
  there.
- **FP-SYM-1.2** Their errors are `schematic_tools::Error`, which turns into `footprint_tools::Error`. The
  text stays without the words for the kind of error.

## 2. Artwork

- **FP-SYM-2.1** `shape::Primitive` is one shape for symbols and for the drawings of footprints: `line`,
  `polyline`, `polygon`, `rect`, `circle` and `arc`, with the limits under
  [Artwork](https://github.com/FlamboyantEngineer/schematic-tools-rust/blob/dev/docs/spec.md#artwork).
  Footprints have it without the feature `symbols`.

## Known gaps

- `fptool` and `fpview` have no schematic symbol interface; `schtool symbol` of `schematic-tools` has one.

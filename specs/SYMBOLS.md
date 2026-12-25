# Schematic symbols

The Rust library exposes `footprint_tools::symbol` with the `symbols` feature.
See the [capacitor example](../README.md#schematic-symbols) and
[tests/symbols.rs](../crates/footprint-tools/tests/symbols.rs).

## 1. Electrical pins and layout

- **FP-SYM-1.1** `symbol::SymbolSpec` accepts a symbol through Serde. It has a nonblank
  `name`, a list of electrical `pins` and an optional `drawing`. Use `"pins":[]` for a mechanical
  part. The package [spec](SPEC-FORMAT.md) is separate.
- **FP-SYM-1.2** Each pin has a list of `numbers` and an electrical `kind`. Give each
  package pin number once as a string. A pin without a `name` takes its first number as
  its name. List several numbers together to stack pins that share a connection.
- **FP-SYM-1.3** `build()` uses `schematic-tools` for electrical types, pin checks, fields,
  simulation and the automatic layout. Without `drawing`, pins go around a rectangular
  body by function or according to the layouts in `units`.
- **FP-SYM-1.4** With `drawing`, the given graphics and pin locations replace the automatic
  layout. Omit `units` and the pin layout keys `group` and `side`. The `unit` of pins and of shapes,
  1 when absent, makes several units; each has a pin. The result includes the schematic symbol and any
  warnings.
- **FP-SYM-1.5** `symbol::schema()` returns the JSON schema of a whole `SymbolSpec`, with every field
  of `schematic-tools`, and `symbol::drawing_schema()` that of the `drawing` field alone.
  Call `build()` to check geometry and match placements to electrical pins.
- **FP-SYM-1.7** Without `drawing`, `shapes` draws the graphics of section 3 over the automatic box, each in
  its `unit`. With `drawing` it is an error.
- **FP-SYM-1.6** Unknown keys fail to parse. Invalid layouts and geometry return
  `footprint_tools::Error::Invalid` from `build()`. Drawing numbers must be finite.

## 2. Pin placement

- **FP-SYM-2.1** `drawing.pins` has one placement for each entry in `pins`, from 0 to 4096.
  A mechanical drawing has two empty pin lists and at least one shape.
  `number` is the first number of that entry. The order of placements does not matter.
  Missing, repeated and unknown placements are errors.
- **FP-SYM-2.2** The wire connects at `at`, a point `[x, y]` in millimetres, X right and
  Y up. The pin extends from there toward the body in `direction` (`right`, `up`, `left`
  or `down`) by `length` (0 to 500 mm). Drawing coordinates range from -500 to 500 mm on
  each axis. Coordinates are converted to integer nanometres without snapping to a grid.
- **FP-SYM-2.3** Stacked pins share one placement. Separate placements in one unit must have distinct
  wire ends.
- **FP-SYM-2.4** `drawing.showPinNames` and `drawing.showPinNumbers` default to `false`.
  They control the labels independently of the electrical names and numbers.
- **FP-SYM-2.5** With one or more pins all pointing up or down, the reference and value go to the right
  of the symbol. Otherwise the reference goes above and the value below.

For a resistor with a horizontal zigzag, give the two passive pins these wire ends and draw
the body between -2.54 mm and 2.54 mm. This JSON is a complete symbol input.

```json
{
  "name": "R", "reference": "R",
  "pins": [
    {"numbers": ["1"], "kind": "passive"},
    {"numbers": ["2"], "kind": "passive"}
  ],
  "drawing": {
    "pins": [
      {"number": "1", "at": [-5.08, 0], "direction": "right", "length": 2.54},
      {"number": "2", "at": [5.08, 0], "direction": "left", "length": 2.54}
    ],
    "shapes": [
      {"kind": "polyline", "points": [
        [-2.54, 0], [-2.1, 1], [-1.27, -1], [-0.42, 1],
        [0.42, -1], [1.27, 1], [2.1, -1], [2.54, 0]
      ]}
    ]
  }
}
```

## 3. Graphics

- **FP-SYM-3.1** `drawing.shapes` contains 1 to 1024 shapes in drawing order.
  Each `kind` takes the geometry below. Points use the same units and axes as pins.

| `kind` | Geometry |
| --- | --- |
| `line` | Two distinct points, `start` and `end` |
| `polyline` | An open path of 2 to 4096 `points` |
| `polygon` | A closed path of 3 to 4096 `points` with nonzero signed area |
| `rect` | Opposite corners `start` and `end` with nonzero width and height, and `cornerRadius` from 0 (default) to half the shorter side |
| `circle` | `center` and `radius` |
| `arc` | `center`, `radius`, `startAngle` and `sweep` |

- **FP-SYM-3.2** `width` is the stroke width in millimetres, from 0.001 to 5, with a
  default of 0.254. Polygons, rectangles and circles accept `fill` of `none` (default),
  `outline` or `background`. Open paths cannot be filled.
- **FP-SYM-3.3** Consecutive vertices must differ. All polylines and polygons together
  may have at most 16384 vertices.
- **FP-SYM-3.4** A radius is 0.001 to 500 mm. An arc starts at `startAngle`, from -360 to
  360 degrees measured counter-clockwise from positive X. A positive `sweep` runs
  counter-clockwise, a negative one clockwise. Its magnitude must be greater than zero
  and less than 360 degrees.

For an LED, draw the diode with a polygon, a bar on the cathode side and two outward
arrows. Check the pin numbers against the footprint and the polarity against the datasheet.

## 4. Editing a symbol of a library

- **FP-SYM-4.1** `symbol::SymbolEdit` has the keys of `schematic_tools::edit::SymbolEdit` and
  `add_shapes` and `remove_shapes`. `symbol::edit_schema()` is its JSON schema.
- **FP-SYM-4.2** `symbol::apply` takes out the shapes of `remove_shapes`, then makes the other changes,
  then draws `add_shapes`, the graphics of section 3, after what is there. A shape is named by its
  index in `symbol::describe_shapes`, through all units. An unknown index and an edit that changes
  nothing are errors.
- **FP-SYM-4.3** `symbol::describe_shapes` gives each shape with its unit, geometry, line width and fill, in
  the words of `add_shapes`. A shape that has none, such as an ellipse, has the box around it.

## Known gaps

- `fptool` and `fpview` have no schematic symbol interface.
- The caller checks that the body ends of the pins
  meet the artwork and that labels are clear.

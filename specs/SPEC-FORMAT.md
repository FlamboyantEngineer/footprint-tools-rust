# Package spec file

Main tests: [`tests/package/invalid_specs.rs`](../crates/footprint-tools/tests/package/invalid_specs.rs), the tests
of [`src/spec.rs`](../crates/footprint-tools/src/spec.rs), and every file in
[`examples/specs/`](../examples/specs), which the tests generate from.

[`spec.md`](../crates/footprint-tools/src/spec.md) is the short guide to writing one. This file is
the reference. The Rust types are in the module `spec`.

## 1. The file

- **FP-SPEC-1.1** A spec is TOML (`Spec::from_toml`) or JSON (`Spec::from_json`) with the same keys.
  `Spec::to_toml` writes one. The text may start with a byte order mark.
- **FP-SPEC-1.2** An unknown key, or one that appears twice in one object, at any depth, is
  `Error::Parse`.
- **FP-SPEC-1.3** Either `jedec` or `family` is required. Everything else is optional.
- **FP-SPEC-1.4** `spec::GUIDE` holds the text of the guide, so that a program can hand it to a model
  that writes specs. Its examples are tested.
- **FP-SPEC-1.6** `spec::schema` is the JSON Schema of a spec: every key, the types of the families with
  their counts, prefixes and rows, the words that a field takes, every form of a body and the forms of a
  dimension. It is for forms, editors with completion and models that answer in a given structure.
- **FP-SPEC-1.5** Lengths are millimetres, except in `dims`, which has `units`.

```toml
jedec = "QFN-32-5x5-0.5"

[dims]
A = [0.80, 0.85, 0.90]
D2 = [3.35, 3.45, 3.55]
E2 = [3.35, 3.45, 3.55]

[pins.exposed]
paste_grid = [3, 3]

[values]
part = "ACME42"

[[markings]]
name = "part"
text = "{part}"
```

## 2. Top level

| Key | Type | Default | Specified in |
| --- | --- | --- | --- |
| `name` | text | a generated name | [FOOTPRINT.md](FOOTPRINT.md#2-names) |
| `description` | text | the IPC name and density level | [FOOTPRINT.md](FOOTPRINT.md#2-names) |
| `source` | table: `document`, `page`, `revision`, `outline` | none | kept, never read |
| `jedec` | text | none | [OUTLINES.md](OUTLINES.md) |
| `units` | `mm`, `in`, `inch`, `mil` | `mm` | [DIMENSIONS.md](DIMENSIONS.md) |
| `family` | table: `type`, and by type `prefix`, `pins`, `pins_x`, `pins_y`, `rows`, `cols`, `staggered`, `square`, `vertical`, `lying`, `face_down` | the outline's | [FAMILIES.md](FAMILIES.md) |
| `dims` | table of rows: a number, a text, a list or `min`, `nom`, `max`, `qualifier` | the outline's | [DIMENSIONS.md](DIMENSIONS.md) |
| `aliases` | table: family symbol to datasheet symbol | none | [DIMENSIONS.md](DIMENSIONS.md) |
| `pins` | table | every position, numbered in order | [PIN-MAP.md](PIN-MAP.md) |
| `body` | table | below | [FAMILIES.md](FAMILIES.md#2-bodies), [MODELS.md](MODELS.md) |
| `pin1` | table: `kind` = `dot` (`diameter`, `at`) or `none` | a dot | [MODELS.md](MODELS.md#3-pin-1-mark) |
| `polarized` | true, false | by family and prefix | [FAMILIES.md](FAMILIES.md#3-lead-types) |
| `markings` | list: `name`, `text`, `at`, `height`, `rotation`, `bold`, `color`, `face` | none, or the code of a resistance that is given | [MODELS.md](MODELS.md#4-markings) |
| `values` | table of texts | none | [MODELS.md](MODELS.md#4-markings) |
| `footprint` | table | below | [LANDS.md](LANDS.md), [FOOTPRINT.md](FOOTPRINT.md) |
| `inside` | table: `leadframe`, `die`, `die_at`, `die_thickness`, `contact` = `fork` or `simplified` | nothing inside | [MODELS.md](MODELS.md#7-inside-the-package) |
| `model` | table: `file`, `rotation`, `offset`, `colors`, `finishes`, `remove_marks`, `areas` (`name`, `pieces`, `finish`) | the generated model | [SUPPLIED-MODELS.md](SUPPLIED-MODELS.md) |
| `analysis` | table with the keys of `model` | no model for analysis | [EXPORTS.md](EXPORTS.md#4-two-models-of-one-part) |

## 3. `pins`

| Key | Type | Meaning |
| --- | --- | --- |
| `numbers` | list of texts | A number for every position in order; empty or `-` removes it |
| `missing` | list of ids or BGA ranges | Positions without land and lead |
| `no_lead` | list of ids | Positions with a land and no lead |
| `merge` | list: `pins`, `number`, `pad` (`bbox`, `separate`), `leads` (`separate`, `fused`) | Joined positions |
| `rename` | table: id to number | New pad numbers |
| `overrides` | table by id: `size`, `offset`, `shape`, `land_width`, `lead_width`, `lead_offset` | Changes to one pad |
| `extra` | list: `number`, `at`, `size`, `rotation`, `shape`, `boxes`, `radius`, `corner_radii`, `mask_defined`, `metal`, `terminals` (`edge`, `at`, `width`, `length`, `setback`, `radius`), `drill`, `slot_length`, `slot_rotation`, `no_paste`, `lead_height` | More pads |
| `exposed` | table: `number`, `omit`, `size`, `at`, `radius`, `chamfer`, `paste_grid`, `paste_size`, `paste_pitch`, `paste_coverage`, `vias` (`drill`, `diameter`, `pitch`, `positions`) | The exposed pad |

## 4. `body` and `footprint`

| Key | Default | Meaning |
| --- | --- | --- |
| `body.at` | the origin | `[x, y]`, the middle of the body of a `custom` package, an error for others |
| `body.color`, `lead_color`, `marking_color` | by family | `#rrggbb`, a name, `[r, g, b]` or `[r, g, b, a]` |
| `body.form` | the outline's, or the usual one of the family | The [form of the body](FAMILIES.md#2-bodies), such as `glass`, `full_pack` or `raised_cover` |
| `body.finish` | `diffused` | `clear`, `diffused` or `opaque` lens of a lamp |
| `body.bands` | by the resistance | [Colour bands](MODELS.md#6-round-parts-and-lamps) of a resistor or an `INDAD`, up to 6 |
| `body.spacers` | 0 | Spacers under an upright header or socket, 0 to 8, each `A3` high |
| `body.marking_direction` | the setting | `along` or `across` |
| `body.draft` | 0.16 of the higher half, at most 8 % of the shorter side | Inset of the top and bottom faces |
| `body.pin1_chamfer` | 0 | Cut corner at pin 1 |
| `body.cut_corner` | 1 | Which corner of an LED housing is cut, counter-clockwise from pin 1 |
| `body.feet` | true | Whether the case of a film capacitor (`CAPRR`) stands on feet; an error for others |
| `body.parting` | `body.lead_exit` | Height of the parting line above the board |
| `body.lead_exit` | the outline's, or 0.4 | The same as a share of the body's height, from 0 to 1 |
| `footprint.ipc` | by terminal type | `density`, `heels`, `toe`, `heel`, `side`, `courtyard`, `fabrication`, `placement`, `round_off`, `non_collapsible_balls`, `ball_land_ratio` |
| `footprint.drawn` | none | The datasheet's lands: `outer`, `inner`, `width`, `outer_y`, `inner_y` |
| `footprint.shape` | the setting | `rect`, `roundrect`, `oval` or `circle` for lead lands |
| `footprint.silk_width` | the setting `silk_width`, 0.12 | Silkscreen line |
| `footprint.silk_clearance` | 0.2 | Silkscreen to lands |
| `footprint.paste_margin` | 0 | Paste of lead lands, negative for less |
| `footprint.holes` | none | List of `at`, `diameter`, `slot_length` and `slot_rotation`: unplated holes and slots |
| `footprint.through` | by lead | `hole`, `pad`, `slots`, `slot_length`, `solder` (`flow`, `paste`), `board`: [through holes](LANDS.md#6-through-holes) |
| `footprint.tags` | none | Keywords |
| `footprint.drawings` | none | List of [lines and shapes](FOOTPRINT.md#1-drawing): `layer`, `kind`, `width`, `filled`, and for its kind `start`, `end`, `points`, `center`, `radius`, `cornerRadius`, `startAngle`, `sweep` |
| `footprint.omit_drawings` | none | Automatic drawings to leave out: `silkscreen`, `fabrication`, `courtyard` |

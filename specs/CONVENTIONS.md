# Conventions and generation

Main tests: [`tests/package/settings.rs`](../crates/footprint-tools/tests/package/settings.rs),
[`tests/package/rules.rs`](../crates/footprint-tools/tests/package/rules.rs), and the tests of
[`src/jedec.rs`](../crates/footprint-tools/src/jedec.rs).

This file covers everything except [`explicit`](EXPLICIT.md), which has its own integer
conventions.

## 1. Units and coordinates

- **FP-CONV-1.1** Lengths are millimetres as 64-bit floats, angles degrees counter-clockwise.
- **FP-CONV-1.2** Plan coordinates are seen from the top: X right, Y up, the package centre at the
  origin. This is the frame of the footprint and of its model. The one of a component, its STEP file and
  its recommendation is about the middle of the body, see [COMPONENT.md](COMPONENT.md#7-from-a-generated-package).
- **FP-CONV-1.3** Height is Z, up. The board's surface is at Z = 0, and model contacts stand on it.
- **FP-CONV-1.4** Pin 1 is at the top left. Pins are numbered counter-clockwise: down the left side,
  right along the bottom, up the right side, left along the top.
- **FP-CONV-1.5** `E`, `E1` and `E2` run along X, and `D`, `D1` and `D2` along Y. A drawing turned the
  other way needs the two swapped.
- **FP-CONV-1.6** Colours are sRGB with components from 0 to 1 and an optional alpha.

## 2. Picks

- **FP-CONV-2.1** A pick is `Min`, `Nom` or `Max`: which value of every row of the dimension table the
  3D model is built from. It picks the same column everywhere, so `Max` is the most-material part.
- **FP-CONV-2.2** The footprint does not depend on the pick. Lands come from the whole table, and the
  drawing outlines the body at its maximum.

## 3. Generation

- **FP-CONV-3.1** `generate(spec, pick, values)` gives one footprint and one 3D model in the default
  house style. `generate_with` also takes [`Settings`](FOOTPRINT.md#4-house-style).
- **FP-CONV-3.2** The steps are: fill the table from the built-in outline, convert to millimetres,
  check the spec, lay out the family, apply the pin map, check the result, draw, build the model.
- **FP-CONV-3.3** The result is a function of the input: the same input gives the same output, byte
  for byte. STEP files carry a fixed time stamp unless one is given.
- **FP-CONV-3.4** Nothing is written, read or downloaded. The library works on bytes and strings, and
  only `fptool` and the previewer open files.
- **FP-CONV-3.5** An error is an `Error` value, never a panic, whatever numbers the spec holds. See
  [VALIDATION.md](VALIDATION.md).
- **FP-CONV-3.6** `Generated::notes` tells the author of a spec what it did not get: lead lands
  [shortened](LANDS.md#4-clearances) for the exposed pad, and [rows](DIMENSIONS.md#3-the-table) or
  [drawn lands](LANDS.md#5-drawn-lands) or an [exposed pad](PIN-MAP.md#4-the-exposed-pad) that the
  family does not use, a [prefix](FAMILIES.md#7-surface-mount-forms) that it does not know, and
  [pads that overlap](LANDS.md#4-clearances), and [keys of the pin map](PIN-MAP.md#1-positions) that do nothing or may be
  meant for another pad. It is empty when there is nothing to say. Each note is an
  `ecad_model::Diagnostic`: a stable code of the module `codes`, a sentence, and the rows, keys or pads it
  is about. `fptool` and the previewer show the sentences.
- **FP-CONV-3.7** With the feature `serde`, `Generated` serializes for a host in another language: the
  footprint, the package, the values and the notes. The 3D model is left out: it goes out as a file.

## 4. Features and platforms

- **FP-CONV-4.1** Only `toml` is on by default. It adds `Spec::from_toml` and `Spec::to_toml`. Specs as
  JSON, footprints, generated models, `explicit` and all exports need no feature.
- **FP-CONV-4.2** `pdf` adds the module `pdf`, which reads the words and the text of PDF pages, and
  `pdf-render`, which turns `pdf` on, draws them.
- **FP-CONV-4.3** `models` adds `supplied::place`, `supplied::triangles` and `supplied::ModelFile` for
  VRML and STL files.
- **FP-CONV-4.4** `step` turns `models` on, and adds STEP files to it, `parts::of_supplied`, and
  colours for the parts of a supplied STEP file.
- **FP-CONV-4.8** `serde` adds serialization of the results, and of an
  [explicit recommendation](EXPLICIT.md) both ways.
- **FP-CONV-4.5** The library, with any features, builds for `wasm32-unknown-unknown`.
- **FP-CONV-4.6** The oldest supported Rust is the `rust-version` of the workspace, 1.95.
- **FP-CONV-4.7** The KiCad and Altium writers are not part of the library. `ecad` gives the board
  they take, and `fptool` calls them.

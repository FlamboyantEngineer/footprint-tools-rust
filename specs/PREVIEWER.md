# The previewer

Main tests: the tests of
[`crates/footprint-viewer/src/lib.rs`](../crates/footprint-viewer/src/lib.rs).

`fpview` shows a footprint in 2D and its 3D model side by side. The same app builds for the web.

## 1. Starting

- **FP-VIEW-1.1** `fpview [spec.toml|spec.json|datasheet.pdf|EXAMPLE|PACKAGE]` opens a file, an example
  by its title, or a package by any [name](NAMES.md). Without an argument, or with an unknown one, it
  opens the first example, and says why the name is unknown.
- **FP-VIEW-1.2** `scripts/build-web.sh` builds the web version into `dist/web`: `index.html`,
  `footprint_viewer.js` and `footprint_viewer_bg.wasm`. It needs a web server and WebGL 2, and nothing
  from the network.
- **FP-VIEW-1.3** On the web, `?spec=` names the example or the package: `index.html?spec=MS-012-AA`,
  `?spec=SOJ127P1118X376-32N`.
- **FP-VIEW-1.4** `scripts\demo-web.cmd` builds and serves the web version on Windows.

## 2. The panel

- **FP-VIEW-2.1** The list has the examples and every built-in outline. The field above it takes any
  [package name](NAMES.md) and Enter, and opens the likeliest package or says why there is none.
- **FP-VIEW-2.2** `min`, `nom` and `max` choose the pick of the 3D model.
- **FP-VIEW-2.3** Settings are those of [FOOTPRINT.md](FOOTPRINT.md#4-house-style). The density level is
  not offered where it changes nothing: for drawn lands, or a level set by the spec.
- **FP-VIEW-2.4** Every marking value has a field. A value typed there wins over the spec's text until
  another spec is opened.
- **FP-VIEW-2.5** Below stand the name, the IPC name when it differs, the pad count (vias included), the body size, and
  the dimension table with the picked values.
- **FP-VIEW-2.6** "Edit spec" opens the spec as TOML. The views follow 0.2 s after the last key. An
  error is shown in the panel, and the views keep the last footprint that worked.
- **FP-VIEW-2.7** The [notes](CONVENTIONS.md#3-generation) of the generator stand in the panel.

## 3. The views

- **FP-VIEW-3.1** The 2D view shows copper, holes and silkscreen. Solder mask, solder paste and
  fabrication can be turned on. The courtyard is not drawn.
- **FP-VIEW-3.2** The 3D view has the package on a small board, 1 mm larger than the courtyard. Board,
  footprint and package can be hidden. The projection is perspective or orthographic.
- **FP-VIEW-3.3** Another package fits both views again. Another setting or pick keeps them.
- **FP-VIEW-3.4** A cross in the 2D view marks the footprint's origin, at the same size at any zoom.

## 4. Dropped files

- **FP-VIEW-4.1** A `.toml` or `.json` spec replaces the current one.
- **FP-VIEW-4.2** A PDF becomes a [draft](EXTRACTION.md), with the editor open and its notes in the panel.
- **FP-VIEW-4.3** A STEP, VRML or STL file is placed on the footprint shown, in place of the generated
  model, until "Use the generated model" is pressed or another package is opened. The panel says how
  it was placed.
- **FP-VIEW-4.4** A spec that names a model file asks for it to be dropped. The previewer does not open
  it by itself. Of files dropped together the models are opened last, so that a spec and its model may
  come in any order.
- **FP-VIEW-4.5** Any other file, a spec that is not UTF-8 or a JSON spec that does not read leaves the
  spec, the values and the model as they are, and the panel says why.

## Known gaps

- Nothing can be saved or exported from the previewer. Copy the spec's text and use `fptool`.
- glTF and OBJ models are not read.
- The theme is always dark.

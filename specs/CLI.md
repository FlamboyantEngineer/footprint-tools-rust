# `fptool`

The command line. Its source is one file,
[`crates/footprint-cli/src/main.rs`](../crates/footprint-cli/src/main.rs). Main tests:
[`crates/footprint-cli/tests/cli/main.rs`](../crates/footprint-cli/tests/cli/main.rs).

```sh
fptool list [--json]
fptool kinds [--json]
fptool generate <spec.toml|spec.json>... [--jedec ID]... [options]
fptool find NAME [--out spec.toml] [--json]
fptool parts <spec> | --jedec ID [--model FILE] [--json]
fptool survey <model.step|model.igs|model.wrl>
fptool extract <datasheet.pdf|table.txt> [--out spec.toml] [--page N] [--dump]
```

## 1. Common

- **FP-CLI-1.1** Success exits with 0. An error exits with 1 and prints `fptool: <message>` to standard
  error. A missing or unknown command prints the usage and exits with 2. An argument that is not UTF-8
  is an error. A standard output that is closed early, as by `head`, is not: the rest is left out, and
  the files are written all the same.
- **FP-CLI-1.2** A file ending in `.json` is read as JSON, any other as TOML. Either may start with a
  byte order mark.
- **FP-CLI-1.3** `list` prints the id, standard and description of every built-in outline.
- **FP-CLI-1.4** There is no `--help` or `--version`.
- **FP-CLI-1.5** With `--json`, `list`, `kinds`, `find` and `parts` print one JSON array instead of text: the
  [outlines](OUTLINES.md#1-use), the kinds with every row they read, the [candidates](NAMES.md#1-results) and the parts of the model.
- **FP-CLI-1.6** `kinds` prints the kinds of packages under their headings: the id, the name and the rows of the
  [dimension table](DIMENSIONS.md#3-the-table) that each needs. They are those of the module `kinds`.

## 2. `generate`

| Option | Meaning | Default |
| --- | --- | --- |
| `--jedec ID` | A built-in outline as a spec; may be repeated and mixed with files | |
| `--out DIR` | Folder for the models, drawings and reports, made when missing | `.` |
| `--pick min\|nom\|max\|all` | The models to write into it | `all` |
| `--format LIST` | Of `step,wrl,glb,stl,svg,json` | all |
| `--set KEY=VALUE` | A marking value; may be repeated | the spec's |
| `--kicad DIR` | Also write a KiCad library | |
| `--model-dir PATH` | Where the KiCad footprints look for their models | `${KIPRJMOD}/<lib>.3dshapes` |
| `--embed` | Put the STEP model inside the `.kicad_mod` | off |
| `--altium DIR` | Also write an Altium library | |
| `--lib NAME` | Name of the libraries | `footprint-tools` |
| `--model FILE` | A supplied 3D model, for exactly one spec | the spec's `model.file` |
| `--analysis` | Also make a detailed model for analysis | when the spec has `[analysis]` |
| `--analysis-model FILE` | A supplied detailed model, for exactly one spec | the spec's `analysis.file` |
| `--density A\|B\|C\|all` | IPC-7352 density level | `B` |
| `--heels goals\|equation` | What the inner land edges are measured from | `goals` |
| `--naming ipc\|kicad` | Style of generated names | `ipc` |
| `--pads`, `--exposed-pads`, `--paste` | Corners: `rounded` or `square` | `rounded` |
| `--exposed-pin1-corner yes\|no` | Angled corner of the exposed pad | `no` |
| `--silkscreen outer\|edge\|under` | Where the silkscreen outline goes | `edge` |
| `--silk-pin1-corner yes\|no` | Angled corner of the silkscreen outline | `yes` |
| `--silk-polarity plus\|half` | Polarity of radial electrolytic capacitors on the silkscreen | `plus` |
| `--markings along\|across` | Reading direction on two-row packages | `along` |
| `--vias package\|always\|never` | Thermal vias | `package` |
| `--via-drill MM`, `--via-diameter MM` | Via size | the spec's |
| `--least-gap MM`, `--exposed-clearance MM` | [Least gap](LANDS.md#4-clearances) between lands, and to an exposed pad; 0 or more | 0.125, 0.2 |
| `--drill-step MM` | Calculated drills are rounded up to it | 0.05 |
| `--silk-width MM`, `--fab-width MM`, `--courtyard-width MM` | Width of the lines | 0.12, 0.1, 0.05 |
| `--text-height MM` | Height of the designator and the name | 0.7 and 1 |

- **FP-CLI-2.1** Models are `<name>_<pick>.<format>`. The drawing is `<name>.svg`, because the footprint
  is the same for every pick, and the report `<name>.json`.
- **FP-CLI-2.2** The report is a list with one entry per pick: `pick`, `name`, `ipc_name`, `body`,
  `lands` (`number`, `at`, `size`, `drill`, and `slot` with its `length` and `rotation`), `holes`, `markings`, the names of the `solids`, `values`,
  [`notes`](CONVENTIONS.md#3-generation) and `supplied_model`. A supplied model's offset in the report
  retains the board's nanometre precision, even when the terminal shows fewer digits. The notes also go
  to standard error.
- **FP-CLI-2.3** `--density all` writes a footprint for each level. A spec whose lands are drawn, or
  that states its own level, gives one.
- **FP-CLI-2.4** A supplied model is placed and reported on standard output with its rotation, offset
  and error, and a warning when it fits more than one way around. No generated model is written.
- **FP-CLI-2.5** `--model` is relative to the current folder, `model.file` to the spec. An empty file name
  after `--model` or `--analysis-model` is an error.
- **FP-CLI-2.6** Existing files are overwritten without a question, but for those of 2.9.
- **FP-CLI-2.7** An unknown `--format` is an error before anything is generated.
- **FP-CLI-2.8** Everything is made before the first file is written, so a spec or model that is wrong
  leaves no files. Two footprints whose names give the same file name, upper and lower case alike, are
  an error, and so are two different files for one place, such as the minimum model of `X` and the
  nominal one of `X_min` in a library. This also covers existing output names linked to the same file
  when their file identities can be determined.
- **FP-CLI-2.9** A spec or supplied model that the run read is never written over: a file that would
  take its place, such as the report `LM358.json` of a part of that name, is an error and nothing is
  written. A supplied model already in the library stays as it is.
- **FP-CLI-2.10** With `--analysis`, `--analysis-model` or `[analysis]` a part has
  [two models](EXPORTS.md#4-two-models-of-one-part). The one that shows it has nothing inside. A generated
  one for analysis is also written to `--out` as `<name>.analysis.step`, when `--format` has `step`, in
  its nominal size, whatever `--pick` says. The report has `analysis_model`: its `solids`, or the place of
  a supplied file as `supplied_model` has it. A package with nothing to draw inside gets a warning.

## 3. Libraries

- **FP-CLI-3.1** `--kicad DIR` writes `DIR/<lib>.pretty/<name>.kicad_mod`, and into
  `DIR/<lib>.3dshapes/` the nominal model as `<name>.step` and `.wrl` and the others with `_min` and
  `_max`, whatever `--pick` says.
- **FP-CLI-3.2** The footprint refers to `${KIPRJMOD}/<lib>.3dshapes/<name>.step`. The library therefore
  works from the project's folder. `--model-dir` names another place, such as
  `${MY_LIBS}/<lib>.3dshapes` for a library that several projects share; the files stay in `DIR`. A supplied model is copied there under its own file name, an IGES or STL file as `.step`.
  If two supplied models in one run would write different bytes to the same KiCad model file
  (ignoring case), generation fails before writing anything and names both. Identical models can share
  a file.
- **FP-CLI-3.3** `--altium DIR` writes `DIR/<lib>.PcbLib` with every footprint and its nominal STEP
  model inside, and the three STEP files into `DIR/<lib>.3dshapes/`.
- **FP-CLI-3.4** An Altium library takes STEP models only. A supplied VRML or STL model is turned into one
  ([FP-SUP-1.5](SUPPLIED-MODELS.md#1-files)), and the output says so.
- **FP-CLI-3.5** What the KiCad and the Altium writer leave out is printed to standard error. That a
  `.kicad_mod` does not hold the height is said once, for the first footprint that has one.

- **FP-CLI-3.6** With a model for analysis, both models are stored inside the `.kicad_mod`, as with
  `--embed`, and only the other one is the 3D model of the footprint. An Altium library does not get
  it, which is said once.

- **FP-CLI-3.7** The name after `--lib` is the start of file names: one that is empty, has a folder in it or
  another character that file names cannot have is an error before anything is written.

## 4. `parts`

- **FP-CLI-4.1** Prints the [parts](SUPPLIED-MODELS.md#3-parts-and-colours) of the 3D model: id, colour,
  pads, bounds and name. `--model` tries a file on a spec that names none. A supplied file must be STEP.
  It takes one spec; a second is an error.

## 5. `extract`

- **FP-CLI-5.1** Drafts a spec from a PDF, or from text when the file does not start with `%PDF`. See
  [EXTRACTION.md](EXTRACTION.md). It takes one file, which `--out` may not replace.
- **FP-CLI-5.2** It prints what was found and each row beside the text it came from. The draft goes to
  `--out`, whose folder is made when missing, and the rest to standard output. Without `--out` the draft goes to standard output, and
  the rest, with the text of `--dump`, to standard error.
- **FP-CLI-5.3** Every note stands in the draft as a comment, `# CHECK: ...`.
- **FP-CLI-5.4** `--page N` reads one page only, counted from 1: no other page costs time or can fail. A page
  that is not there is an error, and text has only page 1. `--dump` prints the text of the pages.

## 6. `find`

- **FP-CLI-6.1** `find NAME` prints every [package the name can mean](NAMES.md), the likeliest first,
  with each dimension, whether it comes from the name, a standard or an assumption, and what to check.
- **FP-CLI-6.2** `--out FILE` writes the first one as a TOML spec with every row filled in, before the
  list is printed. A name that is not understood leaves no file.

## Known gaps

- Different supplied models of the same file name cannot go into one library in one run: it is refused.
- Separate runs can overwrite an existing model file in the destination library, but for one that the
  run reads (2.9).

## 7. `survey`

- **FP-CLI-7.1** `survey FILE` prints the [colours and marks](SUPPLIED-MODELS.md#4-finishes-and-marks) of a STEP, IGES or VRML
  model: the key of each colour, how much of the surface has it and the recommended finish, and the id of
  each mark with whether it should go, its form and its size, then the
  id of each body and volume with its faces and size. It changes nothing.

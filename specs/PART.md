# Drawing a part

Main tests: [tests/symbols/part.rs](../crates/footprint-tools/tests/symbols/part.rs).

`part::draw(symbol, footprint, files, settings)` makes what a proposal for a new part describes. It needs the
feature `symbols`, and `models` to place a manufacturer's 3D model.

## 1. The part

- **FP-PART-1.1** It makes the symbol, the footprint at its nominal size and, when the footprint names a
  model file, that model on its pads. The symbol or the footprint can be left out. `library_board` and
  `mounted_board` of the result have the file's model instead of the generated one, and `model_parts`
  lists the parts of whichever it is: none for a VRML or STL file, which has no parts, and an error for a
  STEP file that cannot be read.
- **FP-PART-1.2** `warnings` has everything to check, a sentence and a stable code each: the warnings of the
  [symbol](SYMBOLS.md), pins without pads, pads without pins and pads of several pins, the notes of the generator, what of an IGES model
  [could not be read](SUPPLIED-MODELS.md#1-files), and a model that [fits more than one way around](SUPPLIED-MODELS.md#2-placement).
- **FP-PART-1.3** An invalid value says whether it is in the `symbol`, the `footprint` or the `3D model`.
  The caller reads the model file: one that the footprint names and the caller does not give in `Files` is an
  error, as is every such file without the feature `models`. The same holds for `analysis.file`, whose
  errors start with `analysis model`.
- **FP-PART-1.4** `settings` is the [house style](FOOTPRINT.md#4-house-style) of the footprint.
- **FP-PART-1.5** With `analysis` in the footprint, the result has a second model, `analysis`: its file on
  the pads, or the generated model with its [inside](MODELS.md). It goes into the libraries as the analysis
  model. The model that shows the part is then without its inside. A package whose inside is not drawn has
  no second model without a file, and a file that fits more than one way around is noted too.
- **FP-PART-1.6** A resistor whose footprint has no value `resistance` is marked with the `value` of the
  symbol, where that is a resistance with a code.

# Drawing a part

Main tests: [tests/part.rs](../crates/footprint-tools/tests/part.rs).

`part::draw(symbol, footprint, file)` makes what a proposal for a new part describes. It needs the
features `symbols` and `models`.

## 1. The part

- **FP-PART-1.1** It makes the symbol, the footprint at its nominal size and, when the footprint names a
  model file, that model on its pads. The symbol or the footprint can be left out. `library_board` and
  `mounted_board` of the result have the file's model instead of the generated one, and `model_parts`
  lists the parts of whichever it is.
- **FP-PART-1.2** `warnings` has everything to check, a sentence each: the warnings of the
  [symbol](SYMBOLS.md), pins without pads and pads without pins, the notes of the generator, and a model
  that [fits more than one way around](SUPPLIED-MODELS.md#2-placement).
- **FP-PART-1.3** An invalid value says whether it is in the `symbol`, the `footprint` or the `3D model`.
  The caller reads the model file: one that the footprint names and the caller does not give is an error.

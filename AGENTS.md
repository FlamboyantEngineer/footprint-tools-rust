# Agent instructions

## Build storage

From this checkout, run `python ../pcb-dev.py --help` and check for the
`footprint` alias. Use `python ../pcb-dev.py footprint check ::: test` for routine work.
The v2 launcher locks the checkout and shared host cache, validates both Cargo
directories and supplies `--locked`. Group dependent stages with `:::`.
Only PCB Copilot maintains the shared cache. Never run Cargo clean against it.

Run `python -B scripts/test-package.py` for isolated storage and packaging tests.
Use `python -B scripts/package.py --debug --verify` to test the web previewer
without changing `dist/web`. Leave unknown and busy staging directories intact.
After verifying shared builds, preview `python ../pcb-dev.py retire footprint`.
Only use `retire footprint --apply` for confirmed private build artifacts.

Without the launcher, explicitly run `python scripts/clean-build.py --preview check --locked`
then `python scripts/clean-build.py check --locked ::: test --locked` for a cold
standalone build. This needs the sibling viewer runner. Stop on ownership or
lock failures. Keep designs, fixtures, exports and evidence outside Cargo outputs.
Local launcher v2.2 runs incremental dev and test builds without debugging symbols.
Use `python ../pcb-dev.py footprint --full-debug test` for breakpoints.
Inspect `python ../pcb-dev.py storage` or `python ../pcb-dev.py doctor` for cache
pressure. Keep the managed lease through all consumers. Use the normal launcher
for linked checkouts. Reserve private cold builds for explicit verification or CI.

Read [README.md](README.md) first. The ecosystem crates are path dependencies: clone
`pcb-viewer-rust`, `rusty-components`, `kicad-tools-rust`, `altium-tools-rust` and `schematic-tools-rust` next to this
repository, on the branch of the same name or `dev`, and do not edit them from here.

Before every commit, all of these pass ([CI](.github/workflows/ci.yml) runs them, and the web
previewer and the oldest supported Rust besides):

```sh
cargo fmt --all --check
python3 scripts/check-slop.py
python ../pcb-dev.py footprint clippy --locked -p footprint-tools --all-targets -- -D warnings   # also with --features pdf, pdf-render, models, step, serde, symbols, kicad, altium, and symbols,models
python ../pcb-dev.py footprint clippy --locked --workspace --all-features --all-targets -- -D warnings
python ../pcb-dev.py footprint test --locked --workspace --all-features
RUSTDOCFLAGS="-D warnings" python ../pcb-dev.py footprint doc --locked --workspace --all-features --no-deps
```

- Follow the [code quality rules](https://github.com/FlamboyantEngineer/pcb-viewer-rust/blob/dev/docs/code-quality.md): finished work, comments that give reasons, no hidden
  failures, no copied blocks. Run `python3 scripts/check-slop.py` before every commit; CI runs it too.
- Never weaken a lint or skip a test. The reference boards in `crates/footprint-tools/tests/package/explicit`
  match exactly; change them only when the output is meant to change, and say so in the commit.
- Every number of a spec comes from a person, a model or a PDF: check it in
  `crates/footprint-tools/src/validate.rs` and refuse it with `Error::Invalid`; nothing panics on it.
- Library features are opt-in, except `toml`. `fptool` and the previewer turn all of them on.
- A behaviour change updates its specification in [specs/](specs/README.md) in the same commit.
- `src/spec.md` is the guide that people and models write specs from: keep it true.
- Lock crates that the sibling repositories share at the versions they have.

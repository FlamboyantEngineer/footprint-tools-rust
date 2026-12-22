# Agent instructions

Read [README.md](README.md) first. The ecosystem crates are path dependencies: clone
`pcb-viewer-rust`, `rusty-components`, `kicad-tools-rust` and `altium-tools-rust` next to this
repository, on the branch of the same name or `dev`, and do not edit them from here.

Before every commit, all of these pass ([CI](.github/workflows/ci.yml) runs them, and the web
previewer and the oldest supported Rust besides):

```sh
cargo fmt --all --check
python3 scripts/check-slop.py
cargo clippy --locked -p footprint-tools --all-targets -- -D warnings   # also with --features pdf, models, step
cargo clippy --locked --workspace --all-features --all-targets -- -D warnings
cargo test --locked --workspace --all-features
RUSTDOCFLAGS="-D warnings" cargo doc --locked --workspace --all-features --no-deps
```

- Follow the [code quality rules](https://github.com/FlamboyantEngineer/pcb-viewer-rust/blob/dev/docs/code-quality.md): finished work, comments that give reasons, no hidden
  failures, no copied blocks. Run `python3 scripts/check-slop.py` before every commit; CI runs it too.
- Never weaken a lint or skip a test. The reference boards in `crates/footprint-tools/tests/explicit`
  match exactly; change them only when the output is meant to change, and say so in the commit.
- Every number of a spec comes from a person, a model or a PDF: check it in
  `crates/footprint-tools/src/validate.rs` and refuse it with `Error::Invalid`; nothing panics on it.
- Library features are opt-in. `fptool` and the previewer turn all of them on.
- A behaviour change updates its specification in [specs/](specs/README.md) in the same commit.
- `src/spec.md` is the guide that people and models write specs from: keep it true.
- Lock crates that the sibling repositories share at the versions they have.
